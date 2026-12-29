// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! Deployment regression profile (`DESIGN.md` §3 - configuration).
//!
//! Regression coefficients are provisioned rows, not code constants. A
//! deployment loads its profile through the operator surface; a re-trained
//! model is another profile row, never a release. The seed file is data:
//! [`SEED_PROFILE`] is compiled in so an operator can apply it from a fresh
//! environment, and the apply is idempotent so later operator edits survive a
//! re-seed.

use serde::{Deserialize, Serialize};

/// The embedded deployment profile (postal prefixes and their coefficients).
pub const SEED_PROFILE: &str = include_str!("../seed/profile.json");

/// One regression row in the deployment profile.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SeedRegression {
    /// Postal prefix the row matches.
    pub prefix: String,
    /// Model version the row belongs to.
    #[serde(default = "default_version")]
    pub model_version: i32,
    /// Sale slope.
    pub sale_slope: f64,
    /// Sale intercept.
    pub sale_intercept: f64,
    /// Lease slope.
    pub lease_slope: f64,
    /// Lease intercept.
    pub lease_intercept: f64,
}

fn default_version() -> i32 {
    1
}

/// The deployment regression profile.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SeedProfile {
    /// Regression rows.
    pub regressions: Vec<SeedRegression>,
}

/// Parse one profile document.
///
/// # Errors
/// Returns a message when the document does not decode, a prefix is not four
/// to six uppercase characters, or a prefix repeats at one model version.
pub fn parse(json: &str) -> Result<SeedProfile, String> {
    let profile: SeedProfile = serde_json::from_str(json)
        .map_err(|error| format!("invalid regression profile: {error}"))?;
    if profile.regressions.is_empty() {
        return Err("regression profile: no rows".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for row in &profile.regressions {
        let prefix: String = row
            .prefix
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if !(4..=6).contains(&prefix.len()) {
            return Err(format!(
                "regression profile: prefix '{}' must be four to six characters",
                row.prefix
            ));
        }
        if row.model_version <= 0 {
            return Err(format!(
                "regression profile: prefix '{}' needs a positive model version",
                row.prefix
            ));
        }
        if !seen.insert((prefix, row.model_version)) {
            return Err(format!(
                "regression profile: prefix '{}' repeats at model version {}",
                row.prefix, row.model_version
            ));
        }
    }
    Ok(profile)
}

/// Parse the embedded deployment profile.
///
/// # Errors
/// Returns a message when the embedded profile is not valid.
pub fn profile() -> Result<SeedProfile, String> {
    parse(SEED_PROFILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_profile_parses() {
        let profile = profile().expect("embedded profile is valid");
        assert!(!profile.regressions.is_empty());
    }

    #[test]
    fn a_short_prefix_is_refused() {
        let json = r#"{"regressions":[{"prefix":"M5","sale_slope":1.0,"sale_intercept":0.0,"lease_slope":1.0,"lease_intercept":0.0}]}"#;
        assert!(parse(json).is_err());
    }

    #[test]
    fn a_repeated_prefix_at_one_version_is_refused() {
        let json = r#"{"regressions":[
            {"prefix":"M5V2T","model_version":1,"sale_slope":1.0,"sale_intercept":0.0,"lease_slope":1.0,"lease_intercept":0.0},
            {"prefix":"M5V2T","model_version":1,"sale_slope":2.0,"sale_intercept":0.0,"lease_slope":1.0,"lease_intercept":0.0}
        ]}"#;
        assert!(parse(json).is_err());
    }

    #[test]
    fn the_same_prefix_at_a_new_version_is_accepted() {
        let json = r#"{"regressions":[
            {"prefix":"M5V2T","model_version":1,"sale_slope":1.0,"sale_intercept":0.0,"lease_slope":1.0,"lease_intercept":0.0},
            {"prefix":"M5V2T","model_version":2,"sale_slope":2.0,"sale_intercept":0.0,"lease_slope":1.0,"lease_intercept":0.0}
        ]}"#;
        assert!(parse(json).is_ok());
    }
}
