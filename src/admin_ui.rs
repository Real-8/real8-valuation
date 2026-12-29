// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! Real8:Valuation operator surface - SDUI page and data definitions
//! (`DESIGN.md` §4).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use sentin8::sdui::page::{AdminPage, AdminUiPage};
use sentin8::sdui::response::AdminUiResponse;
use sentin8::sdui::widget::{
    FormFieldType, FormMethod, SduiWidget, TextAlign, WidgetCard, WidgetDataTable,
    WidgetDataTableColumn, WidgetForm, WidgetFormField, WidgetText, WidgetTextType,
};
use sqlx::Row;
use uuid::Uuid;

use crate::handlers::AppState;

/// Scopes that may open the valuation operator surface.
const READ_SCOPES: &[&str] = &[
    "real8:valuation:appraisals:read",
    "real8:valuation:models:read",
];

/// Authorize any one of the given Shield actions after identity verification.
async fn authorize_any(
    state: &AppState,
    headers: &HeaderMap,
    actions: &[&str],
) -> Result<crate::auth::AuthContext, (StatusCode, String)> {
    let a = crate::auth::verify(&state.workload_registry, &state.config, headers).await?;
    let mut last = None;
    for action in actions {
        match crate::policy::require(
            &state.policy,
            &a,
            headers,
            sentin8::shield::EvalTarget::new(*action),
        )
        .await
        {
            Ok(_) => return Ok(a),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or((
        StatusCode::FORBIDDEN,
        "missing a real8:valuation read scope".into(),
    )))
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

fn db_err() -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "database error".into())
}

fn float_value(value: &serde_json::Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

fn int_value(value: &serde_json::Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn text_value(value: &serde_json::Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn col(key: &str, label: &str, sortable: bool) -> WidgetDataTableColumn {
    WidgetDataTableColumn {
        key: key.into(),
        label: label.into(),
        sortable,
        width: None,
        format: None,
    }
}

fn table(columns: Vec<WidgetDataTableColumn>, endpoint: &str, empty: &str) -> SduiWidget {
    SduiWidget::DataTable(WidgetDataTable {
        columns,
        data_endpoint: endpoint.into(),
        sortable: true,
        filterable: true,
        page_size: 50,
        empty_message: Some(empty.into()),
        row_link: None,
        row_actions: vec![],
    })
}

fn card(title: &str, body: &str) -> SduiWidget {
    SduiWidget::Card(WidgetCard {
        title: Some(title.into()),
        subtitle: None,
        children: vec![SduiWidget::Text(WidgetText {
            text: body.into(),
            text_type: WidgetTextType::Body,
            align: TextAlign::Left,
            max_lines: None,
        })],
        actions: vec![],
    })
}

fn form_field(
    key: &str,
    label: &str,
    field_type: FormFieldType,
    required: bool,
    placeholder: Option<&str>,
    help_text: Option<&str>,
) -> WidgetFormField {
    WidgetFormField {
        key: key.into(),
        label: label.into(),
        field_type,
        required,
        placeholder: placeholder.map(Into::into),
        default_value: None,
        options: None,
        validation: None,
        width: None,
        help_text: help_text.map(Into::into),
        visible_if: None,
    }
}

/// Resolve one admin page definition, or `None` for an unknown route.
///
/// Pure: no state, no authentication. The handler authorizes and then calls
/// this; the contract test asserts every registered page resolves.
pub fn page_definition(page: &str) -> Option<AdminUiPage> {
    match page {
        "overview" => Some(
            AdminPage::new("Valuation Overview")
                .widget(card(
                    "Regression model",
                    "Real8:Valuation scores a property from regression rows loaded per \
                 postal prefix. A full six-character prefix scores at tier three, a \
                 five-character prefix at tier two, a four-character prefix at tier one. \
                 No matching prefix returns zero with tier zero, never a fabricated value.",
                ))
                .widget(table(
                    vec![col("metric", "Metric", true), col("value", "Value", true)],
                    "/overview",
                    "No valuation activity yet.",
                ))
                .build(),
        ),
        "appraisals" => Some(
            AdminPage::new("Appraisals")
                .widget(card(
                    "Recorded appraisals",
                    "Each appraisal records the postal code, the input values, the sale \
                 and lease estimates and the accuracy tier of the prefix that matched. \
                 A tier of zero means no regression row matched.",
                ))
                .widget(table(
                    vec![
                        col("id", "Appraisal", false),
                        col("postal_code", "Postal code", true),
                        col("matched_prefix", "Matched prefix", true),
                        col("sale", "Sale", true),
                        col("lease", "Lease", true),
                        col("sale_accuracy", "Sale tier", true),
                        col("model_version", "Model version", true),
                    ],
                    "/appraisals",
                    "No appraisals recorded yet.",
                ))
                .build(),
        ),
        "regressions" => Some(
            AdminPage::new("Regression Model")
                .widget(card(
                    "Coefficients per postal prefix",
                    "A regression row carries a sale and lease slope and intercept for one \
                 postal prefix and model version. The estimate is intercept + slope * value, \
                 where the value is the property tax for sale and the living area for lease.",
                ))
                .widget(table(
                    vec![
                        col("prefix", "Prefix", true),
                        col("model_version", "Model version", true),
                        col("sale_slope", "Sale slope", true),
                        col("sale_intercept", "Sale intercept", true),
                        col("lease_slope", "Lease slope", true),
                        col("lease_intercept", "Lease intercept", true),
                    ],
                    "/regressions",
                    "No regression rows loaded yet.",
                ))
                .build(),
        ),
        "regressions/new" => Some(
            AdminPage::new("Load Regression")
                .widget(card(
                    "Regression entry",
                    "Load one regression row. The prefix is normalized to uppercase \
                 alphanumeric characters and must be four, five or six characters. \
                 A row is keyed by prefix and model version; an existing row is replaced.",
                ))
                .widget(SduiWidget::Form(WidgetForm {
                    fields: vec![
                        form_field(
                            "prefix",
                            "Postal prefix",
                            FormFieldType::Text,
                            true,
                            Some("M5V2T"),
                            Some("four, five or six characters"),
                        ),
                        form_field(
                            "model_version",
                            "Model version",
                            FormFieldType::Number,
                            false,
                            Some("1"),
                            None,
                        ),
                        form_field(
                            "sale_slope",
                            "Sale slope",
                            FormFieldType::Decimal,
                            true,
                            Some("5.5"),
                            None,
                        ),
                        form_field(
                            "sale_intercept",
                            "Sale intercept",
                            FormFieldType::Decimal,
                            true,
                            Some("120000"),
                            None,
                        ),
                        form_field(
                            "lease_slope",
                            "Lease slope",
                            FormFieldType::Decimal,
                            true,
                            Some("1.2"),
                            None,
                        ),
                        form_field(
                            "lease_intercept",
                            "Lease intercept",
                            FormFieldType::Decimal,
                            true,
                            Some("900"),
                            None,
                        ),
                    ],
                    submit_endpoint: "/v1/admin/regressions".into(),
                    submit_label: "Store regression row".into(),
                    cancel_label: "Cancel".into(),
                    method: FormMethod::Post,
                }))
                .build(),
        ),
        "settings" => Some(
            AdminPage::new("Valuation Settings")
                .widget(card(
                    "Valuation posture",
                    "The accepted input bands keep a confident estimate from being computed \
                 over implausible input. An out-of-band appraisal is refused with the band.",
                ))
                .widget(table(
                    vec![col("key", "Setting", true), col("value", "Value", false)],
                    "/settings",
                    "No settings.",
                ))
                .build(),
        ),
        _ => None,
    }
}

/// `GET /v1/admin/ui/{page}` - SDUI page definitions for the valuation surface.
///
/// # Errors
/// Returns `403` when the caller holds no valuation read scope and `404` for
/// an unknown page route.
#[utoipa::path(
    get,
    path = "/v1/admin/ui/{page}",
    params(("page" = String, Path, description = "Admin UI page route")),
    responses(
        (status = 200, description = "SDUI page definition", body = sentin8::sdui::AdminUiResponse),
        (status = 403, description = "Caller lacks a real8:valuation read scope"),
        (status = 404, description = "Unknown page")
    ),
    security(("real8:valuation:appraisals:read" = [])),
    tag = "admin-ui"
)]
pub async fn get_admin_ui(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<String>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let _ = authorize_any(&state, &headers, READ_SCOPES).await?;
    let Some(def) = page_definition(&page) else {
        return Err((
            StatusCode::NOT_FOUND,
            format!("Unknown admin UI page: {page}"),
        ));
    };
    Ok(Json(AdminUiResponse::page(def)))
}

/// `GET /v1/admin/overview` - the valuation counters.
#[utoipa::path(
    get,
    path = "/v1/admin/overview",
    responses(
        (status = 200, description = "Overview metrics"),
        (status = 403, description = "Caller lacks a real8:valuation read scope")
    ),
    security(("real8:valuation:appraisals:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let metrics: Vec<(&str, &str)> = vec![
        (
            "Regression rows",
            "SELECT count(*)::BIGINT FROM valuation.regressions WHERE env_id = $1",
        ),
        (
            "Appraisals",
            "SELECT count(*)::BIGINT FROM valuation.appraisals WHERE env_id = $1",
        ),
        (
            "No-match appraisals",
            "SELECT count(*)::BIGINT FROM valuation.appraisals WHERE env_id = $1 AND sale_accuracy = 0",
        ),
        (
            "Finance settings",
            "SELECT count(*)::BIGINT FROM valuation.finance_settings WHERE env_id = $1",
        ),
    ];
    let mut rows = Vec::with_capacity(metrics.len());
    for (metric, sql) in metrics {
        let value: i64 = sqlx::query_scalar(sql)
            .bind(env_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| db_err())?;
        rows.push(serde_json::json!({ "id": metric, "metric": metric, "value": value }));
    }
    conn.commit().await.map_err(|_| db_err())?;
    Ok(Json(serde_json::Value::Array(rows)))
}

/// `GET /v1/admin/appraisals` - the appraisal rows.
#[utoipa::path(
    get,
    path = "/v1/admin/appraisals",
    responses(
        (status = 200, description = "Appraisals"),
        (status = 403, description = "Caller lacks a real8:valuation read scope")
    ),
    security(("real8:valuation:appraisals:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_appraisals(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let rows = sqlx::query(
        "SELECT id, postal_code, matched_prefix, sale, lease, sale_accuracy, lease_accuracy, \
         model_version FROM valuation.appraisals \
         WHERE env_id = $1 ORDER BY created_at DESC LIMIT 200",
    )
    .bind(env_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| db_err())?;
    conn.commit().await.map_err(|_| db_err())?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let id: Uuid = row.get("id");
            serde_json::json!({
                "id": id.to_string(),
                "postal_code": row.get::<String, _>("postal_code"),
                "matched_prefix": row.get::<Option<String>, _>("matched_prefix"),
                "sale": row.get::<f64, _>("sale"),
                "lease": row.get::<f64, _>("lease"),
                "sale_accuracy": row.get::<i32, _>("sale_accuracy"),
                "lease_accuracy": row.get::<i32, _>("lease_accuracy"),
                "model_version": row.get::<i32, _>("model_version"),
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(out)))
}

/// `GET /v1/admin/regressions` - the regression rows.
#[utoipa::path(
    get,
    path = "/v1/admin/regressions",
    responses(
        (status = 200, description = "Regression rows"),
        (status = 403, description = "Caller lacks a real8:valuation read scope")
    ),
    security(("real8:valuation:appraisals:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_regressions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let rows = sqlx::query(
        "SELECT prefix, model_version, sale_slope, sale_intercept, lease_slope, lease_intercept \
         FROM valuation.regressions WHERE env_id = $1 \
         ORDER BY prefix, model_version LIMIT 200",
    )
    .bind(env_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| db_err())?;
    conn.commit().await.map_err(|_| db_err())?;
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

/// `POST /v1/admin/regressions` - store one regression row from the SDUI form.
///
/// # Errors
/// Returns `400` for a missing or invalid form field.
#[utoipa::path(
    post,
    path = "/v1/admin/regressions",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Redirect to regressions"),
        (status = 400, description = "Invalid form input"),
        (status = 403, description = "Caller lacks real8:valuation:models:write")
    ),
    security(("real8:valuation:models:write" = [])),
    tag = "admin-ui"
)]
pub async fn admin_upsert_regression(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let _ = authorize_any(&state, &headers, &["real8:valuation:models:write"]).await?;
    let required_float = |key: &str| {
        float_value(&body[key])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, format!("{key} must be a number")))
    };
    let request = crate::handlers::RegressionBody {
        prefix: text_value(&body["prefix"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "prefix is required".to_string()))?,
        model_version: int_value(&body["model_version"]).map(|v| i32::try_from(v).unwrap_or(1)),
        sale_slope: required_float("sale_slope")?,
        sale_intercept: required_float("sale_intercept")?,
        lease_slope: required_float("lease_slope")?,
        lease_intercept: required_float("lease_intercept")?,
    };
    let _ = crate::handlers::upsert_regression(State(state), headers, Json(request)).await?;
    Ok(Json(AdminUiResponse::redirect("regressions")))
}

/// `POST /v1/admin/regressions/seed` - apply the embedded regression profile.
///
/// Idempotent: a row already present is left untouched, so an operator's
/// later edits survive a re-seed.
///
/// # Errors
/// Returns `400` when the embedded profile does not parse.
#[utoipa::path(
    post,
    path = "/v1/admin/regressions/seed",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Redirect to regressions"),
        (status = 400, description = "Invalid seed profile"),
        (status = 403, description = "Caller lacks real8:valuation:models:write")
    ),
    security(("real8:valuation:models:write" = [])),
    tag = "admin-ui"
)]
pub async fn admin_seed_regressions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(_body): Json<serde_json::Value>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, &["real8:valuation:models:write"]).await?;
    let profile = crate::seed::profile().map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(|_| db_err())?;
    for row in &profile.regressions {
        sqlx::query(
            "INSERT INTO valuation.regressions \
             (env_id, prefix, model_version, sale_slope, sale_intercept, lease_slope, lease_intercept) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (env_id, prefix, model_version) DO NOTHING",
        )
        .bind(a.env_id())
        .bind(&row.prefix)
        .bind(row.model_version)
        .bind(row.sale_slope)
        .bind(row.sale_intercept)
        .bind(row.lease_slope)
        .bind(row.lease_intercept)
        .execute(&mut *conn)
        .await
        .map_err(|_| db_err())?;
    }
    conn.commit().await.map_err(|_| db_err())?;
    Ok(Json(AdminUiResponse::redirect("regressions")))
}

/// `GET /v1/admin/settings` - the valuation posture rows.
#[utoipa::path(
    get,
    path = "/v1/admin/settings",
    responses(
        (status = 200, description = "Settings"),
        (status = 403, description = "Caller lacks a real8:valuation read scope")
    ),
    security(("real8:valuation:appraisals:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let bands = crate::handlers::Bands::default();
    let rows = vec![
        serde_json::json!({
            "id": "environment",
            "key": "Environment",
            "value": a.env_id().to_string(),
        }),
        serde_json::json!({
            "id": "tax",
            "key": "Accepted tax band",
            "value": format!("{} to {}", bands.tax_min, bands.tax_max),
        }),
        serde_json::json!({
            "id": "area",
            "key": "Accepted living area band",
            "value": format!("{} to {} square feet", bands.sqf_min, bands.sqf_max),
        }),
        serde_json::json!({
            "id": "ratio",
            "key": "Accepted tax per square foot band",
            "value": format!("{} to {}", bands.ratio_min, bands.ratio_max),
        }),
    ];
    Ok(Json(serde_json::Value::Array(rows)))
}
