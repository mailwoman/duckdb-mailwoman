<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-1d40bc?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-334155?style=flat-square" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-334155?style=flat-square" alt="Français"></a>
  <a href="./README.it.md"><img src="https://img.shields.io/badge/lang-Italiano-334155?style=flat-square" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-334155?style=flat-square" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://img.shields.io/badge/lang-%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-334155?style=flat-square" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://img.shields.io/badge/lang-%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://img.shields.io/badge/lang-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-334155?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-334155?style=flat-square" alt="한국어"></a>
</p>

# duckdb-mailwoman

DuckDB Community Extension for offline neural postal-address parsing and case normalization, built in pure Rust on top of [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse).

## SQL Functions

### `mw_parse_address`

Parses a raw postal address string using Mailwoman's packed int8 `MWN1` byte-stem transformer, soft-feed channels, and CRF Viterbi decoder.

Overloads:

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

Returned `STRUCT` schema (all fields are nullable `VARCHAR` except `normalized_text`, which is non-null for non-null inputs):

| Field | Description |
| --- | --- |
| `house_number` | Building or house number |
| `street` | Primary street / thoroughfare name |
| `unit` | Apartment, suite, floor, or secondary unit |
| `locality` | City, town, or village |
| `dependent_locality` | Neighborhood, borough, or suburb |
| `region` | State, province, or administrative region |
| `postcode` | Postal or ZIP code |
| `country` | Country name or code |
| `venue` | Point of interest / business / landmark name |
| `normalized_text` | Case-normalized input fed to the neural encoder |
| `locale_country` | Confident ISO 3166-1 alpha-2 country prediction from the locale head (probability >= 0.8) |

Passing an empty or whitespace-only `locale` (for example `mw_parse_address(raw, COALESCE(country_col, ''))`) parses with no locale hint.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

Applies Mailwoman's deterministic case normalization (`mailwoman_parse::normalize_input_case`) without loading model weights.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

Validates and eagerly loads the weights directory (`model.mwn1` and `model-card.json`), stores the `Arc<Parser>` in the global cache, and sets it as the default model directory for the current DuckDB process. Returns the canonicalized directory path.

## Model Weights Configuration

Weights (`model.mwn1` and runtime lexicons) are never embedded in the extension binary. When `mw_parse_address` executes, the extension resolves the weights directory in this order:

1. Explicit 3rd argument: `mw_parse_address(raw, locale, '/path/to/weights')`
2. Process override configured by `SELECT mw_set_model_dir('/path/to/weights')`
3. `MAILWOMAN_MODEL_DIR` environment variable (direct path containing `model.mwn1` and `model-card.json`)
4. `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` environment variable (`<overlay>` directly if `model.mwn1` is present, otherwise `<overlay>/en-us`)
5. `MAILWOMAN_DATA_ROOT` environment variable (`$MAILWOMAN_DATA_ROOT/weights/en-us`, with automatic `$MAILWOMAN_DATA_ROOT/gazetteer` lexicon fallback)

Loaded parsers are cached globally in an `RwLock<HashMap<PathBuf, Arc<Parser>>>`. Because `mailwoman_parse::Parser` is `Send + Sync` with pooled per-call scratchpads, repeated queries and multi-threaded DuckDB scans reuse one immutable model allocation across millions of rows. Missing or invalid weights directories return an actionable SQL error rather than panicking.

## Building and Loading Locally

Prerequisites: Rust toolchain (stable), Python 3, and the DuckDB CLI (`v1.2+` / `v2.0+`).

```bash
# 1. Run Rust unit and concurrency tests
cargo test

# 2. Build the loadable cdylib
cargo build --release

# 3. Append DuckDB's 512-byte C_STRUCT (v1.2.0) extension metadata footer
mkdir -p build
python3 scripts/append_extension_metadata.py \
  --library-file target/release/libmailwoman.so \
  --extension-name mailwoman \
  --out-file build/mailwoman.duckdb_extension \
  --duckdb-platform linux_amd64 \
  --duckdb-version v1.2.0 \
  --extension-version 0.1.0
```

Replace `libmailwoman.so` and `linux_amd64` with `libmailwoman.dylib` + `osx_arm64` / `osx_amd64` on macOS, or `target/release/mailwoman.dll` + `windows_amd64` on Windows.

> **Windows note:** Until `mailwoman-parse` is published to crates.io, Cargo's git checkout of `sister-software/mailwoman` fails on NTFS because `packages/dictionaries/` contains three Who's On First filenames with colons (`name:eng_x_preferred.txt`). On Windows, sparse-checkout the Rust crates (excluding `packages/dictionaries/`) and add a local `.cargo/config.toml` `[patch."https://github.com/sister-software/mailwoman.git"]` pointing `mailwoman-parse` and `neural-infer` to that sparse checkout (see `.github/workflows/ci.yml`).

Load the unsigned local build in DuckDB:

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## GeoParquet + DuckDB Spatial Example

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) converts [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) into a GeoParquet file with `ST_Point(lon, lat)`, reads it back with `read_parquet`, and combines `mw_parse_address` with DuckDB Spatial functions (`ST_X`, `ST_Y`, `ST_AsText`):

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## Platform Support

| Platform | Status |
| --- | --- |
| `linux_amd64`, `linux_arm64` | Supported (native `C_STRUCT` ABI `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | Supported (native `C_STRUCT` ABI `v1.2.0`) |
| `windows_amd64` | Supported (native `C_STRUCT` ABI `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | Deferred — browser runtimes lack local filesystem access for loading 22+ MB `MWN1` weights and binary lexicons |

## Corpus DuckDB Parquet Dogfooding Assessment (`packages/corpus/`)

Mailwoman's monorepo already runs DuckDB (`@duckdb/node-api` via `packages/corpus/lib/parquet/duckdb.ts`) to query and join Overture, gazetteer, and registry Parquet snapshots under bounded host limits (`DUCKDB_MEMORY_SHARE = 0.25`, `DUCKDB_THREAD_SHARE = 0.25`, and spill directory `$MAILWOMAN_DATA_ROOT/tmp/duckdb`).

- **Good fit for dogfooding:** Interactive SQL error-slice audits, normalization checks, and candidate-model regression queries directly over held-out or Overture Parquet files (`read_parquet(...)`) using `mw_parse_address` and `mw_normalize_address` from the DuckDB CLI or Node bindings without writing custom scripts.
- **Not a replacement for corpus alignment:** Training-corpus builders in `packages/corpus/` derive BIO spans from authoritative source registers rather than model inference; running neural parsing inside training-set generation would introduce circular labels and holdout leakage.
- **Resource guidance on corpus-scale scans:** Keep `SET threads` and `SET memory_limit` bounded (matching `packages/corpus/lib/parquet/duckdb.ts`) because each concurrent DuckDB worker thread checks out a reusable inference scratchpad from `Parser`'s internal scratch pool.

## Licensing

Mailwoman and `duckdb-mailwoman` are dual-licensed under:

- **Open Source:** `AGPL-3.0-only` (see [`LICENSE`](LICENSE))
- **Commercial:** `LicenseRef-Commercial` (separate written agreement from Sister Software)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

Note that `description.yml` lists `license: AGPL-3.0-only` for compatibility with single-ID SPDX validators in DuckDB Community Extensions. Cloud, SaaS, and proprietary BI operators who cannot comply with AGPL-3.0-only network copyleft terms can contact **hello@sister.software** for a commercial license.
