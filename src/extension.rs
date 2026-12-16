// SPDX-FileCopyrightText: Teffen Ellis and Mailwoman contributors
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! DuckDB C-API loadable extension entrypoint and vectorized scalar functions.

use std::error::Error;
use std::sync::Arc;

use duckdb::core::{DataChunkHandle, FlatVector, Inserter, LogicalTypeHandle, LogicalTypeId};
use duckdb::types::DuckString;
use duckdb::vscalar::{ScalarFunctionSignature, VScalar};
use duckdb::vtab::arrow::WritableVector;
use duckdb::{duckdb_entrypoint_c_api, Connection};
use libduckdb_sys::v1::duckdb_string_t;
use mailwoman_parse::Parser;

use crate::parse::{normalize_address, parse_with_parser, PARSED_ADDRESS_FIELDS};
use crate::registry::{resolve_parser, set_model_dir};

fn parsed_address_struct_type() -> LogicalTypeHandle {
    let fields: Vec<(&str, LogicalTypeHandle)> = PARSED_ADDRESS_FIELDS
        .iter()
        .map(|&name| (name, LogicalTypeHandle::from(LogicalTypeId::Varchar)))
        .collect();
    LogicalTypeHandle::struct_type(&fields)
}

fn read_varchar_row(vec: &FlatVector<'_>, slice: &[duckdb_string_t], row: usize) -> Option<String> {
    if vec.row_is_null(row as u64) {
        return None;
    }
    let mut raw = slice[row];
    Some(DuckString::new(&mut raw).as_str().into_owned())
}

struct MwNormalizeAddress;

impl VScalar for MwNormalizeAddress {
    type State = ();

    fn invoke(
        _: &Self::State,
        input: &mut DataChunkHandle,
        output: &mut dyn WritableVector,
    ) -> Result<(), Box<dyn Error>> {
        let len = input.len();
        let src_vec = input.flat_vector(0);
        // SAFETY: Column 0 is declared as `VARCHAR` (`duckdb_string_t`), and `len == input.len()`.
        let src_slice = unsafe { src_vec.as_slice_with_len::<duckdb_string_t>(len) };
        let mut out_vec = output.flat_vector();

        for row in 0..len {
            match read_varchar_row(&src_vec, src_slice, row) {
                Some(raw) => {
                    let normalized = normalize_address(&raw);
                    out_vec.insert(row, normalized.as_str());
                }
                None => out_vec.set_null(row),
            }
        }
        Ok(())
    }

    fn signatures() -> Vec<ScalarFunctionSignature> {
        vec![ScalarFunctionSignature::exact(
            vec![LogicalTypeHandle::from(LogicalTypeId::Varchar)],
            LogicalTypeHandle::from(LogicalTypeId::Varchar),
        )]
    }
}

struct MwSetModelDir;

impl VScalar for MwSetModelDir {
    type State = ();

    fn volatile() -> bool {
        true
    }

    fn invoke(
        _: &Self::State,
        input: &mut DataChunkHandle,
        output: &mut dyn WritableVector,
    ) -> Result<(), Box<dyn Error>> {
        let len = input.len();
        let path_vec = input.flat_vector(0);
        // SAFETY: Column 0 is declared as `VARCHAR` (`duckdb_string_t`), and `len == input.len()`.
        let path_slice = unsafe { path_vec.as_slice_with_len::<duckdb_string_t>(len) };
        let mut out_vec = output.flat_vector();

        for row in 0..len {
            let path = read_varchar_row(&path_vec, path_slice, row);
            let resolved = set_model_dir(path.as_deref())?;
            match resolved {
                Some(dir) => out_vec.insert(row, dir.to_string_lossy().as_ref()),
                None => out_vec.set_null(row),
            }
        }
        Ok(())
    }

    fn signatures() -> Vec<ScalarFunctionSignature> {
        vec![ScalarFunctionSignature::exact(
            vec![LogicalTypeHandle::from(LogicalTypeId::Varchar)],
            LogicalTypeHandle::from(LogicalTypeId::Varchar),
        )]
    }
}

struct MwParseAddress;

impl VScalar for MwParseAddress {
    type State = ();

    fn invoke(
        _: &Self::State,
        input: &mut DataChunkHandle,
        output: &mut dyn WritableVector,
    ) -> Result<(), Box<dyn Error>> {
        let len = input.len();
        if len == 0 {
            return Ok(());
        }

        let ncols = input.num_columns();
        let raw_vec = input.flat_vector(0);
        // SAFETY: All declared parameter columns are `VARCHAR` (`duckdb_string_t`).
        let raw_slice = unsafe { raw_vec.as_slice_with_len::<duckdb_string_t>(len) };

        let locale_vec = (ncols >= 2).then(|| input.flat_vector(1));
        let locale_slice = locale_vec
            .as_ref()
            .map(|v| unsafe { v.as_slice_with_len::<duckdb_string_t>(len) });

        let dir_vec = (ncols >= 3).then(|| input.flat_vector(2));
        let dir_slice = dir_vec
            .as_ref()
            .map(|v| unsafe { v.as_slice_with_len::<duckdb_string_t>(len) });

        // For 1-arg and 2-arg calls, resolve the cached Parser once per chunk instead of per row.
        let chunk_parser: Option<Arc<Parser>> = if ncols < 3 {
            Some(resolve_parser(None)?)
        } else {
            None
        };
        let mut last_dir: Option<(Option<String>, Arc<Parser>)> = None;

        let mut out_struct = output.struct_vector();
        let mut children: Vec<FlatVector<'_>> = (0..PARSED_ADDRESS_FIELDS.len())
            .map(|idx| out_struct.child(idx, len))
            .collect();

        for row in 0..len {
            let Some(raw) = read_varchar_row(&raw_vec, raw_slice, row) else {
                out_struct.set_null(row);
                for child in &mut children {
                    child.set_null(row);
                }
                continue;
            };

            let locale = match (&locale_vec, &locale_slice) {
                (Some(vec), Some(slice)) => read_varchar_row(vec, slice, row),
                _ => None,
            };

            let parser: Arc<Parser> = if let Some(p) = &chunk_parser {
                Arc::clone(p)
            } else {
                let row_dir = match (&dir_vec, &dir_slice) {
                    (Some(vec), Some(slice)) => read_varchar_row(vec, slice, row),
                    _ => None,
                };
                match &last_dir {
                    Some((prev_dir, prev_parser)) if *prev_dir == row_dir => {
                        Arc::clone(prev_parser)
                    }
                    _ => {
                        let resolved = resolve_parser(row_dir.as_deref())?;
                        last_dir = Some((row_dir, Arc::clone(&resolved)));
                        resolved
                    }
                }
            };

            let parsed = parse_with_parser(&parser, &raw, locale.as_deref())?;
            for (field_idx, value) in parsed.field_values().into_iter().enumerate() {
                match value {
                    Some(text) => children[field_idx].insert(row, text),
                    None => children[field_idx].set_null(row),
                }
            }
        }

        Ok(())
    }

    fn signatures() -> Vec<ScalarFunctionSignature> {
        let varchar = || LogicalTypeHandle::from(LogicalTypeId::Varchar);
        vec![
            ScalarFunctionSignature::exact(vec![varchar()], parsed_address_struct_type()),
            ScalarFunctionSignature::exact(
                vec![varchar(), varchar()],
                parsed_address_struct_type(),
            ),
            ScalarFunctionSignature::exact(
                vec![varchar(), varchar(), varchar()],
                parsed_address_struct_type(),
            ),
        ]
    }
}

/// Registers all Mailwoman SQL scalar functions on the DuckDB connection.
pub fn register_functions(con: &Connection) -> Result<(), Box<dyn Error>> {
    con.register_scalar_function::<MwParseAddress>("mw_parse_address")?;
    con.register_scalar_function::<MwNormalizeAddress>("mw_normalize_address")?;
    con.register_scalar_function::<MwSetModelDir>("mw_set_model_dir")?;
    Ok(())
}

/// DuckDB C-API v1 extension entrypoint (`mailwoman_init_c_api`).
///
/// Targets the stable `C_STRUCT` ABI (`v1.2.0`), compatible across DuckDB v1.2+ and v2.0+.
#[duckdb_entrypoint_c_api(ext_name = "mailwoman", min_duckdb_version = "v1.2.0")]
pub fn extension_entrypoint(con: Connection) -> Result<(), Box<dyn Error>> {
    register_functions(&con)
}
