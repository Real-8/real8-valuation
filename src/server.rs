// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! Axum server setup for Real8:Valuation - state binding and routes (`DESIGN.md` §4).

use crate::handlers::{self, AppState};
use axum::routing::{get, post};

/// Build the valuation service state from the shell core.
pub async fn build_state(core: sentin8::shell::ServiceCore) -> anyhow::Result<AppState> {
    let config = crate::config::ValuationConfig::from_env();
    let workload_registry = match sentin8::auth::workload_registry::WorkloadMap::boot_load(
        "real8:valuation",
    )
    .await
    {
        Ok(map) => map,
        Err(error) => {
            tracing::warn!(%error, "valuation: workload registry map unavailable at boot - certificate fallback fails closed");
            sentin8::auth::workload_registry::WorkloadMap::boot_load_empty("real8:valuation")
        }
    };
    Ok(AppState {
        config: std::sync::Arc::new(config),
        pool: core.pool.clone(),
        policy: core.admin.policy.clone(),
        workload_registry,
    })
}

/// Add valuation routes onto the shell router.
pub fn routes(router: axum::Router<AppState>) -> axum::Router<AppState> {
    router
        .route("/v1/health", get(handlers::health))
        .route(
            "/v1/appraisals",
            get(handlers::list_appraisals).post(handlers::appraise),
        )
        .route(
            "/v1/regressions",
            get(handlers::list_regressions).post(handlers::upsert_regression),
        )
        .route(
            "/v1/finance-settings",
            get(handlers::get_finance_settings).post(handlers::save_finance_settings),
        )
        .route("/v1/internal/schedules/run", post(handlers::run_schedule))
        // Operator surface (SDUI, DESIGN.md §4)
        .route("/v1/admin/ui/{*page}", get(crate::admin_ui::get_admin_ui))
        .route("/v1/admin/overview", get(crate::admin_ui::admin_overview))
        .route(
            "/v1/admin/regressions",
            get(crate::admin_ui::admin_regressions).post(crate::admin_ui::admin_upsert_regression),
        )
        .route(
            "/v1/admin/regressions/seed",
            post(crate::admin_ui::admin_seed_regressions),
        )
        .route(
            "/v1/admin/appraisals",
            get(crate::admin_ui::admin_appraisals),
        )
        .route("/v1/admin/settings", get(crate::admin_ui::admin_settings))
}
