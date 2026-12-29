// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! OpenAPI document for Real8:Valuation.

use crate::admin_ui;
use crate::handlers;
use utoipa::OpenApi;

/// The valuation service's HTTP contract.
#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::health,
        handlers::appraise,
        handlers::list_appraisals,
        handlers::list_regressions,
        handlers::upsert_regression,
        handlers::get_finance_settings,
        handlers::save_finance_settings,
        handlers::run_schedule,
        admin_ui::get_admin_ui,
        admin_ui::admin_overview,
        admin_ui::admin_appraisals,
        admin_ui::admin_regressions,
        admin_ui::admin_upsert_regression,
        admin_ui::admin_seed_regressions,
        admin_ui::admin_settings,
    ),
    components(schemas(
        handlers::HealthBuild,
        handlers::AppraisalView,
        handlers::AppraisalBody,
        handlers::RegressionBody,
        handlers::FinanceBody,
    )),
    tags(
        (name = "valuation", description = "Real8:Valuation - regression model and appraisals"),
        (name = "meta", description = "Liveness"),
        (name = "admin-ui", description = "SDUI admin UI"),
    )
)]
pub struct ValuationOpenApi;
