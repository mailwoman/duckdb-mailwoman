# Extension configuration for DuckDB's build system.
# Required by extension-ci-tools for Rust C-API extensions.
duckdb_extension_load(mailwoman
	LOAD_TESTS
	GIT_URL https://github.com/mailwoman/duckdb-mailwoman
	GIT_TAG main
)
