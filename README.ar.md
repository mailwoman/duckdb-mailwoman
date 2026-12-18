<p align="center">
  <a href="./README.md"><img src="https://img.shields.io/badge/lang-English-334155?style=flat-square" alt="English"></a>
  <a href="./README.de.md"><img src="https://img.shields.io/badge/lang-Deutsch-334155?style=flat-square" alt="Deutsch"></a>
  <a href="./README.es.md"><img src="https://img.shields.io/badge/lang-Espa%C3%B1ol-334155?style=flat-square" alt="Español"></a>
  <a href="./README.fr.md"><img src="https://img.shields.io/badge/lang-Fran%C3%A7ais-334155?style=flat-square" alt="Français"></a>
  <a href="./README.it.md"><img src="https://img.shields.io/badge/lang-Italiano-334155?style=flat-square" alt="Italiano"></a>
  <a href="./README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-334155?style=flat-square" alt="Português (Brasil)"></a>
  <a href="./README.ar.md"><img src="https://img.shields.io/badge/lang-%D8%A7%D9%84%D8%B9%D8%B1%D8%A8%D9%8A%D8%A9-1d40bc?style=flat-square" alt="العربية"></a>
  <a href="./README.zh-Hans.md"><img src="https://img.shields.io/badge/lang-%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="简体中文"></a>
  <a href="./README.zh-Hant.md"><img src="https://img.shields.io/badge/lang-%E7%B9%81%E9%AB%94%E4%B8%AD%E6%96%87-334155?style=flat-square" alt="繁體中文"></a>
  <a href="./README.ja.md"><img src="https://img.shields.io/badge/lang-%E6%97%A5%E6%9C%AC%E8%AA%9E-334155?style=flat-square" alt="日本語"></a>
  <a href="./README.ko.md"><img src="https://img.shields.io/badge/lang-%ED%95%9C%EA%B5%AD%EC%96%B4-334155?style=flat-square" alt="한국어"></a>
</p>

<div dir="rtl">

# duckdb-mailwoman

امتداد مجتمعي لـ DuckDB لتحليل العناوين البريدية عصبياً دون اتصال بالإنترنت وتطبيع حالة الأحرف، مبني بلغة Rust الخالصة فوق [`mailwoman-parse`](https://github.com/sister-software/mailwoman/tree/main/packages/neural/crates/mailwoman-parse).

## دوال SQL

### `mw_parse_address`

تحلّل سلسلة نصية خام لعنوان بريدي باستخدام محوّل byte-stem المكمّم int8 بتنسيق `MWN1` من Mailwoman، وقنوات soft-feed، وفك تشفير CRF Viterbi.

الصيغ المتاحة:

- `mw_parse_address(raw VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR) -> STRUCT(...)`
- `mw_parse_address(raw VARCHAR, locale VARCHAR, model_dir VARCHAR) -> STRUCT(...)`

مخطط `STRUCT` المُرجَع (جميع الحقول من نوع `VARCHAR` وتقبل NULL باستثناء `normalized_text` الذي لا يكون NULL أبداً للمدخلات غير الفارغة):

| الحقل | الوصف |
| --- | --- |
| `house_number` | رقم المبنى أو المنزل |
| `street` | اسم الشارع أو الطريق الرئيسي |
| `unit` | الشقة أو الجناح أو الطابق أو الوحدة الثانوية |
| `locality` | المدينة أو البلدة أو القرية |
| `dependent_locality` | الحي أو المنطقة الفرعية أو الضاحية |
| `region` | الولاية أو المقاطعة أو المنطقة الإدارية |
| `postcode` | الرمز البريدي أو رمز ZIP |
| `country` | اسم الدولة أو رمزها |
| `venue` | نقطة الاهتمام أو المنشأة التجارية أو المعلم |
| `normalized_text` | النص المدخل بعد تطبيع حالة الأحرف لتمريره إلى المشفّر العصبي |
| `locale_country` | تنبؤ واثق برمز الدولة ISO 3166-1 alpha-2 من رأس الإعدادات المحلية (احتمال >= 0.8) |

تمرير قيمة `locale` فارغة أو مكوّنة من مسافات فقط (مثلاً `mw_parse_address(raw, COALESCE(country_col, ''))`) يحلّل العنوان دون تلميح محلي.

### `mw_normalize_address`

- `mw_normalize_address(raw VARCHAR) -> VARCHAR`

تطبّق تطبيع حالة الأحرف الحتمي في Mailwoman (`mailwoman_parse::normalize_input_case`) دون تحميل أوزان النموذج.

### `mw_set_model_dir`

- `mw_set_model_dir(path VARCHAR) -> VARCHAR`

تتحقق من دليل الأوزان (`model.mwn1` و`model-card.json`) وتحمّله فوراً، وتخزّن `Arc<Parser>` في الذاكرة المؤقتة العامة، وتعيّنه بوصفه دليل النموذج الافتراضي لعملية DuckDB الحالية. وتُرجع المسار القانوني للدليل.

## إعداد أوزان النموذج

لا تُضمَّن الأوزان (`model.mwn1` والمعاجم التشغيلية) أبداً داخل الملف التنفيذي للامتداد. عند تنفيذ `mw_parse_address`، يحدّد الامتداد دليل الأوزان وفق الترتيب التالي:

1. الوسيط الثالث الصريح: `mw_parse_address(raw, locale, '/path/to/weights')`
2. تجاوز العملية المضبوط عبر `SELECT mw_set_model_dir('/path/to/weights')`
3. متغير البيئة `MAILWOMAN_MODEL_DIR` (مسار مباشر يحتوي على `model.mwn1` و`model-card.json`)
4. متغير البيئة `MAILWOMAN_WEIGHTS_OVERLAY_ROOT` (`<overlay>` مباشرةً إذا كان `model.mwn1` موجوداً، وإلا `<overlay>/en-us`)
5. متغير البيئة `MAILWOMAN_DATA_ROOT` (`$MAILWOMAN_DATA_ROOT/weights/en-us` مع رجوع تلقائي لمعاجم `$MAILWOMAN_DATA_ROOT/gazetteer`)

تُخزَّن المحلّلات المحمّلة مؤقتاً على مستوى العملية في `RwLock<HashMap<PathBuf, Arc<Parser>>>`. وبما أن `mailwoman_parse::Parser` يحقق `Send + Sync` مع مساحات عمل مجمّعة لكل استدعاء، فإن الاستعلامات المتكررة ومسوحات DuckDB متعددة الخيوط تعيد استخدام تخصيص واحد غير قابل للتغيير للنموذج عبر ملايين الصفوف. وتُرجع أدلة الأوزان المفقودة أو غير الصالحة خطأ SQL قابلاً للتشخيص بدلاً من التوقف المفاجئ (panic).

## البناء والتحميل محلياً

المتطلبات المسبقة: سلسلة أدوات Rust (stable)، وPython 3، وواجهة سطر أوامر DuckDB (`v1.2+` / `v2.0+`).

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

استبدل `libmailwoman.so` و`linux_amd64` بـ `libmailwoman.dylib` + `osx_arm64` / `osx_amd64` على نظام macOS، أو `target/release/mailwoman.dll` + `windows_amd64` على نظام Windows.

> **ملاحظة حول Windows:** إلى حين نشر `mailwoman-parse` على crates.io، يفشل استنساخ Git عبر Cargo لمستودع `sister-software/mailwoman` على نظام ملفات NTFS لأن `packages/dictionaries/` يحتوي على ثلاثة أسماء ملفات من Who's On First تتضمن نقطتين رأسيتين (`name:eng_x_preferred.txt`). على نظام Windows، نفّذ sparse-checkout لحزم Rust (مع استبعاد `packages/dictionaries/`) وأضف ملف `.cargo/config.toml` محلياً يحتوي على `[patch."https://github.com/sister-software/mailwoman.git"]` لتوجيه `mailwoman-parse` و`neural-infer` إلى ذلك الاستنساخ الجزئي (راجع `.github/workflows/ci.yml`).

تحميل البناء المحلي غير الموقّع في DuckDB:

```sql
-- Start with: duckdb -unsigned
LOAD 'build/mailwoman.duckdb_extension';

SELECT mw_normalize_address('1600 PENNSYLVANIA AVE NW, WASHINGTON DC 20500');
SELECT mw_set_model_dir('/path/to/mailwoman/weights/en-us');
SELECT mw_parse_address('1600 Pennsylvania Ave NW, Washington, DC 20500', 'US');
```

## مثال GeoParquet + DuckDB Spatial

يحوّل [`examples/geoparquet-spatial.sql`](examples/geoparquet-spatial.sql) الملف [`examples/data/sample_addresses.csv`](examples/data/sample_addresses.csv) إلى ملف GeoParquet باستخدام `ST_Point(lon, lat)`، ثم يعيد قراءته عبر `read_parquet` ويجمع بين `mw_parse_address` ودوال DuckDB Spatial (`ST_X` و`ST_Y` و`ST_AsText`):

```bash
# Generate a tiny synthetic MWN1 model for smoke testing (or point MAILWOMAN_MODEL_DIR at real weights)
cargo run --example generate_synthetic_model -- target/synthetic-model
MAILWOMAN_MODEL_DIR=target/synthetic-model duckdb -unsigned \
  -cmd "LOAD 'build/mailwoman.duckdb_extension';" \
  -f examples/geoparquet-spatial.sql
```

## دعم المنصات

| المنصة | الحالة |
| --- | --- |
| `linux_amd64`, `linux_arm64` | مدعومة (واجهة ABI أصلية `C_STRUCT` `v1.2.0`) |
| `osx_amd64`, `osx_arm64` | مدعومة (واجهة ABI أصلية `C_STRUCT` `v1.2.0`) |
| `windows_amd64` | مدعومة (واجهة ABI أصلية `C_STRUCT` `v1.2.0`) |
| `wasm_eh`, `wasm_mvp`, `wasm_threads` | مؤجلة — بيئات المتصفح تفتقر إلى الوصول إلى نظام الملفات المحلي لتحميل أوزان `MWN1` التي تتجاوز 22 ميجابايت والمعاجم الثنائية |

## تقييم الاستخدام الداخلي على ملفات Parquet لمجموعات البيانات (`packages/corpus/`)

يشغّل المستودع الموحد لـ Mailwoman بالفعل DuckDB (`@duckdb/node-api` عبر `packages/corpus/lib/parquet/duckdb.ts`) للاستعلام عن لقطات Parquet الخاصة بـ Overture والمعاجم الجغرافية والسجلات وربطها ضمن حدود مضبوطة للمضيف (`DUCKDB_MEMORY_SHARE = 0.25` و`DUCKDB_THREAD_SHARE = 0.25` ودليل التفريغ `$MAILWOMAN_DATA_ROOT/tmp/duckdb`).

- **مناسب للاستخدام الداخلي:** تدقيق شرائح الأخطاء تفاعلياً عبر SQL، وفحوصات التطبيع، واستعلامات الانحدار للنماذج المرشحة مباشرة فوق ملفات Parquet المحتجزة للتقييم أو ملفات Overture (`read_parquet(...)`) باستخدام `mw_parse_address` و`mw_normalize_address` من سطر أوامر DuckDB أو ارتباطات Node دون كتابة نصوص برمجية مخصصة.
- **ليس بديلاً عن محاذاة مجموعة التدريب:** تستخلص أدوات بناء مجموعة التدريب في `packages/corpus/` وسوم BIO من السجلات المصدرية الموثوقة بدلاً من استدلال النموذج؛ وتشغيل التحليل العصبي داخل توليد بيانات التدريب سيُدخل تسميات دائرية وتسرّباً لبيانات الاختبار المحتجزة.
- **إرشادات الموارد للمسوحات على نطاق المجموعة:** أبقِ `SET threads` و`SET memory_limit` محدودين (بما يتوافق مع `packages/corpus/lib/parquet/duckdb.ts`) لأن كل خيط عمل متزامن في DuckDB يستعير مساحة عمل استدلال قابلة لإعادة الاستخدام من التجمع الداخلي لـ `Parser`.

## الترخيص

يخضع Mailwoman و`duckdb-mailwoman` لترخيص مزدوج:

- **مفتوح المصدر:** `AGPL-3.0-only` (راجع [`LICENSE`](LICENSE))
- **تجاري:** `LicenseRef-Commercial` (اتفاقية خطية منفصلة من Sister Software)

`SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial`

يُرجى الملاحظة أن `description.yml` يدرج `license: AGPL-3.0-only` للتوافق مع أدوات التحقق من معرّف SPDX الوحيد في DuckDB Community Extensions. يمكن لمشغّلي السحابة وSaaS وأنظمة ذكاء الأعمال الاحتكارية الذين لا يمكنهم الامتثال لشروط حقوق الملكية المتروكة الشبكية في AGPL-3.0-only التواصل عبر **hello@sister.software** للحصول على ترخيص تجاري.

</div>
