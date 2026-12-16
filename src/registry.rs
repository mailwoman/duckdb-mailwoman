// SPDX-FileCopyrightText: Teffen Ellis and Mailwoman contributors
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Thread-safe model directory resolution and global [`Parser`] caching.
//!
//! Model weights (`model.mwn1` and runtime lexicons) are loaded from disk once per canonical
//! directory and stored in an `RwLock<HashMap<PathBuf, Arc<Parser>>>` so multi-threaded DuckDB
//! pipelines reuse the same immutable weights across millions of rows.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

use mailwoman_parse::{Parser, DEFAULT_WEIGHTS_LOCALE, ENV_DATA_ROOT, ENV_WEIGHTS_OVERLAY_ROOT};

/// Environment variable pointing directly to a Mailwoman weights directory containing
/// `model.mwn1` and `model-card.json`.
pub const ENV_MODEL_DIR: &str = "MAILWOMAN_MODEL_DIR";

static CONFIGURED_MODEL_DIR: OnceLock<RwLock<Option<PathBuf>>> = OnceLock::new();
static PARSER_CACHE: OnceLock<RwLock<HashMap<PathBuf, Arc<Parser>>>> = OnceLock::new();

fn configured_dir_lock() -> &'static RwLock<Option<PathBuf>> {
    CONFIGURED_MODEL_DIR.get_or_init(|| RwLock::new(None))
}

fn parser_cache_lock() -> &'static RwLock<HashMap<PathBuf, Arc<Parser>>> {
    PARSER_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn non_empty_env(name: &str) -> Option<PathBuf> {
    let val = std::env::var_os(name)?;
    if val.to_string_lossy().trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(val))
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[derive(Debug, Clone)]
enum ResolvedSource {
    /// Load directly from an explicit directory via [`Parser::from_dir`].
    DirectDir(PathBuf),
    /// Load from `$MAILWOMAN_WEIGHTS_OVERLAY_ROOT` / `$MAILWOMAN_DATA_ROOT` via
    /// [`Parser::from_data_root`] (which also wires `$MAILWOMAN_DATA_ROOT/gazetteer` fallback).
    DataRoot { weights_dir: PathBuf },
}

impl ResolvedSource {
    fn cache_key(&self) -> PathBuf {
        match self {
            Self::DirectDir(dir) | Self::DataRoot { weights_dir: dir } => canonical_or_raw(dir),
        }
    }

    fn load(&self) -> Result<Parser, String> {
        match self {
            Self::DirectDir(dir) => Parser::from_dir(dir).map_err(|err| {
                format!(
                    "failed to load Mailwoman model from '{}': {err}. \
                     Ensure the directory contains 'model.mwn1' and 'model-card.json'.",
                    dir.display()
                )
            }),
            Self::DataRoot { weights_dir } => Parser::from_data_root(None).map_err(|err| {
                format!(
                    "failed to load Mailwoman model from '{}': {err}. \
                     Ensure the directory contains 'model.mwn1' and 'model-card.json', or call \
                     SELECT mw_set_model_dir('/path/to/weights').",
                    weights_dir.display()
                )
            }),
        }
    }
}

fn resolve_source(explicit_dir: Option<&str>) -> Result<ResolvedSource, String> {
    // 1. Explicit per-call argument (3-argument overload).
    if let Some(raw) = explicit_dir.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(ResolvedSource::DirectDir(PathBuf::from(raw)));
    }

    // 2. Session-level override set via `mw_set_model_dir(...)`.
    {
        let guard = configured_dir_lock()
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(dir) = guard.as_ref() {
            return Ok(ResolvedSource::DirectDir(dir.clone()));
        }
    }

    // 3. Direct model directory via `MAILWOMAN_MODEL_DIR`.
    if let Some(dir) = non_empty_env(ENV_MODEL_DIR) {
        return Ok(ResolvedSource::DirectDir(dir));
    }

    // 4. Overlay weights root via `MAILWOMAN_WEIGHTS_OVERLAY_ROOT`.
    if let Some(overlay) = non_empty_env(ENV_WEIGHTS_OVERLAY_ROOT) {
        if overlay.join("model.mwn1").is_file() {
            return Ok(ResolvedSource::DirectDir(overlay));
        }
        return Ok(ResolvedSource::DataRoot {
            weights_dir: overlay.join(DEFAULT_WEIGHTS_LOCALE),
        });
    }

    // 5. Standard Mailwoman data root via `MAILWOMAN_DATA_ROOT`.
    if let Some(data_root) = non_empty_env(ENV_DATA_ROOT) {
        return Ok(ResolvedSource::DataRoot {
            weights_dir: data_root.join("weights").join(DEFAULT_WEIGHTS_LOCALE),
        });
    }

    Err(format!(
        "Mailwoman model weights directory is not configured. \
         Configure weights by calling SELECT mw_set_model_dir('/path/to/weights'), \
         passing model_dir as the 3rd argument to mw_parse_address(raw, locale, model_dir), \
         or setting {ENV_MODEL_DIR}, {ENV_WEIGHTS_OVERLAY_ROOT}, or {ENV_DATA_ROOT}."
    ))
}

fn get_or_load_source(source: &ResolvedSource) -> Result<Arc<Parser>, String> {
    let key = source.cache_key();

    // Fast path: read-only lookup under shared lock.
    {
        let cache = parser_cache_lock()
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(parser) = cache.get(&key) {
            return Ok(Arc::clone(parser));
        }
    }

    // Load outside the write lock so concurrent readers of other models are never blocked.
    let loaded = Arc::new(source.load()?);

    let mut cache = parser_cache_lock()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let entry = cache.entry(key).or_insert_with(|| Arc::clone(&loaded));
    Ok(Arc::clone(entry))
}

/// Validates and loads the weights at `path`, caches the resulting [`Parser`], and sets it as the
/// default model directory for subsequent `mw_parse_address` calls in this process.
///
/// Passing `None` clears the explicit override so environment variables apply again.
pub fn set_model_dir(path: Option<&str>) -> Result<Option<PathBuf>, String> {
    let Some(raw) = path else {
        let mut guard = configured_dir_lock()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
        return Ok(None);
    };

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(
            "mw_set_model_dir requires a non-empty directory path containing 'model.mwn1' and 'model-card.json'"
                .to_string(),
        );
    }

    let source = ResolvedSource::DirectDir(PathBuf::from(trimmed));
    // Validate and warm the parser cache immediately so bad paths fail at configuration time.
    let _parser = get_or_load_source(&source)?;
    let canonical = source.cache_key();

    let mut guard = configured_dir_lock()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(canonical.clone());
    Ok(Some(canonical))
}

/// Returns the cached [`Parser`] for `explicit_dir` or the active configured/environment model
/// directory, loading weights from disk on first use.
pub fn resolve_parser(explicit_dir: Option<&str>) -> Result<Arc<Parser>, String> {
    let source = resolve_source(explicit_dir)?;
    get_or_load_source(&source)
}

/// Returns the number of cached model directories currently resident in memory.
pub fn cached_parser_count() -> usize {
    parser_cache_lock()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .len()
}

/// Clears the configured model directory override and parser cache (intended for tests).
pub fn reset_registry_for_tests() {
    {
        let mut guard = configured_dir_lock()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
    }
    {
        let mut cache = parser_cache_lock()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.clear();
    }
}
