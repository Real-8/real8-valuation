// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! Identity verification for Real8:Valuation (`DESIGN.md` §5).

use crate::config::ValuationConfig;
use axum::http::{self, HeaderMap, StatusCode};
pub use sentin8::auth::client::AuthContext;

/// Verify a Bearer token (steps 1-4).
///
/// # Errors
/// Returns `401` for a missing or invalid token.
pub async fn verify_token(
    config: &ValuationConfig,
    headers: &HeaderMap,
) -> Result<AuthContext, (StatusCode, String)> {
    sentin8::auth::client::verify_bearer_token(&config.sentin8_auth_client, headers).await
}

/// Bearer-first, certificate-fallback identity resolution.
///
/// # Errors
/// Returns `401` or `403` from token or certificate verification.
pub async fn verify(
    registry: &sentin8::auth::workload_registry::WorkloadMap,
    config: &ValuationConfig,
    headers: &HeaderMap,
) -> Result<AuthContext, (StatusCode, String)> {
    let has_bearer =
        headers.contains_key(http::header::AUTHORIZATION) || headers.contains_key("authorization");
    if !has_bearer {
        if let Some(workload) =
            sentin8::auth::client::resolve_workload_identity(registry, headers).await?
        {
            let tls = sentin8::middleware::context::TLSContext::from_headers(headers);
            return Ok(AuthContext::from_workload(workload, tls.env_id));
        }
    }
    verify_token(config, headers).await
}
