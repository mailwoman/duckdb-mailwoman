// SPDX-FileCopyrightText: Teffen Ellis and Mailwoman contributors
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! DuckDB Community Extension for Mailwoman (`mailwoman`).
//!
//! Exposes vectorized SQL functions backed by the pure-Rust [`mailwoman_parse`] engine:
//! - `mw_parse_address(raw VARCHAR)` -> `STRUCT(...)`
//! - `mw_parse_address(raw VARCHAR, locale VARCHAR)` -> `STRUCT(...)`
//! - `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR)` -> `STRUCT(...)`
//! - `mw_normalize_address(raw VARCHAR)` -> `VARCHAR`
//! - `mw_set_model_dir(path VARCHAR)` -> `VARCHAR`
//!
//! Model weights (`model.mwn1` and runtime lexicons) are never embedded in the binary and are
//! cached globally in an `RwLock<HashMap<PathBuf, Arc<Parser>>>` for thread-safe reuse across
//! multi-million-row queries.

pub mod extension;
pub mod parse;
pub mod registry;

pub use extension::{extension_entrypoint, register_functions};
pub use parse::{normalize_address, parse_with_parser, ParsedAddressRow, PARSED_ADDRESS_FIELDS};
pub use registry::{resolve_parser, set_model_dir, ENV_MODEL_DIR};
