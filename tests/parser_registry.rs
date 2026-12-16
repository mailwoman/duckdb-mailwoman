// SPDX-FileCopyrightText: Teffen Ellis and Mailwoman contributors
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Unit and concurrency tests for model directory resolution, global parser caching, address
//! normalization, and structured 11-field output projection.

mod common;

use std::sync::{Arc, Mutex};

use mailwoman::parse::{normalize_address, parse_with_parser, PARSED_ADDRESS_FIELDS};
use mailwoman::registry::{
    cached_parser_count, reset_registry_for_tests, resolve_parser, set_model_dir, ENV_MODEL_DIR,
};
use mailwoman_parse::{ENV_DATA_ROOT, ENV_WEIGHTS_OVERLAY_ROOT};
use tempfile::TempDir;

// Serialize tests that mutate process-global environment variables or registry state.
static ENV_MUTEX: Mutex<()> = Mutex::new(());

fn clear_env() {
    std::env::remove_var(ENV_MODEL_DIR);
    std::env::remove_var(ENV_WEIGHTS_OVERLAY_ROOT);
    std::env::remove_var(ENV_DATA_ROOT);
}

#[test]
fn normalize_address_matches_mailwoman_case_rules() {
    assert_eq!(
        normalize_address("1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500"),
        "1600 Pennsylvania Ave NW, Washington DC 20500"
    );
    assert_eq!(
        normalize_address("10 Rue de Rivoli, 75004 Paris"),
        "10 Rue de Rivoli, 75004 Paris"
    );
    assert_eq!(normalize_address(""), "");
}

#[test]
fn missing_weights_returns_clear_error_without_panicking() {
    let _guard = ENV_MUTEX.lock().unwrap();
    reset_registry_for_tests();
    clear_env();

    let err = resolve_parser(None)
        .err()
        .expect("missing weights must return Err");
    assert!(err.contains("mw_set_model_dir"), "unexpected error: {err}");
    assert!(err.contains(ENV_MODEL_DIR), "unexpected error: {err}");
    assert!(err.contains(ENV_DATA_ROOT), "unexpected error: {err}");

    let bad_dir_err = set_model_dir(Some("/nonexistent/mailwoman/weights/dir"))
        .expect_err("nonexistent path must fail");
    assert!(
        bad_dir_err.contains("model.mwn1"),
        "expected actionable weights error, got: {bad_dir_err}"
    );
}

#[test]
fn env_resolution_caching_and_concurrent_parsing_work_end_to_end() {
    let _guard = ENV_MUTEX.lock().unwrap();
    reset_registry_for_tests();
    clear_env();

    let tmp = TempDir::new().unwrap();
    let model_dir = tmp.path().join("weights").join("en-us");
    common::write_synthetic_model_dir(&model_dir).unwrap();

    // 1. Resolve via MAILWOMAN_DATA_ROOT -> $MAILWOMAN_DATA_ROOT/weights/en-us.
    std::env::set_var(ENV_DATA_ROOT, tmp.path());
    let p_data_root = resolve_parser(None).expect("load via MAILWOMAN_DATA_ROOT");
    assert_eq!(cached_parser_count(), 1);

    // 2. Resolve via MAILWOMAN_MODEL_DIR pointing at the same directory reuses the cached Arc.
    std::env::set_var(ENV_MODEL_DIR, &model_dir);
    let p_model_dir = resolve_parser(None).expect("load via MAILWOMAN_MODEL_DIR");
    assert!(
        Arc::ptr_eq(&p_data_root, &p_model_dir),
        "identical canonical directory must hit the global parser cache"
    );
    assert_eq!(cached_parser_count(), 1);

    // 3. Explicit mw_set_model_dir overrides env vars and returns canonicalized path.
    clear_env();
    let configured = set_model_dir(Some(model_dir.to_str().unwrap()))
        .expect("mw_set_model_dir should succeed")
        .expect("path should be returned");
    assert_eq!(configured, std::fs::canonicalize(&model_dir).unwrap());
    let p_configured = resolve_parser(None).expect("load via configured dir");
    assert!(Arc::ptr_eq(&p_data_root, &p_configured));

    // 4. Parse and verify 11-field STRUCT projection.
    assert_eq!(PARSED_ADDRESS_FIELDS.len(), 11);
    let row = parse_with_parser(
        &p_configured,
        "1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500",
        Some("US"),
    )
    .expect("synthetic model parse should succeed");
    assert_eq!(
        row.normalized_text,
        "1600 Pennsylvania Ave NW, Washington DC 20500"
    );
    assert!(row.street.is_some(), "synthetic model should emit street");
    assert_eq!(row.locale_country.as_deref(), Some("US"));
    assert_eq!(row.field_values().len(), 11);

    // Empty locale is treated identically to None.
    let row_empty_locale = parse_with_parser(&p_configured, "1600 Pennsylvania Ave NW", Some("  "))
        .expect("whitespace locale should normalize to None");
    assert_eq!(row_empty_locale.locale_country.as_deref(), Some("US"));

    // 5. Multi-threaded concurrent parsing shares the single cached Parser safely.
    let expected = row.clone();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            let parser = Arc::clone(&p_configured);
            let exp = &expected;
            scope.spawn(move || {
                for _ in 0..16 {
                    let got = parse_with_parser(
                        &parser,
                        "1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500",
                        Some("US"),
                    )
                    .unwrap();
                    assert_eq!(&got, exp);
                }
            });
        }
    });

    // Clearing override reverts to env-based resolution (which is currently unset).
    assert!(set_model_dir(None).unwrap().is_none());
    assert!(resolve_parser(None).is_err());

    reset_registry_for_tests();
}
