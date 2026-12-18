<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-1d40bc?style=flat-square" alt="Español"></a>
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

Extensión comunitaria de DuckDB para análisis neuronal sin conexión de direcciones postales y normalización de mayúsculas/minúsculas, escrita íntegramente en Rust sobre [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse).

## Funciones SQL

### `mw_parse_address`

Analiza una cadena de dirección postal sin procesar mediante el transformador `MWN1` byte-stem int8 empaquetado de Mailwoman, canales soft-feed y decodificador CRF Viterbi.

Sobrecargas:

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

Esquema `STRUCT` devuelto (todos los campos son `VARCHAR` que admiten NULL, excepto `normalized_text`, que nunca es NULL para entradas no nulas):

| Campo | Descripción |
| --- | --- |
| `house_number` | Número de edificio o casa |
| `street` | Nombre principal de la calle o vía |
| `unit` | Apartamento, suite, planta o unidad secundaria |
| `locality` | Ciudad, localidad o pueblo |
| `dependent_locality` | Barrio, distrito o suburbio |
| `region` | Estado, provincia o región administrativa |
| `postcode` | Código postal o ZIP |
| `country` | Nombre o código de país |
| `venue` | Punto de interés, negocio o lugar de referencia |
| `normalized_text` | Entrada con mayúsculas/minúsculas normalizadas enviada al codificador neuronal |
| `locale_country` | Predicción de país ISO 3166-1 alfa-2 con alta confianza desde la cabeza de configuración regional (probabilidad >= 0.8) |

Pasar un parámetro `locale` vacío o compuesto solo de espacios (por ejemplo `mw_parse_address(raw, COALESCE(country_col, ''))`) realiza el análisis sin pista regional.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

Aplica la normalización determinista de mayúsculas y minúsculas de Mailwoman (`mailwoman_parse::normalize_input_case`) sin cargar pesos del modelo.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

Valida y carga de forma anticipada el directorio de pesos (`model.mwn1` y `model-card.json`), almacena el `Arc<Parser>` en la caché global y lo establece como directorio de modelo predeterminado para el proceso actual de DuckDB. Devuelve la ruta de directorio canonizada.

## Configuración de pesos del modelo

Los pesos (`model.mwn1` y los léxicos en tiempo de ejecución) nunca se incrustan en el binario de la extensión. Cuando se ejecuta `mw_parse_address`, la extensión resuelve el directorio de pesos en este orden:

1. Tercer argumento explícito: `mw_parse_address(raw, locale, '/path/to/weights')`
2. Sobrescritura del proceso configurada mediante `SELECT mw_set_model_dir('/path/to/weights')`
3. Variable de entorno `MAILWOMAN_MODEL_DIR` (ruta directa que contiene `model.mwn1` y `model-card.json`)
4. Variable de entorno `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` (`<overlay>` directamente si `model.mwn1` está presente; de lo contrario, `<overlay>/en-us`)
5. Variable de entorno `MAILWOMAN_DATA_ROOT` (`$MAILWOMAN_DATA_ROOT/weights/en-us`, con respaldo automático de léxicos en `$MAILWOMAN_DATA_ROOT/gazetteer`)

Los analizadores cargados se almacenan en caché globalmente en un `RwLock<HashMap<PathBuf, Arc<Parser>>>`. Dado que `mailwoman_parse::Parser` es `Send + Sync` con búferes temporales agrupados por llamada, las consultas repetidas y los escaneos multihilo de DuckDB reutilizan una única asignación inmutable del modelo a lo largo de millones de filas. Los directorios de pesos ausentes o no válidos devuelven un error SQL accionable en lugar de provocar un pánico.

## Compilación y carga local

Requisitos previos: cadena de herramientas Rust (stable), Python 3 y la CLI de DuckDB (`v1.2+` / `v2.0+`).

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

Sustituya `libmailwoman.so` y `linux_amd64` por `libmailwoman.dylib` + `osx_arm64` / `osx_amd64` en macOS, o `target/release/mailwoman.dll` + `windows_amd64` en Windows.

> **Nota para Windows:** Hasta que `mailwoman-parse` se publique en crates.io, la descarga por Git de Cargo de `sister-software/mailwoman` falla en NTFS porque `packages/dictionaries/` contiene tres nombres de archivo de Who's On First con dos puntos (`name:eng_x_preferred.txt`). En Windows, haga un sparse-checkout de los crates de Rust (excluyendo `packages/dictionaries/`) y añada un `.cargo/config.toml` local con `[patch."https://github.com/sister-software/mailwoman.git"]` apuntando `mailwoman-parse` y `neural-infer` a ese sparse-checkout (consulte `.github/workflows/ci.yml`).

Cargue la compilación local sin firmar en DuckDB:

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## Ejemplo de GeoParquet + DuckDB Spatial

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) convierte [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) en un archivo GeoParquet con `ST_Point(lon, lat)`, lo vuelve a leer con `read_parquet` y combina `mw_parse_address` con funciones de DuckDB Spatial (`ST_X`, `ST_Y`, `ST_AsText`):

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## Compatibilidad de plataformas

| Plataforma | Estado |
| --- | --- |
| `linux_amd64`, `linux_arm64` | Compatible (ABI nativa `C_STRUCT` `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | Compatible (ABI nativa `C_STRUCT` `v1.2.0`) |
| `windows_amd64` | Compatible (ABI nativa `C_STRUCT` `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | Diferido — los entornos de navegador carecen de acceso al sistema de archivos local para cargar pesos `MWN1` de más de 22 MB y léxicos binarios |

## Evaluación de uso interno en DuckDB Parquet para corpus (`packages/corpus/`)

El monorepo de Mailwoman ya ejecuta DuckDB (`@duckdb/node-api` mediante `packages/corpus/lib/parquet/duckdb.ts`) para consultar y unir instantáneas Parquet de Overture, nomenclátores y registros bajo límites acotados de host (`DUCKDB_MEMORY_SHARE = 0.25`, `DUCKDB_THREAD_SHARE = 0.25` y directorio de volcado `$MAILWOMAN_DATA_ROOT/tmp/duckdb`).

- **Buen caso de uso interno:** Auditorías interactivas SQL por segmentos de error, comprobaciones de normalización y consultas de regresión de modelos candidatos directamente sobre archivos Parquet de evaluación reservada u Overture (`read_parquet(...)`) usando `mw_parse_address` y `mw_normalize_address` desde la CLI de DuckDB o los enlaces de Node sin escribir scripts personalizados.
- **No sustituye la alineación de corpus:** Los constructores de corpus de entrenamiento en `packages/corpus/` derivan etiquetas BIO a partir de registros fuente autoritativos en lugar de inferencia del modelo; ejecutar análisis neuronal durante la generación del conjunto de entrenamiento introduciría etiquetas circulares y fugas del conjunto reservado.
- **Guía de recursos en escaneos a escala de corpus:** Mantenga `SET threads` y `SET memory_limit` acotados (en línea con `packages/corpus/lib/parquet/duckdb.ts`), ya que cada hilo de trabajo concurrente de DuckDB toma un scratchpad de inferencia reutilizable del grupo interno de `Parser`.

## Licencias

Mailwoman y `duckdb-mailwoman` tienen doble licencia bajo:

- **Código abierto:** `AGPL-3.0-only` (véase [`LICENSE`](LICENSE))
- **Comercial:** `LicenseRef-Commercial` (acuerdo separado por escrito con Sister Software)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

Tenga en cuenta que `description.yml` indica `license: AGPL-3.0-only` por compatibilidad con validadores SPDX de un solo identificador en DuckDB Community Extensions. Los operadores de nube, SaaS y BI propietarios que no puedan cumplir las condiciones de copyleft en red de AGPL-3.0-only pueden escribir a **hello@sister.software** para obtener una licencia comercial.
