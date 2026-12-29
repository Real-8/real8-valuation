// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! Service self-registration data for Real8:Valuation (`DESIGN.md` §8).

use sentin8::registration::{
    AdminScope, AdminUi, AdminUiPage, ErrorCode, M2mGrant, PgRole, PolicySetDecl, Registration,
    ScheduleDecl, SqlMigration,
};

const PG_ROLES: &[PgRole] = &[PgRole {
    scope: "real8:valuation:read,real8:valuation:write",
    role: "real8_valuation_service",
    bypass_rls: false,
    database: "real8",
    cross_schema_grants: &[],
}];

const M2M_GRANTS: &[M2mGrant] = &[
    M2mGrant {
        workload: "real8:valuation",
        scopes: &[
            "sentin8:bus:produce",
            "sentin8:bus:consume",
            "sentin8:stat:measure",
            "real8:valuation:admin",
        ],
    },
    M2mGrant {
        workload: "valuation",
        scopes: &[
            "sentin8:bus:produce",
            "sentin8:bus:consume",
            "sentin8:stat:measure",
            "real8:valuation:admin",
        ],
    },
    M2mGrant {
        workload: "valuation-audit",
        scopes: &["sentin8:sys:audit:write"],
    },
    M2mGrant {
        workload: "real8:valuation-policy",
        scopes: &["sentin8:bus:consume", "sentin8:stat:measure"],
    },
    M2mGrant {
        workload: "valuation-policy",
        scopes: &["sentin8:stat:measure"],
    },
    M2mGrant {
        workload: "real8-valuation-tls",
        scopes: &["sentin8:sys:instances:read"],
    },
];

const ADMIN_SCOPES: &[AdminScope] = &[
    AdminScope::Typed {
        role: "real8:valuation:admin",
        scope: "real8:valuation:appraisals:read",
    },
    AdminScope::Typed {
        role: "real8:valuation:admin",
        scope: "real8:valuation:appraisals:write",
    },
    AdminScope::Typed {
        role: "real8:valuation:admin",
        scope: "real8:valuation:models:read",
    },
    AdminScope::Typed {
        role: "real8:valuation:admin",
        scope: "real8:valuation:models:write",
    },
];

const SCOPE_MIRROR_POLICIES: &str = "permit(principal, action == Action::\"real8:valuation:appraisals:read\", resource) when { principal.scopes.contains(\"real8:valuation:appraisals:read\") };\n\
permit(principal, action == Action::\"real8:valuation:appraisals:read\", resource) when { principal.scopes.contains(\"sentin8:sys:admin\") };\n\
permit(principal, action == Action::\"real8:valuation:appraisals:write\", resource) when { principal.scopes.contains(\"real8:valuation:appraisals:write\") };\n\
permit(principal, action == Action::\"real8:valuation:appraisals:write\", resource) when { principal.scopes.contains(\"sentin8:sys:admin\") };\n\
permit(principal, action == Action::\"real8:valuation:models:read\", resource) when { principal.scopes.contains(\"real8:valuation:models:read\") };\n\
permit(principal, action == Action::\"real8:valuation:models:read\", resource) when { principal.scopes.contains(\"sentin8:sys:admin\") };\n\
permit(principal, action == Action::\"real8:valuation:models:write\", resource) when { principal.scopes.contains(\"real8:valuation:models:write\") };\n\
permit(principal, action == Action::\"real8:valuation:models:write\", resource) when { principal.scopes.contains(\"sentin8:sys:admin\") };\n";

const ADMIN_UI_PAGES: &[AdminUiPage] = &[
    AdminUiPage {
        route: "overview",
        label: "Overview",
        ui_endpoint: "/v1/admin/ui/overview",
        data_endpoint: "/v1/admin/overview",
        icon: "0xe1b1",
    },
    AdminUiPage {
        route: "appraisals",
        label: "Appraisals",
        ui_endpoint: "/v1/admin/ui/appraisals",
        data_endpoint: "/v1/admin/appraisals",
        icon: "0xe8c8",
    },
    AdminUiPage {
        route: "regressions",
        label: "Regression Model",
        ui_endpoint: "/v1/admin/ui/regressions",
        data_endpoint: "/v1/admin/regressions",
        icon: "0xe8e5",
    },
    AdminUiPage {
        route: "regressions/new",
        label: "Load Regression",
        ui_endpoint: "/v1/admin/ui/regressions/new",
        data_endpoint: "/v1/admin/regressions",
        icon: "0xe148",
    },
    AdminUiPage {
        route: "settings",
        label: "Settings",
        ui_endpoint: "/v1/admin/ui/settings",
        data_endpoint: "/v1/admin/settings",
        icon: "0xe8b8",
    },
];

/// The admin UI page routes this service publishes (contract-test input).
#[allow(dead_code)]
pub fn admin_ui_pages() -> Vec<&'static str> {
    ADMIN_UI_PAGES.iter().map(|page| page.route).collect()
}

const POLICIES: &[PolicySetDecl] = &[PolicySetDecl {
    policy_set_name: "scope-mirror",
    description:
        "Action-granular scope permits for real8:valuation over the live effective scope set.",
    policies: SCOPE_MIRROR_POLICIES,
    schema: None,
    mode: "enforced",
    default_enabled: true,
}];

const ERROR_CODES: &[ErrorCode] = &[
    ErrorCode {
        enum_name: "Invalid",
        error_code: "real8.valuation.invalid",
        status_code: 400,
    },
    ErrorCode {
        enum_name: "NotFound",
        error_code: "real8.valuation.not_found",
        status_code: 404,
    },
];

const SCHEDULES: &[ScheduleDecl] = &[ScheduleDecl {
    schedule_type: "real8-valuation-model-refresh",
    cron_expression: "0 3 * * *",
    timezone: "UTC",
    target_config: "{\"internalPath\": \"/v1/internal\"}",
    max_retries: 3,
}];

const SQL_1_INIT: &str = include_str!("../sql/init.sql");

/// Static service identity used by registration and drift tests.
#[allow(dead_code)]
pub fn service_info() -> (&'static str, &'static str, &'static str, &'static str) {
    (
        "real8:valuation",
        "real8-valuation",
        "/v1/health",
        "/openapi.json",
    )
}

/// Print the registration JSON for a requested section.
pub fn print(section: Option<String>) -> anyhow::Result<()> {
    #[cfg(not(test))]
    let dump: fn() -> serde_json::Value = crate::OPENAPI_DUMP;
    #[cfg(test)]
    let dump: fn() -> serde_json::Value = || serde_json::Value::Null;

    let reg = Registration {
        service_type: "real8:valuation",
        subdomain: "real8-valuation",
        exposure: "internal",
        health_path: "/v1/health",
        admin_scopes: ADMIN_SCOPES,
        error_codes: ERROR_CODES,
        consent_providers: &[],
        consent_flows: &[],
        admin_ui: Some(AdminUi {
            label: "Valuation",
            icon: "0xe1b1",
            service_flag: "real8:valuation",
            pages: ADMIN_UI_PAGES,
        }),
        sql_migrations: vec![SqlMigration {
            version: 1,
            name: "init",
            sql: SQL_1_INIT,
        }],
        pg_roles: PG_ROLES,
        policies: POLICIES,
        relations: &[],
        event_triggers: &[],
        schedules: SCHEDULES,
        audit_findings: None,
        service_actions: None,
        m2m_grants: Some(M2M_GRANTS),
        openapi_url: "/openapi.json",
        openapi: dump,
    };
    sentin8::registration::print_registration(section, &reg, dump)
}
