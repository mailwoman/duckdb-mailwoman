<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-334155?style=flat-square" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-334155?style=flat-square" alt="Français"></a>
  <a href="./README.it.md"><img src="https://img.shields.io/badge/lang-Italiano-334155?style=flat-square" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-334155?style=flat-square" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://img.shields.io/badge/lang-%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-334155?style=flat-square" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://img.shields.io/badge/lang-%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://img.shields.io/badge/lang-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-1d40bc?style=flat-square" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-334155?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-334155?style=flat-square" alt="한국어"></a>
</p>

# duckdb-mailwoman

用於離線神經網路郵政地址解析與大小寫正規化的 DuckDB 社群擴充功能，基於 [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse) 以純 Rust 建置。

## SQL 函式

### `mw_parse_address`

使用 Mailwoman 封裝的 int8 `MWN1` 位元組詞幹 Transformer、軟輸入（soft-feed）通道與 CRF Viterbi 解碼器解析原始郵政地址字串。

多載形式：

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

回傳的 `STRUCT` 結構（除 `normalized_text` 對非空輸入恆為非空外，所有欄位皆為可空 `VARCHAR`）：

| 欄位 | 說明 |
| --- | --- |
| `house_number` | 建築物或門牌號碼 |
| `street` | 主要街道／道路名稱 |
| `unit` | 公寓、套房、樓層或次級單元 |
| `locality` | 城市、城鎮或村莊 |
| `dependent_locality` | 社區、行政區或郊區 |
| `region` | 州、省或行政區域 |
| `postcode` | 郵遞區號或 ZIP 碼 |
| `country` | 國家名稱或代碼 |
| `venue` | 興趣點／商家／地標名稱 |
| `normalized_text` | 送入神經編碼器的大小寫正規化輸入 |
| `locale_country` | 來自語系預測頭的高信心 ISO 3166-1 alpha-2 國家預測（機率 >= 0.8） |

傳入空字串或僅含空白字元的 `locale`（例如 `mw_parse_address(raw, COALESCE(country_col, ''))`）將在不帶語系提示的情況下解析。

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

套用 Mailwoman 的決定性大小寫正規化（`mailwoman_parse::normalize_input_case`），無須載入模型權重。

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

驗證並立即載入權重目錄（`model.mwn1` 與 `model-card.json`），將 `Arc<Parser>` 存入全域快取，並設為目前 DuckDB 行程的預設模型目錄。回傳正規化後的目錄路徑。

## 模型權重設定

權重檔（`model.mwn1` 與執行期詞典）絕不會嵌入擴充功能二進位檔中。執行 `mw_parse_address` 時，擴充功能依下列順序解析權重目錄：

1. 明確的第 3 個引數：`mw_parse_address(raw, locale, '/path/to/weights')`
2. 透過 `SELECT mw_set_model_dir('/path/to/weights')` 設定的行程覆寫
3. `MAILWOMAN_MODEL_DIR` 環境變數（直接包含 `model.mwn1` 與 `model-card.json` 的路徑）
4. `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` 環境變數（若存在 `model.mwn1` 則直接使用 `<overlay>`，否則使用 `<overlay>/en-us`）
5. `MAILWOMAN_DATA_ROOT` 環境變數（`$MAILWOMAN_DATA_ROOT/weights/en-us`，並自動備援讀取 `$MAILWOMAN_DATA_ROOT/gazetteer` 詞典）

已載入的解析器會全域快取於 `RwLock<HashMap<PathBuf, Arc<Parser>>>`。由於 `mailwoman_parse::Parser` 實作了 `Send + Sync` 且具備按呼叫共用的暫存緩衝池，重複查詢與多執行緒 DuckDB 掃描可在數百萬筆資料間重複使用單一不可變模型配置。缺少或無效的權重目錄會回傳可操作的 SQL 錯誤，而非發生 panic。

## 本地建置與載入

先決條件：Rust 工具鏈（stable）、Python 3 與 DuckDB CLI（`v1.2+` / `v2.0+`）。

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

在 macOS 上請將 `libmailwoman.so` 與 `linux_amd64` 替換為 `libmailwoman.dylib` + `osx_arm64` / `osx_amd64`；在 Windows 上請替換為 `target/release/mailwoman.dll` + `windows_amd64`。

> **Windows 備註：** 在 `mailwoman-parse` 發布至 crates.io 之前，Cargo 在 NTFS 上檢出 `sister-software/mailwoman` 的 Git 儲存庫會失敗，因為 `packages/dictionaries/` 包含三個帶有冒號的 Who's On First 檔名（`name:eng_x_preferred.txt`）。在 Windows 上，請對 Rust crates 執行稀疏檢出（排除 `packages/dictionaries/`），並加入本地 `.cargo/config.toml` 的 `[patch."https://github.com/sister-software/mailwoman.git"]` 設定，將 `mailwoman-parse` 與 `neural-infer` 指向該稀疏檢出目錄（參見 `.github/workflows/ci.yml`）。

在 DuckDB 中載入未簽署的本地建置：

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## GeoParquet + DuckDB Spatial 範例

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) 會使用 `ST_Point(lon, lat)` 將 [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) 轉為 GeoParquet 檔案，以 `read_parquet` 讀回，並結合 `mw_parse_address` 與 DuckDB Spatial 函式（`ST_X`、`ST_Y`、`ST_AsText`）：

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## 平台支援

| 平台 | 狀態 |
| --- | --- |
| `linux_amd64`, `linux_arm64` | 支援（原生 `C_STRUCT` ABI `v1.2.0`） |
| `osx_amd64`, `osx_arm64` | 支援（原生 `C_STRUCT` ABI `v1.2.0`） |
| `windows_amd64` | 支援（原生 `C_STRUCT` ABI `v1.2.0`） |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | 暫緩 — 瀏覽器執行環境缺乏本地檔案系統存取權限，無法載入 22+ MB 的 `MWN1` 權重與二進位詞典 |

## 語料庫 DuckDB Parquet 自用評估（`packages/corpus/`）

Mailwoman 單一儲存庫已執行 DuckDB（透過 `packages/corpus/lib/parquet/duckdb.ts` 使用 `@duckdb/node-api`），在受限的主機配額下（`DUCKDB_MEMORY_SHARE = 0.25`、`DUCKDB_THREAD_SHARE = 0.25` 與暫存溢寫目錄 `$MAILWOMAN_DATA_ROOT/tmp/duckdb`）查詢並聯結 Overture、地名庫與名冊 Parquet 快照。

- **適合自用（Dogfooding）：** 直接在 DuckDB CLI 或 Node 繫結中使用 `mw_parse_address` 與 `mw_normalize_address`，針對留出集或 Overture Parquet 檔案（`read_parquet(...)`）執行互動式 SQL 錯誤切片稽核、正規化檢查與候選模型迴歸查詢，無須撰寫自訂腳本。
- **無法取代語料對齊：** `packages/corpus/` 中的訓練語料建置器是從權威來源名冊而非模型推論推導 BIO 區間；於訓練集產生過程執行神經解析會導入循環標註與留出集外洩。
- **語料規模掃描的資源指引：** 請維持 `SET threads` 與 `SET memory_limit` 在上限內（比照 `packages/corpus/lib/parquet/duckdb.ts`），因為每個並行 DuckDB 工作執行緒都會向 `Parser` 內部緩衝池借用一個可重複使用的推論 scratchpad。

## 授權條款

Mailwoman 與 `duckdb-mailwoman` 採用雙重授權：

- **開源授權：** `AGPL-3.0-only`（見 [`LICENSE`](LICENSE)）
- **商業授權：** `LicenseRef-Commercial`（與 Sister Software 另行簽署書面協議）

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

請注意，`description.yml` 列出 `license: AGPL-3.0-only` 是為了相容於 DuckDB Community Extensions 中的單一 ID SPDX 驗證器。無法遵守 AGPL-3.0-only 網路著佐權條款的雲端、SaaS 與專有 BI 營運商，可聯絡 **hello@sister.software** 洽詢商業授權。
