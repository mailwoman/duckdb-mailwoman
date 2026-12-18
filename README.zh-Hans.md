<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-334155?style=flat-square" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-334155?style=flat-square" alt="Français"></a>
  <a href="./README.it.md"><img src="https://img.shields.io/badge/lang-Italiano-334155?style=flat-square" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-334155?style=flat-square" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://img.shields.io/badge/lang-%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-334155?style=flat-square" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://img.shields.io/badge/lang-%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-1d40bc?style=flat-square" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://img.shields.io/badge/lang-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-334155?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-334155?style=flat-square" alt="한국어"></a>
</p>

# duckdb-mailwoman

用于离线神经网络邮政地址解析与大小写归一化的 DuckDB 社区扩展，基于 [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse) 以纯 Rust 构建。

## SQL 函数

### `mw_parse_address`

使用 Mailwoman 打包的 int8 `MWN1` 字节词干 Transformer、软输入（soft-feed）通道以及 CRF Viterbi 解码器解析原始邮政地址字符串。

重载形式：

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

返回的 `STRUCT` 模式（除 `normalized_text` 对非空输入始终非空外，其余字段均为可空 `VARCHAR`）：

| 字段 | 说明 |
| --- | --- |
| `house_number` | 建筑物或门牌号 |
| `street` | 主要街道/道路名称 |
| `unit` | 公寓、套房、楼层或次级单元 |
| `locality` | 城市、城镇或村庄 |
| `dependent_locality` | 社区、行政区或郊区 |
| `region` | 州、省或行政区域 |
| `postcode` | 邮政编码或 ZIP 码 |
| `country` | 国家名称或代码 |
| `venue` | 兴趣点 / 商户 / 地标名称 |
| `normalized_text` | 送入神经编码器的大小写归一化输入 |
| `locale_country` | 来自区域预测头的高置信度 ISO 3166-1 alpha-2 国家代码（概率 >= 0.8） |

传入空字符串或仅含空白字符的 `locale`（例如 `mw_parse_address(raw, COALESCE(country_col, ''))`）将在无区域提示的情况下进行解析。

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

应用 Mailwoman 的确定性大小写归一化（`mailwoman_parse::normalize_input_case`），无需加载模型权重。

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

校验并立即加载权重目录（`model.mwn1` 和 `model-card.json`），将 `Arc<Parser>` 存入全局缓存，并将其设为当前 DuckDB 进程的默认模型目录。返回规范化后的目录路径。

## 模型权重配置

权重文件（`model.mwn1` 与运行时词典）绝不会嵌入扩展二进制文件中。执行 `mw_parse_address` 时，扩展按以下顺序解析权重目录：

1. 显式第 3 个参数：`mw_parse_address(raw, locale, '/path/to/weights')`
2. 通过 `SELECT mw_set_model_dir('/path/to/weights')` 配置的进程级覆盖
3. `MAILWOMAN_MODEL_DIR` 环境变量（直接包含 `model.mwn1` 和 `model-card.json` 的路径）
4. `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` 环境变量（若存在 `model.mwn1` 则直接使用 `<overlay>`，否则使用 `<overlay>/en-us`）
5. `MAILWOMAN_DATA_ROOT` 环境变量（`$MAILWOMAN_DATA_ROOT/weights/en-us`，并自动回退读取 `$MAILWOMAN_DATA_ROOT/gazetteer` 词典）

已加载的解析器全局缓存在 `RwLock<HashMap<PathBuf, Arc<Parser>>>` 中。由于 `mailwoman_parse::Parser` 实现了 `Send + Sync` 且具备按调用复用的临时缓冲区池，重复查询和多线程 DuckDB 扫描会在数百万行数据间复用同一份不可变模型内存。缺失或无效的权重目录会返回明确可操作的 SQL 错误，而不会发生 panic。

## 本地构建与加载

先决条件：Rust 工具链（stable）、Python 3 和 DuckDB CLI（`v1.2+` / `v2.0+`）。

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

在 macOS 上请将 `libmailwoman.so` 和 `linux_amd64` 替换为 `libmailwoman.dylib` + `osx_arm64` / `osx_amd64`；在 Windows 上请替换为 `target/release/mailwoman.dll` + `windows_amd64`。

> **Windows 说明：** 在 `mailwoman-parse` 发布到 crates.io 之前，Cargo 在 NTFS 上检出 `sister-software/mailwoman` 的 Git 仓库会失败，因为 `packages/dictionaries/` 中包含三个带冒号的 Who's On First 文件名（`name:eng_x_preferred.txt`）。在 Windows 上，请对 Rust crates 执行稀疏检出（排除 `packages/dictionaries/`），并添加本地 `.cargo/config.toml` 的 `[patch."https://github.com/sister-software/mailwoman.git"]` 配置，将 `mailwoman-parse` 和 `neural-infer` 指向该稀疏检出目录（参见 `.github/workflows/ci.yml`）。

在 DuckDB 中加载未签名的本地构建：

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## GeoParquet + DuckDB Spatial 示例

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) 使用 `ST_Point(lon, lat)` 将 [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) 转换为 GeoParquet 文件，通过 `read_parquet` 读回，并将 `mw_parse_address` 与 DuckDB Spatial 函数（`ST_X`、`ST_Y`、`ST_AsText`）结合使用：

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## 平台支持

| 平台 | 状态 |
| --- | --- |
| `linux_amd64`, `linux_arm64` | 支持（原生 `C_STRUCT` ABI `v1.2.0`） |
| `osx_amd64`, `osx_arm64` | 支持（原生 `C_STRUCT` ABI `v1.2.0`） |
| `windows_amd64` | 支持（原生 `C_STRUCT` ABI `v1.2.0`） |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | 暂缓 — 浏览器运行时缺乏本地文件系统访问能力，无法加载 22+ MB 的 `MWN1` 权重及二进制词典 |

## 语料库 DuckDB Parquet 自用评估（`packages/corpus/`）

Mailwoman 单体仓库已在使用 DuckDB（通过 `packages/corpus/lib/parquet/duckdb.ts` 调用 `@duckdb/node-api`），在受限主机配额下（`DUCKDB_MEMORY_SHARE = 0.25`、`DUCKDB_THREAD_SHARE = 0.25` 以及落盘目录 `$MAILWOMAN_DATA_ROOT/tmp/duckdb`）查询并关联 Overture、地名库和登记册 Parquet 快照。

- **适合自用（Dogfooding）的场景：** 直接在 DuckDB CLI 或 Node 绑定中使用 `mw_parse_address` 和 `mw_normalize_address` 对留出集或 Overture Parquet 文件（`read_parquet(...)`）执行交互式 SQL 错误切片审计、归一化校验和候选模型回归查询，无需编写自定义脚本。
- **不可替代语料对齐：** `packages/corpus/` 中的训练语料构建器是从权威源登记册而非模型推理推导 BIO 标注区间；在训练集生成过程中运行神经解析会引入循环标注和留出集泄漏。
- **语料级扫描的资源建议：** 请保持 `SET threads` 和 `SET memory_limit` 有界（与 `packages/corpus/lib/parquet/duckdb.ts` 一致），因为每个并发 DuckDB 工作线程都会从 `Parser` 内部缓冲池中借用一个可复用的推理 scratchpad。

## 许可协议

Mailwoman 与 `duckdb-mailwoman` 采用双重许可：

- **开源许可：** `AGPL-3.0-only`（参见 [`LICENSE`](LICENSE)）
- **商业许可：** `LicenseRef-Commercial`（与 Sister Software 另行签署书面协议）

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

请注意，`description.yml` 中列出 `license: AGPL-3.0-only` 是为了兼容 DuckDB Community Extensions 中的单 ID SPDX 校验器。无法遵守 AGPL-3.0-only 网络 Copyleft 条款的云服务、SaaS 及专有 BI 运营方，请联系 **hello@sister.software** 获取商业许可。
