<p align="center">
  <a href="./README.md"><img src="https://mailwoman.post/img/badges/lang-en-inactive.svg" alt="English"></a>
  <a href="./README.de.md"><img src="https://mailwoman.post/img/badges/lang-de-inactive.svg" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://mailwoman.post/img/badges/lang-es-inactive.svg" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://mailwoman.post/img/badges/lang-fr-inactive.svg" alt="Français"></a>
  <a href="./README.it.md"><img src="https://mailwoman.post/img/badges/lang-it-active.svg" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://mailwoman.post/img/badges/lang-pt-BR-inactive.svg" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://mailwoman.post/img/badges/lang-ar-inactive.svg" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://mailwoman.post/img/badges/lang-zh-Hans-inactive.svg" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://mailwoman.post/img/badges/lang-zh-Hant-inactive.svg" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://mailwoman.post/img/badges/lang-ja-inactive.svg" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://mailwoman.post/img/badges/lang-ko-inactive.svg" alt="한국어"></a>
</p>

# duckdb-mailwoman

Estensione community per DuckDB dedicata al parsing neurale offline degli indirizzi postali e alla normalizzazione maiuscole/minuscole, realizzata interamente in Rust su [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse).

## Funzioni SQL

### `mw_parse_address`

Analizza una stringa di indirizzo postale grezza utilizzando il transformer byte-stem int8 compatto `MWN1` di Mailwoman, i canali soft-feed e il decodificatore CRF Viterbi.

Overload:

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

Schema `STRUCT` restituito (tutti i campi sono `VARCHAR` nullable tranne `normalized_text`, che non è mai NULL per input non NULL):

| Campo | Descrizione |
| --- | --- |
| `house_number` | Numero civico o di edificio |
| `street` | Nome principale della via o arteria |
| `unit` | Appartamento, interno, piano o unità secondaria |
| `locality` | Città, comune o località |
| `dependent_locality` | Quartiere, circoscrizione o frazione |
| `region` | Stato, provincia o regione amministrativa |
| `postcode` | Codice di avviamento postale o ZIP |
| `country` | Nome o codice del paese |
| `venue` | Punto di interesse, attività o punto di riferimento |
| `normalized_text` | Input con maiuscole/minuscole normalizzate fornito all'encoder neurale |
| `locale_country` | Predizione del paese ISO 3166-1 alpha-2 ad alta confidenza dalla testa di locale (probabilità >= 0.8) |

Passare un parametro `locale` vuoto o composto solo da spazi (ad esempio `mw_parse_address(raw, COALESCE(country_col, ''))`) esegue il parsing senza suggerimento di locale.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

Applica la normalizzazione deterministica maiuscole/minuscole di Mailwoman (`mailwoman_parse::normalize_input_case`) senza caricare i pesi del modello.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

Convalida e carica immediatamente la directory dei pesi (`model.mwn1` e `model-card.json`), memorizza `Arc<Parser>` nella cache globale e la imposta come directory del modello predefinita per il processo DuckDB corrente. Restituisce il percorso canonico della directory.

## Configurazione dei pesi del modello

I pesi (`model.mwn1` e i lessici di runtime) non vengono mai incorporati nel binario dell'estensione. Quando `mw_parse_address` viene eseguita, l'estensione risolve la directory dei pesi in questo ordine:

1. Terzo argomento esplicito: `mw_parse_address(raw, locale, '/path/to/weights')`
2. Override di processo configurato tramite `SELECT mw_set_model_dir('/path/to/weights')`
3. Variabile d'ambiente `MAILWOMAN_MODEL_DIR` (percorso diretto contenente `model.mwn1` e `model-card.json`)
4. Variabile d'ambiente `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` (`<overlay>` direttamente se `model.mwn1` è presente, altrimenti `<overlay>/en-us`)
5. Variabile d'ambiente `MAILWOMAN_DATA_ROOT` (`$MAILWOMAN_DATA_ROOT/weights/en-us`, con fallback automatico dei lessici su `$MAILWOMAN_DATA_ROOT/gazetteer`)

I parser caricati sono memorizzati globalmente in cache in un `RwLock<HashMap<PathBuf, Arc<Parser>>>`. Poiché `mailwoman_parse::Parser` è `Send + Sync` con scratchpad in pool per ciascuna chiamata, le query ripetute e le scansioni multi-thread di DuckDB riutilizzano una sola allocazione immutabile del modello su milioni di righe. Le directory dei pesi mancanti o non valide restituiscono un errore SQL chiaro anziché provocare un panic.

## Compilazione e caricamento in locale

Prerequisiti: toolchain Rust (stable), Python 3 e CLI DuckDB (`v1.2+` / `v2.0+`).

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

Sostituire `libmailwoman.so` e `linux_amd64` con `libmailwoman.dylib` + `osx_arm64` / `osx_amd64` su macOS, oppure `target/release/mailwoman.dll` + `windows_amd64` su Windows.

> **Nota per Windows:** Finché `mailwoman-parse` non verrà pubblicato su crates.io, il checkout Git di Cargo di `sister-software/mailwoman` fallisce su NTFS perché `packages/dictionaries/` contiene tre nomi di file Who's On First con i due punti (`name:eng_x_preferred.txt`). Su Windows, eseguire uno sparse-checkout dei crate Rust (escludendo `packages/dictionaries/`) e aggiungere un file locale `.cargo/config.toml` con `[patch."https://github.com/sister-software/mailwoman.git"]` che punti `mailwoman-parse` e `neural-infer` a quello sparse-checkout (vedere `.github/workflows/ci.yml`).

Caricare la build locale non firmata in DuckDB:

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## Esempio GeoParquet + DuckDB Spatial

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) converte [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) in un file GeoParquet con `ST_Point(lon, lat)`, lo rilegge con `read_parquet` e combina `mw_parse_address` con le funzioni DuckDB Spatial (`ST_X`, `ST_Y`, `ST_AsText`):

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## Supporto piattaforme

| Piattaforma | Stato |
| --- | --- |
| `linux_amd64`, `linux_arm64` | Supportato (ABI nativa `C_STRUCT` `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | Supportato (ABI nativa `C_STRUCT` `v1.2.0`) |
| `windows_amd64` | Supportato (ABI nativa `C_STRUCT` `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | Rinviato — i runtime dei browser non dispongono di accesso al filesystem locale per caricare pesi `MWN1` da oltre 22 MB e lessici binari |

## Valutazione per il dogfooding DuckDB Parquet sui corpus (`packages/corpus/`)

Il monorepo Mailwoman esegue già DuckDB (`@duckdb/node-api` tramite `packages/corpus/lib/parquet/duckdb.ts`) per interrogare e unire snapshot Parquet di Overture, gazetteer e registri entro limiti di host controllati (`DUCKDB_MEMORY_SHARE = 0.25`, `DUCKDB_THREAD_SHARE = 0.25` e directory di spill `$MAILWOMAN_DATA_ROOT/tmp/duckdb`).

- **Adatto al dogfooding:** Audit SQL interattivi su slice di errore, controlli di normalizzazione e query di regressione su modelli candidati direttamente su file Parquet held-out o Overture (`read_parquet(...)`) usando `mw_parse_address` e `mw_normalize_address` dalla CLI di DuckDB o dai binding Node senza scrivere script personalizzati.
- **Non sostituisce l'allineamento del corpus:** I builder dei corpus di addestramento in `packages/corpus/` derivano gli span BIO da registri sorgente autorevoli anziché dall'inferenza del modello; eseguire il parsing neurale durante la generazione del set di addestramento introdurrebbe etichette circolari e perdite dell'holdout.
- **Indicazioni sulle risorse per scansioni su scala corpus:** Mantenere `SET threads` e `SET memory_limit` limitati (coerentemente con `packages/corpus/lib/parquet/duckdb.ts`) poiché ogni thread worker concorrente di DuckDB preleva uno scratchpad di inferenza riutilizzabile dal pool interno di `Parser`.

## Licenze

Mailwoman e `duckdb-mailwoman` sono concessi con doppia licenza:

- **Open Source:** `AGPL-3.0-only` (vedere [`LICENSE`](LICENSE))
- **Commerciale:** `LicenseRef-Commercial` (accordo scritto separato con Sister Software)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

Si noti che `description.yml` indica `license: AGPL-3.0-only` per compatibilità con i validatori SPDX a singolo identificatore in DuckDB Community Extensions. Gli operatori cloud, SaaS e di BI proprietaria che non possono rispettare i termini copyleft di rete di AGPL-3.0-only possono contattare **hello@sister.software** per una licenza commerciale.
