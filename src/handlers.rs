// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! Real8:Valuation HTTP handlers - appraisals, the regression registry and
//! the finance settings (`DESIGN.md` §4).

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::config::ValuationConfig;
use crate::policy::Engine;

/// Shared application state bound into the shell.
#[derive(Clone)]
pub struct AppState {
    /// Valuation configuration.
    pub config: Arc<ValuationConfig>,
    /// Capped PostgreSQL pool.
    pub pool: sqlx::PgPool,
    /// Shield policy engine - step 5 is the only gate.
    pub policy: Arc<Engine>,
    /// Certificate workload map for bearer-first fallback authentication.
    pub workload_registry: sentin8::auth::workload_registry::WorkloadMap,
}

/// Liveness payload returned by `GET /v1/health`.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HealthBuild {
    /// `ok` while the process is live.
    pub status: String,
    /// Service short name.
    pub service: String,
    /// Build identity.
    pub version: String,
    /// Build hash.
    pub build: String,
}

/// The accepted appraisal input bands.
///
/// These bounds keep a confident estimate from being computed over
/// implausible input. An out-of-band request is refused with the band, not
/// silently clamped.
#[derive(Debug, Clone, Copy)]
pub struct Bands {
    /// Minimum property tax.
    pub tax_min: f64,
    /// Maximum property tax.
    pub tax_max: f64,
    /// Minimum living area in square feet.
    pub sqf_min: f64,
    /// Maximum living area in square feet.
    pub sqf_max: f64,
    /// Minimum tax-to-area ratio.
    pub ratio_min: f64,
    /// Maximum tax-to-area ratio.
    pub ratio_max: f64,
}

impl Default for Bands {
    fn default() -> Self {
        Self {
            tax_min: 1000.0,
            tax_max: 10_000.0,
            sqf_min: 300.0,
            sqf_max: 5000.0,
            ratio_min: 1.0,
            ratio_max: 5.0,
        }
    }
}

/// An appraisal result view.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AppraisalView {
    /// Appraisal identifier.
    pub id: Uuid,
    /// Estimated sale value.
    pub sale: f64,
    /// Estimated lease value.
    pub lease: f64,
    /// Sale accuracy tier (3 exact, 2 five-character, 1 four-character, 0 none).
    pub sale_accuracy: i32,
    /// Lease accuracy tier.
    pub lease_accuracy: i32,
    /// Prefix that matched, when one did.
    pub matched_prefix: Option<String>,
    /// Model version the estimate used.
    pub model_version: i32,
}

/// An appraisal request body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AppraisalBody {
    /// Postal code the user supplied.
    pub postal_code: String,
    /// Property tax value.
    pub tax: f64,
    /// Interior living area in square feet.
    pub square_feet: f64,
}

/// A regression row write body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RegressionBody {
    /// Postal prefix (full, five-character or four-character).
    pub prefix: String,
    /// Model version.
    pub model_version: Option<i32>,
    /// Sale slope.
    pub sale_slope: f64,
    /// Sale intercept.
    pub sale_intercept: f64,
    /// Lease slope.
    pub lease_slope: f64,
    /// Lease intercept.
    pub lease_intercept: f64,
}

/// A finance settings body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FinanceBody {
    /// Person the settings belong to.
    pub person_id: Uuid,
    /// Upfront payment amount.
    pub upfront: f64,
    /// Monthly payment, when computed.
    pub monthly: Option<f64>,
    /// Annual interest rate as a fraction.
    pub rate: f64,
    /// Term in months.
    pub term: i32,
    /// Minimum down payment as a percentage.
    pub minimum: f64,
}

/// Appraisal list query.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct AppraisalQuery {
    /// Maximum rows returned (default 50).
    pub limit: Option<i64>,
}

/// Evaluate one linear estimate.
fn linear(intercept: f64, slope: f64, value: f64) -> f64 {
    intercept + slope * value
}

/// Compute an appraisal from the regression row that matched.
///
/// Returns `(sale, lease, sale_accuracy, lease_accuracy, matched_prefix,
/// model_version)`. A `None` row is the no-match case: zero estimates with
/// accuracy tier zero, never a fabricated value.
pub fn score(
    row: Option<&RegressionRow>,
    tax: f64,
    square_feet: f64,
) -> (f64, f64, i32, i32, Option<String>, i32) {
    match row {
        Some(r) => (
            linear(r.sale_intercept, r.sale_slope, tax),
            linear(r.lease_intercept, r.lease_slope, square_feet),
            r.accuracy,
            r.accuracy,
            Some(r.prefix.clone()),
            r.model_version,
        ),
        None => (0.0, 0.0, 0, 0, None, 0),
    }
}

/// One regression row resolved for a request.
#[derive(Debug, Clone)]
pub struct RegressionRow {
    /// Matched prefix.
    pub prefix: String,
    /// Model version the row belongs to.
    pub model_version: i32,
    /// Accuracy tier of the prefix length.
    pub accuracy: i32,
    /// Sale slope.
    pub sale_slope: f64,
    /// Sale intercept.
    pub sale_intercept: f64,
    /// Lease slope.
    pub lease_slope: f64,
    /// Lease intercept.
    pub lease_intercept: f64,
}

/// Validate the appraisal input against the bands.
///
/// Returns the band message on refusal so the caller sees the accepted range.
pub fn validate(bands: &Bands, tax: f64, square_feet: f64) -> Result<(), String> {
    if tax < bands.tax_min || tax > bands.tax_max {
        return Err(format!(
            "tax must be between {} and {}",
            bands.tax_min, bands.tax_max
        ));
    }
    if square_feet < bands.sqf_min || square_feet > bands.sqf_max {
        return Err(format!(
            "square_feet must be between {} and {}",
            bands.sqf_min, bands.sqf_max
        ));
    }
    let ratio = tax / square_feet;
    if ratio < bands.ratio_min || ratio > bands.ratio_max {
        return Err(format!(
            "tax per square foot must be between {} and {}",
            bands.ratio_min, bands.ratio_max
        ));
    }
    Ok(())
}

/// Reduce a postal code to its uppercase alphanumeric form.
pub fn normalize_postal_code(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Resolve the regression row for a postal code at the three tiers.
///
/// Returns the most specific row that exists: the full six-character prefix
/// first, then the five-character, then the four-character prefix. Each tier
/// carries its accuracy code (3, 2, 1). No row at any tier returns `None`.
pub async fn resolve_regression(
    conn: &mut sqlx::PgConnection,
    env_id: Uuid,
    postal_code: &str,
) -> Result<Option<RegressionRow>, sqlx::Error> {
    let normalized = normalize_postal_code(postal_code);
    if normalized.len() != 6 {
        return Ok(None);
    }
    let tiers = [
        (normalized.clone(), 3i32),
        (normalized[..5].to_string(), 2i32),
        (normalized[..4].to_string(), 1i32),
    ];
    for (prefix, accuracy) in tiers {
        let row = sqlx::query(
            "SELECT prefix, model_version, sale_slope, sale_intercept, lease_slope, lease_intercept \
             FROM valuation.regressions \
             WHERE env_id = $1 AND prefix = $2 \
             ORDER BY model_version DESC LIMIT 1",
        )
        .bind(env_id)
        .bind(&prefix)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(row) = row {
            return Ok(Some(RegressionRow {
                prefix: row.get("prefix"),
                model_version: row.get("model_version"),
                accuracy,
                sale_slope: row.get("sale_slope"),
                sale_intercept: row.get("sale_intercept"),
                lease_slope: row.get("lease_slope"),
                lease_intercept: row.get("lease_intercept"),
            }));
        }
    }
    Ok(None)
}

/// Appraise a property from a postal code, a tax value and a living area.
///
/// # Errors
/// Returns `400` for an out-of-band input or a postal code that is not six
/// characters after normalization, `403` when the caller lacks the write
/// scope.
#[utoipa::path(
    post,
    path = "/v1/appraisals",
    request_body = AppraisalBody,
    responses(
        (status = 200, description = "Recorded appraisal", body = AppraisalView),
        (status = 400, description = "Invalid appraisal input"),
        (status = 403, description = "Missing real8:valuation:appraisals:write")
    ),
    security(("real8:valuation:appraisals:write" = [])),
    tag = "valuation"
)]
pub async fn appraise(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AppraisalBody>,
) -> Result<Json<AppraisalView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:valuation:appraisals:write").await?;
    let normalized = normalize_postal_code(&body.postal_code);
    if normalized.len() != 6 {
        return Err((
            StatusCode::BAD_REQUEST,
            "postal_code must be six characters after normalization".into(),
        ));
    }
    validate(&Bands::default(), body.tax, body.square_feet)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;

    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;

    let row = resolve_regression(&mut conn, a.env_id(), &normalized)
        .await
        .map_err(err_db)?;
    let (sale, lease, sale_accuracy, lease_accuracy, matched_prefix, model_version) =
        score(row.as_ref(), body.tax, body.square_feet);

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO valuation.appraisals \
         (id, env_id, postal_code, tax, square_feet, sale, lease, sale_accuracy, lease_accuracy, \
          matched_prefix, model_version) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(id)
    .bind(a.env_id())
    .bind(&normalized)
    .bind(body.tax)
    .bind(body.square_feet)
    .bind(sale)
    .bind(lease)
    .bind(sale_accuracy)
    .bind(lease_accuracy)
    .bind(&matched_prefix)
    .bind(model_version)
    .execute(&mut *conn)
    .await
    .map_err(err_db)?;

    let payload = serde_json::json!({
        "appraisal_id": id,
        "postal_code": normalized,
        "matched_prefix": matched_prefix,
        "sale_accuracy": sale_accuracy,
    });
    sentin8::bus::outbox::insert_outbox_row(
        &mut *conn,
        a.env_id(),
        "valuation",
        "real8:valuation:appraisal:recorded",
        &payload,
    )
    .await
    .map_err(|_| err_db(()))?;

    let audit = sentin8::audit::AuditEvent::builder()
        .service("real8:valuation")
        .action(sentin8::audit::AuditAction::Create)
        .resource("appraisal", id.to_string())
        .actor(a.subject(), "user")
        .tenant(sentin8::config::SYSTEM_ORG_ID, a.env_id())
        .correlation_id(String::new())
        .message("appraisal recorded")
        .details(payload)
        .build();
    sentin8::audit::journal_insert(&mut *conn, &audit)
        .await
        .map_err(err_db)?;

    conn.commit().await.map_err(err_db)?;

    Ok(Json(AppraisalView {
        id,
        sale,
        lease,
        sale_accuracy,
        lease_accuracy,
        matched_prefix,
        model_version,
    }))
}

/// List recorded appraisals, newest first.
///
/// # Errors
/// Returns `403` when the caller lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/appraisals",
    params(AppraisalQuery),
    responses(
        (status = 200, description = "Appraisals", body = Vec<AppraisalView>),
        (status = 403, description = "Missing real8:valuation:appraisals:read")
    ),
    security(("real8:valuation:appraisals:read" = [])),
    tag = "valuation"
)]
pub async fn list_appraisals(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AppraisalQuery>,
) -> Result<Json<Vec<AppraisalView>>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:valuation:appraisals:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let rows = sqlx::query(
        "SELECT id, sale, lease, sale_accuracy, lease_accuracy, matched_prefix, model_version \
         FROM valuation.appraisals WHERE env_id = $1 ORDER BY created_at DESC LIMIT $2",
    )
    .bind(a.env_id())
    .bind(limit)
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let out = rows
        .into_iter()
        .map(|row| AppraisalView {
            id: row.get("id"),
            sale: row.get("sale"),
            lease: row.get("lease"),
            sale_accuracy: row.get("sale_accuracy"),
            lease_accuracy: row.get("lease_accuracy"),
            matched_prefix: row.get("matched_prefix"),
            model_version: row.get("model_version"),
        })
        .collect();
    Ok(Json(out))
}

/// List the regression rows for the environment.
///
/// # Errors
/// Returns `403` when the caller lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/regressions",
    responses(
        (status = 200, description = "Regression rows"),
        (status = 403, description = "Missing real8:valuation:models:read")
    ),
    security(("real8:valuation:models:read" = [])),
    tag = "valuation"
)]
pub async fn list_regressions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:valuation:models:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let rows = sqlx::query(
        "SELECT prefix, model_version, sale_slope, sale_intercept, lease_slope, lease_intercept \
         FROM valuation.regressions WHERE env_id = $1 ORDER BY prefix, model_version",
    )
    .bind(a.env_id())
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let prefix: String = row.get("prefix");
            let version: i32 = row.get("model_version");
            serde_json::json!({
                "id": format!("{prefix}:{version}"),
                "prefix": prefix,
                "model_version": version,
                "sale_slope": row.get::<f64, _>("sale_slope"),
                "sale_intercept": row.get::<f64, _>("sale_intercept"),
                "lease_slope": row.get::<f64, _>("lease_slope"),
                "lease_intercept": row.get::<f64, _>("lease_intercept"),
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(out)))
}

/// Upsert one regression row.
///
/// The prefix is normalized to uppercase alphanumeric characters. A row is
/// keyed by `(env_id, prefix, model_version)`.
///
/// # Errors
/// Returns `400` for a prefix that is not four, five or six characters, `403`
/// when the caller lacks the write scope.
#[utoipa::path(
    post,
    path = "/v1/regressions",
    request_body = RegressionBody,
    responses(
        (status = 200, description = "Regression row stored"),
        (status = 400, description = "Invalid prefix"),
        (status = 403, description = "Missing real8:valuation:models:write")
    ),
    security(("real8:valuation:models:write" = [])),
    tag = "valuation"
)]
pub async fn upsert_regression(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RegressionBody>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:valuation:models:write").await?;
    let prefix = normalize_postal_code(&body.prefix);
    if !(4..=6).contains(&prefix.len()) {
        return Err((
            StatusCode::BAD_REQUEST,
            "prefix must be four, five or six characters".into(),
        ));
    }
    let version = body.model_version.unwrap_or(1);
    if version <= 0 {
        return Err((
            StatusCode::BAD_REQUEST,
            "model_version must be positive".into(),
        ));
    }
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    sqlx::query(
        "INSERT INTO valuation.regressions \
         (env_id, prefix, model_version, sale_slope, sale_intercept, lease_slope, lease_intercept) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (env_id, prefix, model_version) DO UPDATE SET \
           sale_slope = EXCLUDED.sale_slope, \
           sale_intercept = EXCLUDED.sale_intercept, \
           lease_slope = EXCLUDED.lease_slope, \
           lease_intercept = EXCLUDED.lease_intercept, \
           updated_at = now()",
    )
    .bind(a.env_id())
    .bind(&prefix)
    .bind(version)
    .bind(body.sale_slope)
    .bind(body.sale_intercept)
    .bind(body.lease_slope)
    .bind(body.lease_intercept)
    .execute(&mut *conn)
    .await
    .map_err(err_db)?;

    let payload = serde_json::json!({ "prefix": prefix, "model_version": version });
    sentin8::bus::outbox::insert_outbox_row(
        &mut *conn,
        a.env_id(),
        "valuation",
        "real8:valuation:model:updated",
        &payload,
    )
    .await
    .map_err(|_| err_db(()))?;

    conn.commit().await.map_err(err_db)?;
    Ok(Json(serde_json::json!({
        "prefix": prefix,
        "model_version": version,
        "stored": true,
    })))
}

/// Read the finance settings for a person.
///
/// # Errors
/// Returns `404` when the person has no settings row, `403` when the caller
/// lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/finance-settings",
    responses(
        (status = 200, description = "Finance settings"),
        (status = 404, description = "No settings for this person"),
        (status = 403, description = "Missing real8:valuation:appraisals:read")
    ),
    security(("real8:valuation:appraisals:read" = [])),
    tag = "valuation"
)]
pub async fn get_finance_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<FinanceQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:valuation:appraisals:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "SELECT person_id, upfront, monthly, rate, term, minimum FROM valuation.finance_settings \
         WHERE env_id = $1 AND person_id = $2",
    )
    .bind(a.env_id())
    .bind(query.person_id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let Some(row) = row else {
        return Err((StatusCode::NOT_FOUND, "no finance settings".into()));
    };
    Ok(Json(serde_json::json!({
        "person_id": row.get::<Uuid, _>("person_id"),
        "upfront": row.get::<f64, _>("upfront"),
        "monthly": row.get::<Option<f64>, _>("monthly"),
        "rate": row.get::<f64, _>("rate"),
        "term": row.get::<i32, _>("term"),
        "minimum": row.get::<f64, _>("minimum"),
    })))
}

/// Finance settings query.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct FinanceQuery {
    /// Person the settings belong to.
    pub person_id: Uuid,
}

/// Save the finance settings for a person.
///
/// # Errors
/// Returns `400` for a non-positive term or a rate outside `0..=1`, `403` when
/// the caller lacks the write scope.
#[utoipa::path(
    post,
    path = "/v1/finance-settings",
    request_body = FinanceBody,
    responses(
        (status = 200, description = "Settings stored"),
        (status = 400, description = "Invalid settings"),
        (status = 403, description = "Missing real8:valuation:appraisals:write")
    ),
    security(("real8:valuation:appraisals:write" = [])),
    tag = "valuation"
)]
pub async fn save_finance_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<FinanceBody>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:valuation:appraisals:write").await?;
    if body.term <= 0 {
        return Err((StatusCode::BAD_REQUEST, "term must be positive".into()));
    }
    if !(0.0..=1.0).contains(&body.rate) {
        return Err((
            StatusCode::BAD_REQUEST,
            "rate must be a fraction between 0 and 1".into(),
        ));
    }
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    sqlx::query(
        "INSERT INTO valuation.finance_settings \
         (env_id, person_id, upfront, monthly, rate, term, minimum) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (env_id, person_id) DO UPDATE SET \
           upfront = EXCLUDED.upfront, monthly = EXCLUDED.monthly, \
           rate = EXCLUDED.rate, term = EXCLUDED.term, \
           minimum = EXCLUDED.minimum, updated_at = now()",
    )
    .bind(a.env_id())
    .bind(body.person_id)
    .bind(body.upfront)
    .bind(body.monthly)
    .bind(body.rate)
    .bind(body.term)
    .bind(body.minimum)
    .execute(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    Ok(Json(
        serde_json::json!({ "person_id": body.person_id, "stored": true }),
    ))
}

/// Internal schedule entry point (`DESIGN.md` §4). Reports how many
/// appraisals were recorded since the last scheduled sweep.
///
/// # Errors
/// Returns `403` when the caller lacks the schedule scope.
#[utoipa::path(
    post,
    path = "/v1/internal/schedules/run",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Schedule acknowledged"),
        (status = 403, description = "Missing real8:valuation:models:write")
    ),
    security(("real8:valuation:models:write" = [])),
    tag = "valuation"
)]
pub async fn run_schedule(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:valuation:models:write").await?;
    let schedule_type = body["schedule_type"]
        .as_str()
        .unwrap_or("valuation-refresh")
        .to_string();
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let appraisals: i64 =
        sqlx::query_scalar("SELECT count(*)::BIGINT FROM valuation.appraisals WHERE env_id = $1")
            .bind(a.env_id())
            .fetch_one(&mut *conn)
            .await
            .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    Ok(Json(serde_json::json!({
        "schedule_type": schedule_type,
        "appraisals": appraisals,
    })))
}

/// Set the transaction-local tenant context on a connection.
async fn set_tenant_context(
    conn: &mut sqlx::PgConnection,
    env_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT sentin8_set_tenant_context($1)")
        .bind(env_id)
        .execute(conn)
        .await
        .map(|_| ())
}

/// Map a database failure to a sanitized HTTP 500.
fn err_db<E>(_: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "database error".into())
}

/// Authorize one valuation action after identity verification.
async fn authorize(
    state: &AppState,
    headers: &HeaderMap,
    action: &str,
) -> Result<crate::auth::AuthContext, (StatusCode, String)> {
    let a = crate::auth::verify(&state.workload_registry, &state.config, headers).await?;
    crate::policy::require(
        &state.policy,
        &a,
        headers,
        sentin8::shield::EvalTarget::new(action),
    )
    .await?;
    Ok(a)
}

/// Liveness probe for Captain.
#[utoipa::path(
    get,
    path = "/v1/health",
    responses((status = 200, description = "Liveness", body = HealthBuild)),
    tag = "meta"
)]
pub async fn health() -> Json<HealthBuild> {
    Json(HealthBuild {
        status: "ok".into(),
        service: "valuation".into(),
        version: sentin8::build_info::id(),
        build: sentin8::build_info::build_hash().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(accuracy: i32) -> RegressionRow {
        RegressionRow {
            prefix: "M5V2T".into(),
            model_version: 1,
            accuracy,
            sale_slope: 5.5,
            sale_intercept: 120_000.0,
            lease_slope: 1.2,
            lease_intercept: 900.0,
        }
    }

    #[test]
    fn appraisal_uses_the_matched_row() {
        let (sale, lease, sale_acc, lease_acc, prefix, version) =
            score(Some(&row(2)), 4000.0, 1800.0);
        assert!((sale - (120_000.0 + 5.5 * 4000.0)).abs() < 1e-6);
        assert!((lease - (900.0 + 1.2 * 1800.0)).abs() < 1e-6);
        assert_eq!(sale_acc, 2);
        assert_eq!(lease_acc, 2);
        assert_eq!(prefix.as_deref(), Some("M5V2T"));
        assert_eq!(version, 1);
    }

    #[test]
    fn no_matching_row_returns_zero_with_tier_zero() {
        let (sale, lease, sale_acc, lease_acc, prefix, version) = score(None, 4000.0, 1800.0);
        assert_eq!(sale, 0.0);
        assert_eq!(lease, 0.0);
        assert_eq!(sale_acc, 0);
        assert_eq!(lease_acc, 0);
        assert!(prefix.is_none());
        assert_eq!(version, 0);
    }

    #[test]
    fn input_outside_the_band_is_refused() {
        let bands = Bands::default();
        assert!(validate(&bands, 500.0, 1800.0).is_err());
        assert!(validate(&bands, 4000.0, 50.0).is_err());
        assert!(validate(&bands, 4000.0, 1800.0).is_ok());
    }

    #[test]
    fn a_tax_ratio_outside_the_band_is_refused() {
        let bands = Bands::default();
        // tax 10000 / 300 sqf = 33.3 per square foot, above the band
        assert!(validate(&bands, 10_000.0, 300.0).is_err());
    }

    #[test]
    fn postal_codes_normalize_and_are_six_characters() {
        assert_eq!(normalize_postal_code("m5v 2t6"), "M5V2T6");
        assert_eq!(normalize_postal_code("m5v 2t6").len(), 6);
        assert_ne!(normalize_postal_code("m5v"), "M5V2T6");
    }
}
