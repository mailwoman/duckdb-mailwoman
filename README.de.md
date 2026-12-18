<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-1d40bc?style=flat-square" alt="Deutsch"></a>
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

DuckDB-Community-Extension für offline ausführbares neuronales Postadressen-Parsing und Groß-/Kleinschreibungs-Normalisierung, vollständig in Rust auf Basis von [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse) entwickelt.

## SQL-Funktionen

### `mw_parse_address`

Zerlegt eine rohe Postadressenzeichenkette mit Mailwomans gepacktem int8-`MWN1`-Byte-Stem-Transformer, Soft-Feed-Kanälen und CRF-Viterbi-Decoder.

Überladungen:

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

Zurückgegebenes `STRUCT`-Schema (alle Felder sind nullable `VARCHAR` außer `normalized_text`, das für nicht-leere Eingaben stets nicht-NULL ist):

| Feld | Beschreibung |
| --- | --- |
| `house_number` | Gebäude- oder Hausnummer |
| `street` | Primärer Straßen- oder Verkehrswegname |
| `unit` | Wohnung, Suite, Etage oder sonstige Untereinheit |
| `locality` | Stadt, Gemeinde oder Ort |
| `dependent_locality` | Stadtteil, Bezirk oder Vorort |
| `region` | Bundesland, Provinz oder Verwaltungsregion |
| `postcode` | Postleitzahl oder ZIP-Code |
| `country` | Ländername oder Ländercode |
| `venue` | Point of Interest, Unternehmen oder Wahrzeichen |
| `normalized_text` | Groß-/kleinschreibungsnormalisierte Eingabe für den neuronalen Encoder |
| `locale_country` | Konfidente ISO-3166-1-Alpha-2-Ländervorhersage des Locale-Kopfes (Wahrscheinlichkeit >= 0.8) |

Die Übergabe einer leeren oder nur aus Leerzeichen bestehenden `locale` (zum Beispiel `mw_parse_address(raw, COALESCE(country_col, ''))`) parst ohne Locale-Hinweis.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

Wendet Mailwomans deterministische Groß-/Kleinschreibungs-Normalisierung (`mailwoman_parse::normalize_input_case`) ohne Laden von Modellgewichten an.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

Validiert und lädt das Gewichtsverzeichnis (`model.mwn1` und `model-card.json`) unmittelbar, speichert das `Arc<Parser>` im globalen Cache und setzt es als Standard-Modellverzeichnis für den aktuellen DuckDB-Prozess. Gibt den kanonisierten Verzeichnispfad zurück.

## Konfiguration der Modellgewichte

Gewichte (`model.mwn1` und Laufzeitlexika) werden niemals in die Erweiterungsbinärdatei eingebettet. Bei Ausführung von `mw_parse_address` löst die Erweiterung das Gewichtsverzeichnis in dieser Reihenfolge auf:

1. Explizites 3. Argument: `mw_parse_address(raw, locale, '/path/to/weights')`
2. Prozess-Überschreibung über `SELECT mw_set_model_dir('/path/to/weights')`
3. Umgebungsvariable `MAILWOMAN_MODEL_DIR` (direkter Pfad mit `model.mwn1` und `model-card.json`)
4. Umgebungsvariable `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` (`<overlay>` direkt, wenn `model.mwn1` vorhanden ist, andernfalls `<overlay>/en-us`)
5. Umgebungsvariable `MAILWOMAN_DATA_ROOT` (`$MAILWOMAN_DATA_ROOT/weights/en-us`, mit automatischem Lexikon-Fallback auf `$MAILWOMAN_DATA_ROOT/gazetteer`)

Geladene Parser werden global in einem `RwLock<HashMap<PathBuf, Arc<Parser>>>` zwischengespeichert. Da `mailwoman_parse::Parser` `Send + Sync` ist und gepoolte Arbeitsbereiche pro Aufruf verwendet, nutzen wiederholte Abfragen und mehrthreadige DuckDB-Scans eine einzige unveränderliche Modell-Allokation über Millionen von Zeilen hinweg. Fehlende oder ungültige Gewichtsverzeichnisse liefern einen aussagekräftigen SQL-Fehler, statt abzubrechen.

## Lokal bauen und laden

Voraussetzungen: Rust-Toolchain (stable), Python 3 und die DuckDB-CLI (`v1.2+` / `v2.0+`).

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

Ersetzen Sie `libmailwoman.so` und `linux_amd64` auf macOS durch `libmailwoman.dylib` + `osx_arm64` / `osx_amd64`, oder auf Windows durch `target/release/mailwoman.dll` + `windows_amd64`.

> **Windows-Hinweis:** Bis `mailwoman-parse` auf crates.io veröffentlicht ist, schlägt Cargos Git-Checkout von `sister-software/mailwoman` auf NTFS fehl, weil `packages/dictionaries/` drei Who's-On-First-Dateinamen mit Doppelpunkten enthält (`name:eng_x_preferred.txt`). Führen Sie unter Windows einen Sparse-Checkout der Rust-Crates (ohne `packages/dictionaries/`) aus und fügen Sie in einer lokalen `.cargo/config.toml` einen Eintrag `[patch."https://github.com/sister-software/mailwoman.git"]` hinzu, der `mailwoman-parse` und `neural-infer` auf diesen Sparse-Checkout verweist (siehe `.github/workflows/ci.yml`).

Unsignierten lokalen Build in DuckDB laden:

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## GeoParquet- + DuckDB-Spatial-Beispiel

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) wandelt [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) mit `ST_Point(lon, lat)` in eine GeoParquet-Datei um, liest sie mit `read_parquet` wieder ein und kombiniert `mw_parse_address` mit DuckDB-Spatial-Funktionen (`ST_X`, `ST_Y`, `ST_AsText`):

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## Plattformunterstützung

| Plattform | Status |
| --- | --- |
| `linux_amd64`, `linux_arm64` | Unterstützt (natives `C_STRUCT`-ABI `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | Unterstützt (natives `C_STRUCT`-ABI `v1.2.0`) |
| `windows_amd64` | Unterstützt (natives `C_STRUCT`-ABI `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | Zurückgestellt — Browser-Laufzeiten haben keinen lokalen Dateisystemzugriff zum Laden von 22+ MB `MWN1`-Gewichten und binären Lexika |

## Bewertung für Corpus-DuckDB-Parquet-Dogfooding (`packages/corpus/`)

Das Mailwoman-Monorepo nutzt bereits DuckDB (`@duckdb/node-api` über `packages/corpus/lib/parquet/duckdb.ts`), um Overture-, Gazetteer- und Register-Parquet-Snapshots unter begrenzten Host-Grenzen (`DUCKDB_MEMORY_SHARE = 0.25`, `DUCKDB_THREAD_SHARE = 0.25` und Spill-Verzeichnis `$MAILWOMAN_DATA_ROOT/tmp/duckdb`) abzufragen und zu verknüpfen.

- **Gut geeignet für Dogfooding:** Interaktive SQL-Fehler-Slice-Audits, Normalisierungsprüfungen und Regressionsabfragen für Kandidatenmodelle direkt über Held-out- oder Overture-Parquet-Dateien (`read_parquet(...)`) mit `mw_parse_address` und `mw_normalize_address` aus der DuckDB-CLI oder Node-Bindings, ohne eigene Skripte zu schreiben.
- **Kein Ersatz für Corpus-Alignment:** Trainingskorpus-Builder in `packages/corpus/` leiten BIO-Spans aus autoritativen Quellregistern statt aus Modellinferenz ab; neuronales Parsing innerhalb der Trainingsdatenerzeugung würde zirkuläre Labels und Holdout-Leckagen einführen.
- **Ressourcenempfehlung bei korpusweiten Scans:** Halten Sie `SET threads` und `SET memory_limit` begrenzt (entsprechend `packages/corpus/lib/parquet/duckdb.ts`), da jeder gleichzeitige DuckDB-Worker-Thread einen wiederverwendbaren Inferenz-Scratchpad aus dem internen Scratch-Pool von `Parser` ausleiht.

## Lizenzierung

Mailwoman und `duckdb-mailwoman` stehen unter einer Doppellizenz:

- **Open Source:** `AGPL-3.0-only` (siehe [`LICENSE`](LICENSE))
- **Kommerziell:** `LicenseRef-Commercial` (gesonderte schriftliche Vereinbarung mit Sister Software)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

Beachten Sie, dass `description.yml` aus Kompatibilitätsgründen mit Single-ID-SPDX-Validatoren in DuckDB Community Extensions `license: AGPL-3.0-only` aufführt. Cloud-, SaaS- und proprietäre BI-Betreiber, die die Netzwerk-Copyleft-Bedingungen von AGPL-3.0-only nicht erfüllen können, wenden sich für eine kommerzielle Lizenz an **hello@sister.software**.
