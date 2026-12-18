<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-334155?style=flat-square" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-1d40bc?style=flat-square" alt="Français"></a>
  <a href="./README.it.md"><img src="https://img.shields.io/badge/lang-Italiano-334155?style=flat-square" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-334155?style=flat-square" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://img.shields.io/badge/lang-%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-334155?style=flat-square" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://img.shields.io/badge/lang-%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://img.shields.io/badge/lang-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-334155?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-334155?style=flat-square" alt="한국어"></a>
</p>

# duckdb-mailwoman

Extension communautaire DuckDB pour l'analyse neuronale hors ligne d'adresses postales et la normalisation de la casse, construite entièrement en Rust sur [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse).

## Fonctions SQL

### `mw_parse_address`

Analyse une chaîne d'adresse postale brute à l'aide du transformeur byte-stem int8 compact `MWN1` de Mailwoman, des canaux soft-feed et du décodeur CRF Viterbi.

Surcharges :

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

Schéma `STRUCT` renvoyé (tous les champs sont des `VARCHAR` nullables sauf `normalized_text`, qui est non nul pour les entrées non nulles) :

| Champ | Description |
| --- | --- |
| `house_number` | Numéro d'immeuble ou de maison |
| `street` | Nom principal de la rue ou de la voie |
| `unit` | Appartement, suite, étage ou unité secondaire |
| `locality` | Ville, commune ou village |
| `dependent_locality` | Quartier, arrondissement ou banlieue |
| `region` | État, province ou région administrative |
| `postcode` | Code postal ou code ZIP |
| `country` | Nom ou code de pays |
| `venue` | Point d'intérêt, entreprise ou lieu emblématique |
| `normalized_text` | Entrée à casse normalisée transmise à l'encodeur neuronal |
| `locale_country` | Prédiction de pays ISO 3166-1 alpha-2 fiable issue de la tête de locale (probabilité >= 0.8) |

Passer une `locale` vide ou composée uniquement d'espaces (par exemple `mw_parse_address(raw, COALESCE(country_col, ''))`) effectue l'analyse sans indice de locale.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

Applique la normalisation déterministe de la casse de Mailwoman (`mailwoman_parse::normalize_input_case`) sans charger les poids du modèle.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

Valide et charge immédiatement le répertoire de poids (`model.mwn1` et `model-card.json`), stocke l'`Arc<Parser>` dans le cache global et le définit comme répertoire de modèle par défaut pour le processus DuckDB courant. Renvoie le chemin canonique du répertoire.

## Configuration des poids du modèle

Les poids (`model.mwn1` et les lexiques d'exécution) ne sont jamais embarqués dans le binaire de l'extension. Lors de l'exécution de `mw_parse_address`, l'extension résout le répertoire des poids dans l'ordre suivant :

1. 3e argument explicite : `mw_parse_address(raw, locale, '/path/to/weights')`
2. Surcharge de processus configurée par `SELECT mw_set_model_dir('/path/to/weights')`
3. Variable d'environnement `MAILWOMAN_MODEL_DIR` (chemin direct contenant `model.mwn1` et `model-card.json`)
4. Variable d'environnement `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` (`<overlay>` directement si `model.mwn1` est présent, sinon `<overlay>/en-us`)
5. Variable d'environnement `MAILWOMAN_DATA_ROOT` (`$MAILWOMAN_DATA_ROOT/weights/en-us`, avec repli automatique des lexiques sur `$MAILWOMAN_DATA_ROOT/gazetteer`)

Les analyseurs chargés sont mis en cache globalement dans un `RwLock<HashMap<PathBuf, Arc<Parser>>>`. Comme `mailwoman_parse::Parser` est `Send + Sync` avec des tampons de travail mutualisés par appel, les requêtes répétées et les parcours multithreads de DuckDB réutilisent une seule allocation immuable du modèle sur des millions de lignes. Les répertoires de poids absents ou invalides renvoient une erreur SQL exploitable au lieu de provoquer un panic.

## Compilation et chargement en local

Prérequis : chaîne d'outils Rust (stable), Python 3 et la CLI DuckDB (`v1.2+` / `v2.0+`).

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

Remplacez `libmailwoman.so` et `linux_amd64` par `libmailwoman.dylib` + `osx_arm64` / `osx_amd64` sur macOS, ou `target/release/mailwoman.dll` + `windows_amd64` sur Windows.

> **Remarque Windows :** Tant que `mailwoman-parse` n'est pas publié sur crates.io, l'extraction Git de `sister-software/mailwoman` par Cargo échoue sur NTFS car `packages/dictionaries/` contient trois noms de fichiers Who's On First comportant des deux-points (`name:eng_x_preferred.txt`). Sous Windows, effectuez un sparse-checkout des crates Rust (en excluant `packages/dictionaries/`) et ajoutez un fichier local `.cargo/config.toml` contenant `[patch."https://github.com/sister-software/mailwoman.git"]` pour faire pointer `mailwoman-parse` et `neural-infer` vers ce sparse-checkout (voir `.github/workflows/ci.yml`).

Chargez la compilation locale non signée dans DuckDB :

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## Exemple GeoParquet + DuckDB Spatial

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) convertit [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) en fichier GeoParquet avec `ST_Point(lon, lat)`, le relit avec `read_parquet` et combine `mw_parse_address` avec des fonctions DuckDB Spatial (`ST_X`, `ST_Y`, `ST_AsText`) :

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## Prise en charge des plateformes

| Plateforme | Statut |
| --- | --- |
| `linux_amd64`, `linux_arm64` | Pris en charge (ABI native `C_STRUCT` `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | Pris en charge (ABI native `C_STRUCT` `v1.2.0`) |
| `windows_amd64` | Pris en charge (ABI native `C_STRUCT` `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | Reporté — les moteurs de navigateur ne disposent pas d'accès au système de fichiers local pour charger des poids `MWN1` de plus de 22 Mo et des lexiques binaires |

## Évaluation d'usage interne DuckDB Parquet pour les corpus (`packages/corpus/`)

Le monorepo Mailwoman exécute déjà DuckDB (`@duckdb/node-api` via `packages/corpus/lib/parquet/duckdb.ts`) pour interroger et joindre les instantanés Parquet d'Overture, des nomenclatures géographiques et des registres sous des limites d'hôte bornées (`DUCKDB_MEMORY_SHARE = 0.25`, `DUCKDB_THREAD_SHARE = 0.25` et répertoire de débordement `$MAILWOMAN_DATA_ROOT/tmp/duckdb`).

- **Pertinent pour l'usage interne :** Audits SQL interactifs par tranche d'erreur, vérifications de normalisation et requêtes de régression sur des modèles candidats directement sur les fichiers Parquet de validation ou d'Overture (`read_parquet(...)`) avec `mw_parse_address` et `mw_normalize_address` depuis la CLI DuckDB ou les liaisons Node, sans écrire de scripts dédiés.
- **Ne remplace pas l'alignement du corpus :** Les générateurs de corpus d'entraînement dans `packages/corpus/` dérivent les étiquettes BIO à partir de registres sources faisant autorité plutôt que de l'inférence du modèle ; exécuter l'analyse neuronale dans la génération du jeu d'entraînement introduirait des étiquettes circulaires et des fuites de données de validation.
- **Recommandations de ressources pour les scans à l'échelle du corpus :** Maintenez `SET threads` et `SET memory_limit` bornés (comme dans `packages/corpus/lib/parquet/duckdb.ts`), car chaque thread de travail DuckDB concurrent emprunte un tampon d'inférence réutilisable dans le pool interne de `Parser`.

## Licences

Mailwoman et `duckdb-mailwoman` sont sous double licence :

- **Open Source :** `AGPL-3.0-only` (voir [`LICENSE`](LICENSE))
- **Commerciale :** `LicenseRef-Commercial` (accord écrit séparé auprès de Sister Software)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

Notez que `description.yml` indique `license: AGPL-3.0-only` pour assurer la compatibilité avec les validateurs SPDX à identifiant unique dans DuckDB Community Extensions. Les opérateurs cloud, SaaS et de BI propriétaires ne pouvant pas respecter les clauses de copyleft réseau d'AGPL-3.0-only peuvent contacter **hello@sister.software** pour obtenir une licence commerciale.
