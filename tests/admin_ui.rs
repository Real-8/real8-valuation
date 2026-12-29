// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:Valuation
// SPDX-License-Identifier: Apache-2.0

//! SDUI contract tests for the Real8:Valuation operator surface.

/// Every page registered in `admin_ui` resolves to a definition.
#[test]
fn every_registered_page_resolves() {
    let pages = registration_pages();
    assert!(!pages.is_empty(), "the service registers at least one page");
    for route in &pages {
        let def = real8_valuation::admin_ui::page_definition(route);
        assert!(
            def.is_some(),
            "registered page '{route}' has no SDUI definition"
        );
    }
}

/// An unknown page route resolves to `None` (the handler returns 404).
#[test]
fn unknown_page_has_no_definition() {
    assert!(real8_valuation::admin_ui::page_definition("does-not-exist").is_none());
}

/// Every data endpoint a definition points at is served by the router.
#[tokio::test]
async fn every_page_data_endpoint_is_served() {
    let router: axum::Router<real8_valuation::handlers::AppState> =
        real8_valuation::server::routes(axum::Router::new());
    let served: Vec<String> = sentin8::shell::drift_guard::served_routes(&router)
        .into_iter()
        .map(|r| r.path)
        .collect();
    for route in registration_pages() {
        let def = real8_valuation::admin_ui::page_definition(&route).expect("page resolves");
        for widget in &def.widgets {
            let json = serde_json::to_value(widget).expect("widget serializes");
            let Some(endpoint) = json.get("data_endpoint").and_then(|v| v.as_str()) else {
                continue;
            };
            // A data endpoint is admin-relative (`/overview`); the route is
            // served at `/v1/admin{endpoint}`.
            let path = format!("/v1/admin{endpoint}");
            assert!(
                served.iter().any(|p| p == &path),
                "page '{route}' reads {path}, which the router does not serve"
            );
        }
    }
}

/// The registered page routes, read from the service registration itself.
fn registration_pages() -> Vec<String> {
    real8_valuation::registration::admin_ui_pages()
        .into_iter()
        .map(str::to_string)
        .collect()
}
