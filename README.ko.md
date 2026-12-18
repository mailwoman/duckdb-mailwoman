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
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-334155?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-1d40bc?style=flat-square" alt="한국어"></a>
</p>

# duckdb-mailwoman

오프라인 신경망 우편 주소 파싱과 대소문자 정규화를 위한 DuckDB 커뮤니티 확장 기능으로, [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse) 위에 순수 Rust로 구현되었습니다.

## SQL 함수

### `mw_parse_address`

Mailwoman의 패킹된 int8 `MWN1` 바이트-스템 트랜스포머, soft-feed 채널, CRF Viterbi 디코더를 사용하여 원시 우편 주소 문자열을 파싱합니다.

오버로드:

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

반환되는 `STRUCT` 스키마(NULL이 아닌 입력에 대해 항상 non-null인 `normalized_text`를 제외하고 모든 필드는 nullable `VARCHAR`입니다):

| 필드 | 설명 |
| --- | --- |
| `house_number` | 건물 번호 또는 번지 |
| `street` | 주 도로명 / 거리 이름 |
| `unit` | 아파트, 호실, 층 또는 보조 단위 |
| `locality` | 시, 읍, 면 또는 마을 |
| `dependent_locality` | 동, 구 또는 교외 지역 |
| `region` | 주, 도 또는 행정 구역 |
| `postcode` | 우편번호 또는 ZIP 코드 |
| `country` | 국가 이름 또는 코드 |
| `venue` | 관심 지점(POI) / 상호 / 랜드마크 이름 |
| `normalized_text` | 신경망 인코더에 전달되는 대소문자 정규화 입력 |
| `locale_country` | 로케일 헤드에서 나온 신뢰도 높은 ISO 3166-1 alpha-2 국가 예측(확률 >= 0.8) |

비어 있거나 공백만 있는 `locale`(예: `mw_parse_address(raw, COALESCE(country_col, ''))`)을 전달하면 로케일 힌트 없이 파싱합니다.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

모델 가중치를 로드하지 않고 Mailwoman의 결정론적 대소문자 정규화(`mailwoman_parse::normalize_input_case`)를 적용합니다.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

가중치 디렉터리(`model.mwn1` 및 `model-card.json`)를 검증하고 즉시 로드한 뒤 `Arc<Parser>`를 전역 캐시에 저장하고 현재 DuckDB 프로세스의 기본 모델 디렉터리로 설정합니다. 정규화된(canonicalized) 디렉터리 경로를 반환합니다.

## 모델 가중치 구성

가중치(`model.mwn1` 및 런타임 사전)는 확장 바이너리에 절대 내장되지 않습니다. `mw_parse_address`가 실행되면 확장 기능은 다음 순서로 가중치 디렉터리를 찾습니다:

1. 명시적 세 번째 인수: `mw_parse_address(raw, locale, '/path/to/weights')`
2. `SELECT mw_set_model_dir('/path/to/weights')`로 설정된 프로세스 재정의
3. `MAILWOMAN_MODEL_DIR` 환경 변수(`model.mwn1`과 `model-card.json`이 직접 들어 있는 경로)
4. `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` 환경 변수(`model.mwn1`이 있으면 `<overlay>` 직접 사용, 없으면 `<overlay>/en-us`)
5. `MAILWOMAN_DATA_ROOT` 환경 변수(`$MAILWOMAN_DATA_ROOT/weights/en-us`, `$MAILWOMAN_DATA_ROOT/gazetteer` 사전 자동 폴백 포함)

로드된 파서는 `RwLock<HashMap<PathBuf, Arc<Parser>>>`에 전역 캐시됩니다. `mailwoman_parse::Parser`는 호출당 풀링된 스크래치패드를 갖춘 `Send + Sync` 타입이므로, 반복 쿼리와 멀티스레드 DuckDB 스캔이 수백만 행에 걸쳐 하나의 불변 모델 할당을 재사용합니다. 가중치 디렉터리가 없거나 유효하지 않으면 패닉하지 않고 조치 가능한 SQL 오류를 반환합니다.

## 로컬 빌드 및 로드

사전 요구 사항: Rust 툴체인(stable), Python 3, DuckDB CLI(`v1.2+` / `v2.0+`).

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

macOS에서는 `libmailwoman.so`와 `linux_amd64`를 `libmailwoman.dylib` + `osx_arm64` / `osx_amd64`로, Windows에서는 `target/release/mailwoman.dll` + `windows_amd64`로 바꾸세요.

> **Windows 참고 사항:** `mailwoman-parse`가 crates.io에 게시되기 전까지, `packages/dictionaries/`에 콜론이 포함된 Who's On First 파일 이름 3개(`name:eng_x_preferred.txt`)가 있어 Cargo의 `sister-software/mailwoman` Git 체크아웃이 NTFS에서 실패합니다. Windows에서는 `packages/dictionaries/`를 제외하고 Rust 크레이트를 sparse-checkout한 뒤, 로컬 `.cargo/config.toml`에 `[patch."https://github.com/sister-software/mailwoman.git"]`를 추가하여 `mailwoman-parse`와 `neural-infer`가 해당 sparse-checkout을 가리키도록 설정하세요(`.github/workflows/ci.yml` 참고).

서명되지 않은 로컬 빌드를 DuckDB에서 로드합니다:

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## GeoParquet + DuckDB Spatial 예제

[`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql)은 [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv)를 `ST_Point(lon, lat)`로 GeoParquet 파일로 변환하고, `read_parquet`로 다시 읽은 뒤 `mw_parse_address`를 DuckDB Spatial 함수(`ST_X`, `ST_Y`, `ST_AsText`)와 함께 실행합니다:

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## 플랫폼 지원

| 플랫폼 | 상태 |
| --- | --- |
| `linux_amd64`, `linux_arm64` | 지원(네이티브 `C_STRUCT` ABI `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | 지원(네이티브 `C_STRUCT` ABI `v1.2.0`) |
| `windows_amd64` | 지원(네이티브 `C_STRUCT` ABI `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | 보류 — 브라우저 런타임에는 22+ MB `MWN1` 가중치 및 바이너리 사전을 로드할 로컬 파일 시스템 접근 권한이 없습니다 |

## 코퍼스 DuckDB Parquet 도그푸딩 평가 (`packages/corpus/`)

Mailwoman 모노레포는 이미 제한된 호스트 한도(`DUCKDB_MEMORY_SHARE = 0.25`, `DUCKDB_THREAD_SHARE = 0.25`, 스필 디렉터리 `$MAILWOMAN_DATA_ROOT/tmp/duckdb`) 내에서 Overture, 지명 사전, 대장 Parquet 스냅샷을 조회하고 조인하기 위해 DuckDB(`packages/corpus/lib/parquet/duckdb.ts`를 통한 `@duckdb/node-api`)를 실행하고 있습니다.

- **도그푸딩에 적합한 용도:** 별도 스크립트를 작성하지 않고 DuckDB CLI 또는 Node 바인딩에서 `mw_parse_address`와 `mw_normalize_address`를 사용해 홀드아웃 또는 Overture Parquet 파일(`read_parquet(...)`)을 대상으로 대화형 SQL 오류 슬라이스 감사, 정규화 확인, 후보 모델 회귀 쿼리를 직접 실행하는 작업.
- **코퍼스 정렬을 대체하지 않음:** `packages/corpus/`의 학습 코퍼스 빌더는 모델 추론이 아니라 권위 있는 원본 대장에서 BIO 스팬을 도출합니다. 학습 데이터 생성 과정에서 신경망 파싱을 실행하면 순환 레이블과 홀드아웃 누출이 발생합니다.
- **코퍼스 규모 스캔 시 리소스 지침:** 동시 실행되는 각 DuckDB 워커 스레드가 `Parser`의 내부 스크래치 풀에서 재사용 가능한 추론 스크래치패드를 대여하므로 `SET threads`와 `SET memory_limit`을 제한된 값으로 유지하세요(`packages/corpus/lib/parquet/duckdb.ts`와 일치).

## 라이선스

Mailwoman과 `duckdb-mailwoman`은 다음 이중 라이선스로 제공됩니다:

- **오픈 소스:** `AGPL-3.0-only`([`LICENSE`](LICENSE) 참조)
- **상업용:** `LicenseRef-Commercial`(Sister Software와의 별도 서면 계약)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

DuckDB Community Extensions의 단일 ID SPDX 검증기와의 호환성을 위해 `description.yml`에는 `license: AGPL-3.0-only`가 기재되어 있습니다. AGPL-3.0-only의 네트워크 카피레프트 조항을 준수할 수 없는 클라우드, SaaS 및 독점 BI 운영자는 상업용 라이선스에 대해 **hello@sister.software**로 문의할 수 있습니다.
