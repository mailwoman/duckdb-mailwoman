// SPDX-FileCopyrightText: Teffen Ellis and Mailwoman contributors
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

//! Address parsing projection and case normalization shared between SQL callbacks and unit tests.

use mailwoman_parse::{normalize_input_case, ParseOutput, Parser};

/// Ordered field names of the DuckDB `STRUCT` returned by `mw_parse_address`.
///
/// The index of each entry matches the child-vector index written in [`crate::extension`].
pub const PARSED_ADDRESS_FIELDS: [&str; 11] = [
    "house_number",
    "street",
    "unit",
    "locality",
    "dependent_locality",
    "region",
    "postcode",
    "country",
    "venue",
    "normalized_text",
    "locale_country",
];

/// Flat projection of [`ParseOutput`] matching [`PARSED_ADDRESS_FIELDS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAddressRow {
    pub house_number: Option<String>,
    pub street: Option<String>,
    pub unit: Option<String>,
    pub locality: Option<String>,
    pub dependent_locality: Option<String>,
    pub region: Option<String>,
    pub postcode: Option<String>,
    pub country: Option<String>,
    pub venue: Option<String>,
    pub normalized_text: String,
    pub locale_country: Option<String>,
}

impl From<ParseOutput> for ParsedAddressRow {
    fn from(out: ParseOutput) -> Self {
        Self {
            house_number: out.components.house_number,
            street: out.components.street,
            unit: out.components.unit,
            locality: out.components.locality,
            dependent_locality: out.components.dependent_locality,
            region: out.components.region,
            postcode: out.components.postcode,
            country: out.components.country,
            venue: out.components.venue,
            normalized_text: out.normalized_text,
            locale_country: out.locale_country.map(|lc| lc.country),
        }
    }
}

impl ParsedAddressRow {
    /// Returns the optional string value for each struct field in [`PARSED_ADDRESS_FIELDS`] order.
    pub fn field_values(&self) -> [Option<&str>; 11] {
        [
            self.house_number.as_deref(),
            self.street.as_deref(),
            self.unit.as_deref(),
            self.locality.as_deref(),
            self.dependent_locality.as_deref(),
            self.region.as_deref(),
            self.postcode.as_deref(),
            self.country.as_deref(),
            self.venue.as_deref(),
            Some(self.normalized_text.as_str()),
            self.locale_country.as_deref(),
        ]
    }
}

/// Parses one raw postal-address string using an already-loaded [`Parser`].
///
/// Empty or whitespace-only `locale` values are normalized to `None`.
pub fn parse_with_parser(
    parser: &Parser,
    raw: &str,
    locale: Option<&str>,
) -> Result<ParsedAddressRow, String> {
    let clean_locale = locale.map(str::trim).filter(|s| !s.is_empty());
    let output = parser
        .parse(raw, clean_locale)
        .map_err(|err| format!("mailwoman parse error: {err}"))?;
    Ok(ParsedAddressRow::from(output))
}

/// Applies Mailwoman's deterministic case normalization (`mailwoman_parse::normalize_input_case`).
pub fn normalize_address(raw: &str) -> String {
    normalize_input_case(raw)
}
