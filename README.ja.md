<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-334155?style=flat-square" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-334155?style=flat-square" alt="Français"></a>
  <a href="./README.it.md"><img src="https://img.shields.io/badge/lang-Italiano-334155?style=flat-square" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-334155?style=flat-square" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://img.shields.io/badge/lang-%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-334155?style=flat-square" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://img.shields.io/badge/lang-%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://img.shields.io/badge/lang-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-1d40bc?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-334155?style=flat-square" alt="한국어"></a>
</p>

# duckdb-mailwoman

オフラインでのニューラル郵便住所解析および大文字・小文字正規化を行う DuckDB コミュニティ拡張機能です。[`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse) 上に純粋な Rust で構築されています。

## SQL 関数

### `mw_parse_address`

Mailwoman のパック済み int8 `MWN1` バイトステム Transformer、soft-feed チャネル、および CRF Viterbi デコーダーを用いて、生の郵便住所文字列を解析します。

オーバーロード：

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

返却される `STRUCT` スキーマ（非 NULL 入力に対して常に非 NULL となる `normalized_text` を除き、すべてのフィールドは NULL 許容 `VARCHAR` です）：

| フィールド | 説明 |
| --- | --- |
| `house_number` | 建物番号または番地 |
| `street` | 主な通り名・道路名 |
| `unit` | アパート、スイート、階、または副次ユニット |
| `locality` | 市、町、または村 |
| `dependent_locality` | 地区、区、または郊外 |
| `region` | 州、県、または行政地域 |
| `postcode` | 郵便番号または ZIP コード |
| `country` | 国名または国コード |
| `venue` | POI・店舗・施設・ランドマーク名 |
| `normalized_text` | ニューラルエンコーダーに渡される大文字・小文字正規化済み入力 |
| `locale_country` | ロケールヘッドによる高信頼度の ISO 3166-1 alpha-2 国予測（確率 >= 0.8） |

空文字列または空白のみの `locale`（例：`mw_parse_address(raw, COALESCE(country_col, ''))`）を渡すと、ロケールヒントなしで解析します。

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

モデル重みを読み込まずに、Mailwoman の決定論的な大文字・小文字正規化（`mailwoman_parse::normalize_input_case`）を適用します。

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

重みディレクトリ（`model.mwn1` と `model-card.json`）を検証して即時読み込み、`Arc<Parser>` をグローバルキャッシュに格納し、現在の DuckDB プロセスの既定モデルディレクトリとして設定します。正規化（canonicalize）されたディレクトリパスを返します。

## モデル重みの設定

重み（`model.mwn1` およびランタイム辞書）は拡張バイナリに埋め込まれません。`mw_parse_address` の実行時、拡張機能は次の順序で重みディレクトリを解決します：

1. 明示的な第 3 引数：`mw_parse_address(raw, locale, '/path/to/weights')`
2. `SELECT mw_set_model_dir('/path/to/weights')` によるプロセス単位の上書き設定
3. 環境変数 `MAILWOMAN_MODEL_DIR`（`model.mwn1` と `model-card.json` を直接含むパス）
4. 環境変数 `MAILWOMAN_WEIGHTS_OVERLAY_ROOT`（`model.mwn1` がある場合は `<overlay>` を直接使用、それ以外は `<overlay>/en-us`）
5. 環境変数 `MAILWOMAN_DATA_ROOT`（`$MAILWOMAN_DATA_ROOT/weights/en-us`、`$MAILWOMAN_DATA_ROOT/gazetteer` への辞書自動フォールバック付き）

読み込まれたパーサーは `RwLock<HashMap<PathBuf, Arc<Parser>>>` にグローバルキャッシュされます。`mailwoman_parse::Parser` は `Send + Sync` であり、呼び出しごとのスクラッチパッドをプールするため、繰り返しのクエリやマルチスレッドの DuckDB スキャンでも、数百万行にわたって単一の不変モデル割り当てを再利用します。重みディレクトリが存在しない、または無効な場合はパニックせず、対処可能な SQL エラーを返します。

## ローカルでのビルドと読み込み

前提条件：Rust ツールチェーン（stable）、Python 3、および DuckDB CLI（`v1.2+` / `v2.0+`）。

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

macOS では `libmailwoman.so` と `linux_amd64` を `libmailwoman.dylib` + `osx_arm64` / `osx_amd64` に、Windows では `target/release/mailwoman.dll` + `windows_amd64` に置き換えてください。

> **Windows に関する注意：** `mailwoman-parse` が crates.io に公開されるまでは、`packages/dictionaries/` にコロンを含む Who's On First のファイル名（`name:eng_x_preferred.txt`）が 3 つ含まれているため、Cargo による `sister-software/mailwoman` の Git チェックアウトが NTFS 上で失敗します。Windows では（`packages/dictionaries/` を除外して）Rust クレートを sparse-checkout し、ローカルの `.cargo/config.toml` に `[patch."https://github.com/sister-software/mailwoman.git"]` を追加して `mailwoman-parse` と `neural-infer` をその sparse-checkout へ向けてください（`.github/workflows/ci.yml` を参照）。

未署名のローカルビルドを DuckDB に読み込みます：

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## GeoParquet + DuckDB Spatial の例

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) は [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) を `ST_Point(lon, lat)` で GeoParquet ファイルへ変換し、`read_parquet` で再読み込みしたうえで `mw_parse_address` と DuckDB Spatial 関数（`ST_X`、`ST_Y`、`ST_AsText`）を組み合わせて実行します：

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## プラットフォーム対応

| プラットフォーム | 状態 |
| --- | --- |
| `linux_amd64`, `linux_arm64` | 対応（ネイティブ `C_STRUCT` ABI `v1.2.0`） |
| `osx_amd64`, `osx_arm64` | 対応（ネイティブ `C_STRUCT` ABI `v1.2.0`） |
| `windows_amd64` | 対応（ネイティブ `C_STRUCT` ABI `v1.2.0`） |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | 保留 — ブラウザランタイムには 22+ MB の `MWN1` 重みとバイナリ辞書を読み込むためのローカルファイルシステムアクセスがありません |

## コーパス DuckDB Parquet ドッグフーディング評価（`packages/corpus/`）

Mailwoman モノレポはすでに DuckDB（`packages/corpus/lib/parquet/duckdb.ts` 経由の `@duckdb/node-api`）を使用し、ホスト上限（`DUCKDB_MEMORY_SHARE = 0.25`、`DUCKDB_THREAD_SHARE = 0.25`、スピル先 `$MAILWOMAN_DATA_ROOT/tmp/duckdb`）の範囲内で Overture・地名辞典・台帳の Parquet スナップショットを照会・結合しています。

- **ドッグフーディングに適した用途：** カスタムスクリプトを書かずに、DuckDB CLI や Node バインディングから `mw_parse_address` と `mw_normalize_address` を使い、ホールドアウトまたは Overture の Parquet ファイル（`read_parquet(...)`）上で対話的な SQL エラースライス監査、正規化チェック、候補モデル回帰クエリを直接実行する用途。
- **コーパス整列の代替ではない：** `packages/corpus/` の学習コーパスビルダーはモデル推論ではなく権威ソース台帳から BIO スパンを導出します。学習セット生成にニューラル解析を用いると循環ラベルとホールドアウトリークが発生します。
- **コーパス規模スキャン時のリソース指針：** DuckDB の各並列ワーカースレッドが `Parser` の内部スクラッチプールから再利用可能な推論スクラッチパッドを借り出すため、`SET threads` と `SET memory_limit` を上限内に保ってください（`packages/corpus/lib/parquet/duckdb.ts` と一致させてください）。

## ライセンス

Mailwoman および `duckdb-mailwoman` はデュアルライセンスです：

- **オープンソース：** `AGPL-3.0-only`（[`LICENSE`](LICENSE) を参照）
- **商用：** `LicenseRef-Commercial`（Sister Software との別途書面契約）

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

DuckDB Community Extensions の単一 ID SPDX バリデータとの互換性のため、`description.yml` には `license: AGPL-3.0-only` が記載されている点に注意してください。AGPL-3.0-only のネットワークコピーレフト条項に準拠できないクラウド、SaaS、およびプロプライエタリ BI 事業者は、商用ライセンスについて **hello@sister.software** までお問い合わせください。
