<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-334155?style=flat-square" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-334155?style=flat-square" alt="Français"></a>
  <a href="./README.it.md"><img src="https://img.shields.io/badge/lang-Italiano-334155?style=flat-square" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-1d40bc?style=flat-square" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://img.shields.io/badge/lang-%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-334155?style=flat-square" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://img.shields.io/badge/lang-%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://img.shields.io/badge/lang-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-334155?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-334155?style=flat-square" alt="한국어"></a>
</p>

# duckdb-mailwoman

Extensão da comunidade DuckDB para análise neural offline de endereços postais e normalização de maiúsculas/minúsculas, construída em Rust puro sobre [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse).

## Funções SQL

### `mw_parse_address`

Analisa uma string de endereço postal bruta usando o transformer byte-stem int8 empacotado `MWN1` do Mailwoman, canais soft-feed e decodificador CRF Viterbi.

Sobrecargas:

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

Esquema `STRUCT` retornado (todos os campos são `VARCHAR` anuláveis, exceto `normalized_text`, que é não nulo para entradas não nulas):

| Campo | Descrição |
| --- | --- |
| `house_number` | Número do prédio ou da casa |
| `street` | Nome principal da rua ou logradouro |
| `unit` | Apartamento, sala, andar ou unidade secundária |
| `locality` | Cidade, município ou vila |
| `dependent_locality` | Bairro, distrito ou subúrbio |
| `region` | Estado, província ou região administrativa |
| `postcode` | Código postal ou CEP/ZIP |
| `country` | Nome ou código do país |
| `venue` | Ponto de interesse, estabelecimento ou ponto de referência |
| `normalized_text` | Entrada com maiúsculas/minúsculas normalizadas enviada ao codificador neural |
| `locale_country` | Predição confiante de país ISO 3166-1 alfa-2 vinda da cabeça de locale (probabilidade >= 0.8) |

Passar um `locale` vazio ou composto apenas por espaços em branco (por exemplo `mw_parse_address(raw, COALESCE(country_col, ''))`) executa a análise sem dica de locale.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

Aplica a normalização determinística de maiúsculas/minúsculas do Mailwoman (`mailwoman_parse::normalize_input_case`) sem carregar pesos do modelo.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

Valida e carrega antecipadamente o diretório de pesos (`model.mwn1` e `model-card.json`), armazena o `Arc<Parser>` no cache global e o define como o diretório de modelo padrão para o processo DuckDB atual. Retorna o caminho canonizado do diretório.

## Configuração dos pesos do modelo

Os pesos (`model.mwn1` e léxicos de tempo de execução) nunca são embutidos no binário da extensão. Quando `mw_parse_address` é executada, a extensão resolve o diretório de pesos nesta ordem:

1. Terceiro argumento explícito: `mw_parse_address(raw, locale, '/path/to/weights')`
2. Substituição do processo configurada por `SELECT mw_set_model_dir('/path/to/weights')`
3. Variável de ambiente `MAILWOMAN_MODEL_DIR` (caminho direto contendo `model.mwn1` e `model-card.json`)
4. Variável de ambiente `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` (`<overlay>` diretamente se `model.mwn1` estiver presente; caso contrário, `<overlay>/en-us`)
5. Variável de ambiente `MAILWOMAN_DATA_ROOT` (`$MAILWOMAN_DATA_ROOT/weights/en-us`, com fallback automático de léxicos em `$MAILWOMAN_DATA_ROOT/gazetteer`)

Os parsers carregados ficam em cache globalmente em um `RwLock<HashMap<PathBuf, Arc<Parser>>>`. Como `mailwoman_parse::Parser` é `Send + Sync` com scratchpads em pool por chamada, consultas repetidas e varreduras multi-thread do DuckDB reutilizam uma única alocação imutável do modelo em milhões de linhas. Diretórios de pesos ausentes ou inválidos retornam um erro SQL acionável em vez de causar panic.

## Compilando e carregando localmente

Pré-requisitos: toolchain Rust (stable), Python 3 e a CLI do DuckDB (`v1.2+` / `v2.0+`).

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

Substitua `libmailwoman.so` e `linux_amd64` por `libmailwoman.dylib` + `osx_arm64` / `osx_amd64` no macOS, ou `target/release/mailwoman.dll` + `windows_amd64` no Windows.

> **Nota para Windows:** Enquanto `mailwoman-parse` não for publicado no crates.io, o checkout Git do Cargo para `sister-software/mailwoman` falha em NTFS porque `packages/dictionaries/` contém três nomes de arquivos do Who's On First com dois-pontos (`name:eng_x_preferred.txt`). No Windows, faça um sparse-checkout dos crates Rust (excluindo `packages/dictionaries/`) e adicione um `.cargo/config.toml` local com `[patch."https://github.com/sister-software/mailwoman.git"]` apontando `mailwoman-parse` e `neural-infer` para esse sparse-checkout (veja `.github/workflows/ci.yml`).

Carregue o build local não assinado no DuckDB:

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## Exemplo com GeoParquet + DuckDB Spatial

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) converte [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) em um arquivo GeoParquet com `ST_Point(lon, lat)`, lê o arquivo de volta com `read_parquet` e combina `mw_parse_address` com funções DuckDB Spatial (`ST_X`, `ST_Y`, `ST_AsText`):

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## Suporte a plataformas

| Plataforma | Status |
| --- | --- |
| `linux_amd64`, `linux_arm64` | Suportado (ABI nativa `C_STRUCT` `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | Suportado (ABI nativa `C_STRUCT` `v1.2.0`) |
| `windows_amd64` | Suportado (ABI nativa `C_STRUCT` `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | Adiado — runtimes de navegador não têm acesso ao sistema de arquivos local para carregar pesos `MWN1` de 22+ MB e léxicos binários |

## Avaliação de dogfooding DuckDB Parquet para o corpus (`packages/corpus/`)

O monorepo do Mailwoman já executa o DuckDB (`@duckdb/node-api` via `packages/corpus/lib/parquet/duckdb.ts`) para consultar e fazer join em snapshots Parquet do Overture, gazetteer e cadastros sob limites controlados de host (`DUCKDB_MEMORY_SHARE = 0.25`, `DUCKDB_THREAD_SHARE = 0.25` e diretório de spill `$MAILWOMAN_DATA_ROOT/tmp/duckdb`).

- **Bom uso para dogfooding:** Auditorias interativas em SQL de fatias de erro, verificações de normalização e consultas de regressão de modelos candidatos diretamente sobre arquivos Parquet held-out ou do Overture (`read_parquet(...)`) usando `mw_parse_address` e `mw_normalize_address` pela CLI do DuckDB ou bindings Node sem escrever scripts personalizados.
- **Não substitui o alinhamento do corpus:** Os construtores de corpus de treinamento em `packages/corpus/` derivam spans BIO de registros de origem autoritativos em vez de inferência do modelo; executar análise neural na geração do conjunto de treinamento introduziria rótulos circulares e vazamento de holdout.
- **Orientação de recursos em varreduras em escala de corpus:** Mantenha `SET threads` e `SET memory_limit` limitados (em linha com `packages/corpus/lib/parquet/duckdb.ts`), pois cada thread de trabalho concorrente do DuckDB retira um scratchpad de inferência reutilizável do pool interno do `Parser`.

## Licenciamento

O Mailwoman e o `duckdb-mailwoman` possuem licença dupla sob:

- **Código aberto:** `AGPL-3.0-only` (veja [`LICENSE`](LICENSE))
- **Comercial:** `LicenseRef-Commercial` (contrato separado por escrito com a Sister Software)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

Observe que `description.yml` lista `license: AGPL-3.0-only` para compatibilidade com validadores SPDX de identificador único no DuckDB Community Extensions. Operadores de nuvem, SaaS e BI proprietário que não puderem cumprir os termos de copyleft de rede da AGPL-3.0-only podem entrar em contato com **hello@sister.software** para uma licença comercial.
