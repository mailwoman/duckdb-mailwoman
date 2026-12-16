-- GeoParquet + DuckDB Spatial + Mailwoman address parsing example.
--
-- Prerequisites:
--   1. Load the mailwoman extension (e.g. `LOAD 'build/mailwoman.duckdb_extension';`
--      when running `duckdb -unsigned`, or `INSTALL mailwoman FROM community; LOAD mailwoman;`).
--   2. Configure weights via `MAILWOMAN_MODEL_DIR`, `MAILWOMAN_DATA_ROOT`, or
--      `SELECT mw_set_model_dir('/path/to/weights');`.

INSTALL spatial;
LOAD spatial;

-- Step 1: Materialize a GeoParquet file with WGS84 point geometries from the sample CSV.
COPY (
    SELECT
        id,
        raw_address,
        country_hint,
        ST_Point(lon, lat) AS geom
    FROM read_csv('examples/data/sample_addresses.csv', header = true)
) TO 'sample_addresses.geoparquet' (FORMAT PARQUET);

-- Step 2: Query the GeoParquet file, parse addresses in-process with Mailwoman,
--         and combine parsed components with DuckDB Spatial predicates.
WITH parsed_points AS (
    SELECT
        id,
        raw_address,
        country_hint,
        mw_normalize_address(raw_address) AS normalized_address,
        mw_parse_address(raw_address, country_hint) AS parsed,
        geom
    FROM read_parquet('sample_addresses.geoparquet')
)
SELECT
    id,
    normalized_address,
    parsed.house_number,
    parsed.street,
    parsed.locality,
    parsed.region,
    parsed.postcode,
    parsed.locale_country,
    ROUND(ST_X(geom), 4) AS lon,
    ROUND(ST_Y(geom), 4) AS lat,
    ST_AsText(geom) AS wkt
FROM parsed_points
ORDER BY id;
