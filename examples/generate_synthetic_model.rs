// SPDX-FileCopyrightText: Teffen Ellis and Mailwoman contributors
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! CLI helper that writes a tiny valid synthetic `v9.4.0` `MWN1` weights directory for CI and
//! local DuckDB `LOAD` smoke tests.
//!
//! Usage:
//! `cargo run --example generate_synthetic_model -- <output_dir>`

#[path = "../tests/common/mod.rs"]
mod common;

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: generate_synthetic_model <output_dir>")?;
    common::write_synthetic_model_dir(&out_dir)?;
    println!(
        "Wrote synthetic MWN1 model directory to {}",
        out_dir.display()
    );
    Ok(())
}
