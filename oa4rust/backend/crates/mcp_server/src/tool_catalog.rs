// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! C2 — curated MCP tool catalog (面收敛).
//!
//! `mcp_server` historically exposed every one of the ~3.3k registered backend
//! routes as an MCP tool (`ROUTE_DEFS` + `GENERATED_ROUTE_DEFS`), most of which
//! are internal/admin endpoints never meant for an LLM.  This module holds the
//! reviewed, path-verified allow-list (65 tools) that is the *only* surface
//! `ToolBridge` exposes.  The full HTTP route set is untouched: curation shrinks
//! the MCP tool surface only, so no backend endpoint is removed ("未误伤端点").
//!
//! Each entry is `(tool_name, http_method, path, category)`.  The method/path
//! columns are duplicated from `tool_bridge.rs`/`generated_routes.rs` on purpose:
//! they feed the printable classification report and are cross-checked against
//! the authoritative defs by `catalog_metadata_matches_registered_defs` below.

/// Curated, path-verified MCP tools.  (name, method, path, category).
pub const CURATED_TOOLS: &[(&str, &str, &str, &str)] = &[
    // ── system / health (7) ────────────────────────────────────────────────
    ("base_health", "GET", "/health", "system"),
    ("base_echo", "GET", "/base/echo/get", "system"),
    ("base_cache_detail", "GET", "/base/cache/detail", "system"),
    ("base_openapi_info", "GET", "/base/openapi/info", "system"),
    ("legacy_base_core_project_echo", "GET", "/echo", "system"),
    // C7 之后 shared 拆成 shared_http / shared_testkit：工具名随 crate 改名。
    ("legacy_shared_http_ready", "GET", "/ready", "system"),
    ("legacy_control_unit_list", "GET", "/unit/list", "system"),
    // ── auth / session (25) ────────────────────────────────────────────────
    (
        "authentication_bind",
        "POST",
        "/authentication/bind",
        "auth",
    ),
    (
        "authentication_bind_meta",
        "GET",
        "/authentication/bind/meta/{meta}",
        "auth",
    ),
    (
        "authentication_captcha",
        "GET",
        "/authentication/captcha",
        "auth",
    ),
    (
        "authentication_captcha_dimensions",
        "GET",
        "/authentication/captcha/width/{width}/height/{height}",
        "auth",
    ),
    (
        "authentication_check_token",
        "POST",
        "/authentication/check/token",
        "auth",
    ),
    (
        "authentication_code",
        "POST",
        "/authentication/code",
        "auth",
    ),
    (
        "authentication_code_credential",
        "GET",
        "/authentication/code/credential/{credential}",
        "auth",
    ),
    (
        "authentication_login",
        "POST",
        "/authentication/login",
        "auth",
    ),
    (
        "authentication_logout",
        "POST",
        "/authentication/logout",
        "auth",
    ),
    (
        "authentication_oauth_bind_name",
        "GET",
        "/authentication/oauth/bind/name/{name}/code/{code}/redirecturi/{redirectUri}",
        "auth",
    ),
    (
        "authentication_oauth_dingding_config",
        "GET",
        "/authentication/oauth/dingding/config",
        "auth",
    ),
    (
        "authentication_oauth_list",
        "GET",
        "/authentication/oauth/list",
        "auth",
    ),
    (
        "authentication_oauth_login_dingding",
        "GET",
        "/authentication/oauth/login/dingding/code/{code}",
        "auth",
    ),
    (
        "authentication_oauth_login_name",
        "GET",
        "/authentication/oauth/login/name/{name}/code/{code}/redirecturi/{redirectUri}",
        "auth",
    ),
    (
        "authentication_oauth_login_qywx",
        "GET",
        "/authentication/oauth/login/qywx/code/{code}",
        "auth",
    ),
    (
        "authentication_oauth_name",
        "GET",
        "/authentication/oauth/name/{name}",
        "auth",
    ),
    (
        "authentication_oauth_qywx_config",
        "GET",
        "/authentication/oauth/qywx/config",
        "auth",
    ),
    (
        "authentication_refresh",
        "POST",
        "/authentication/refresh",
        "auth",
    ),
    (
        "authentication_safe_logout",
        "POST",
        "/authentication/safe/logout",
        "auth",
    ),
    ("authentication_sso", "POST", "/authentication/sso", "auth"),
    (
        "authentication_sso_encrypt",
        "POST",
        "/authentication/sso/encrypt",
        "auth",
    ),
    (
        "authentication_switchuser",
        "POST",
        "/authentication/switchuser",
        "auth",
    ),
    (
        "authentication_two_factor",
        "POST",
        "/authentication/two_factor",
        "auth",
    ),
    ("authentication_who", "GET", "/authentication/who", "auth"),
    (
        "legacy_auth_authentication",
        "POST",
        "/authentication",
        "auth",
    ),
    // ── identity / people (9) ──────────────────────────────────────────────
    ("person_create", "POST", "/person", "identity"),
    ("person_list", "GET", "/person", "identity"),
    (
        "reset_check_credential",
        "GET",
        "/reset/check/credential/{credential}",
        "identity",
    ),
    (
        "reset_code_credential",
        "POST",
        "/reset/code/credential/{credential}",
        "identity",
    ),
    (
        "reset_password_anonymous",
        "POST",
        "/reset/password/anonymous",
        "identity",
    ),
    (
        "secret_captcha_verify",
        "POST",
        "/secret/captcha/verify",
        "identity",
    ),
    (
        "legacy_empower_person_empower_id",
        "PUT",
        "/person/empower/{id}",
        "identity",
    ),
    ("legacy_personal_person", "PUT", "/person", "identity"),
    (
        "legacy_organization_assemble_control_users_list",
        "GET",
        "/users/list",
        "identity",
    ),
    // ── content / file / cms (9) ───────────────────────────────────────────
    ("cms_article_list", "GET", "/cms/article/list", "content"),
    ("cms_category_list", "GET", "/cms/category/list", "content"),
    ("file_upload", "POST", "/file/upload", "content"),
    ("file_get", "GET", "/file/{id}", "content"),
    ("file_delete", "DELETE", "/file/{id}", "content"),
    (
        "legacy_cms_assemble_control_log_id",
        "GET",
        "/log/{id}",
        "content",
    ),
    (
        "legacy_component_component_id",
        "GET",
        "/component/{id}",
        "content",
    ),
    (
        "legacy_file_assemble_control_share_id",
        "GET",
        "/share/{id}",
        "content",
    ),
    (
        "legacy_hotpic_assemble_control_hotpic_list_hotpics",
        "GET",
        "/hotpic/list/hotpics",
        "content",
    ),
    // ── business modules (15) ──────────────────────────────────────────────
    (
        "attendance_record_list",
        "GET",
        "/attendance/record/list",
        "business",
    ),
    (
        "legacy_attendance_attendance_rule_list",
        "GET",
        "/attendance/rule/list",
        "business",
    ),
    (
        "legacy_calendar_calendar_id",
        "GET",
        "/calendar/calendar/{id}",
        "business",
    ),
    (
        "legacy_correlation_correlation_type_cms_list",
        "GET",
        "/correlation/type/cms/list",
        "business",
    ),
    (
        "legacy_express_express_query",
        "GET",
        "/express/query",
        "business",
    ),
    (
        "legacy_general_general_area_list",
        "GET",
        "/general/area/list",
        "business",
    ),
    (
        "legacy_jpush_assemble_control_jpush_list",
        "GET",
        "/jpush/list",
        "business",
    ),
    (
        "legacy_message_core_entity_message_core_entity_list",
        "GET",
        "/message/core/entity/list",
        "business",
    ),
    (
        "legacy_portal_assemble_surface_portal_assemble_surface_page_v2_id",
        "GET",
        "/portal/assemble/surface/page/v2/{id}",
        "business",
    ),
    (
        "legacy_process_surface_process_flag",
        "GET",
        "/process/{flag}",
        "business",
    ),
    (
        "legacy_processplatform_core_entity_process_task_id",
        "GET",
        "/process/task/{id}",
        "business",
    ),
    (
        "legacy_program_center_core_entity_program_collect_list",
        "GET",
        "/program/collect/list",
        "business",
    ),
    (
        "legacy_query_express_query_list",
        "GET",
        "/query/list",
        "business",
    ),
    (
        "legacy_search_ftsearch_list",
        "GET",
        "/ftsearch/list",
        "business",
    ),
    (
        "legacy_signature_signature_pdf_sign",
        "POST",
        "/signature/pdf/sign",
        "business",
    ),
];

/// Curated tool names only, for the convergence filter in `tool_bridge`.
pub fn curated_names() -> impl Iterator<Item = &'static str> {
    CURATED_TOOLS.iter().map(|(name, _, _, _)| *name)
}

/// True when `name` is in the curated allow-list.
pub fn is_curated(name: &str) -> bool {
    CURATED_TOOLS.iter().any(|(n, _, _, _)| *n == name)
}

/// Print the classified catalog as a stable, greppable report line per category.
/// Used by `scripts/audit_mcp_catalog.py` and operators verifying the surface.
pub fn print_catalog_report() -> String {
    let mut out = String::new();
    let mut seen = std::collections::BTreeSet::new();
    for (_, _, _, category) in CURATED_TOOLS {
        seen.insert(*category);
    }
    out.push_str(&format!(
        "C2 curated MCP catalog: {} tools across {} categories\n",
        CURATED_TOOLS.len(),
        seen.len()
    ));
    for category in seen {
        let tools: Vec<&str> = CURATED_TOOLS
            .iter()
            .filter(|(_, _, _, c)| *c == category)
            .map(|(name, _, _, _)| *name)
            .collect();
        out.push_str(&format!(
            "  [{category}] {}: {}\n",
            tools.len(),
            tools.join(", ")
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curated_count_is_in_pilot_range() {
        // Mutation: adding the full ~3.3k legacy set back into the allow-list
        // must turn this red.  50..=100 is the roadmap's convergence target.
        assert!(
            (50..=100).contains(&CURATED_TOOLS.len()),
            "curated count {} out of 50..=100",
            CURATED_TOOLS.len()
        );
    }

    #[test]
    fn curated_names_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (name, _, _, _) in CURATED_TOOLS {
            assert!(seen.insert(*name), "duplicate curated name: {name}");
        }
    }

    #[test]
    fn catalog_metadata_matches_registered_defs() {
        // Mutation: editing a method/path/category in this catalog without
        // changing the authoritative def must be caught.
        let defs = crate::tool_bridge::all_route_defs_for_test();
        for (name, method, path, _) in CURATED_TOOLS {
            // 同一路径多个 method 时工具名会撞名，而 ToolBridge 的 route_map
            // 是「后写覆盖前写」：运行时真正可达的是最后一条，所以这里也必须
            // 以最后一条为准。撞名本身让一部分端点不可达，属既有债务，
            // 在 Timeline 里单独跟进，不在本测试里掩盖。
            let found = defs
                .iter()
                .rev()
                .find(|d| d.tool_name == *name)
                .unwrap_or_else(|| panic!("curated tool not registered: {name}"));
            assert_eq!(found.method_as_str(), *method, "method drift for {name}");
            assert_eq!(found.path, *path, "path drift for {name}");
        }
    }

    #[test]
    fn known_non_curated_tool_is_excluded() {
        // Mutation: if convergence filter is removed, this legacy tool reappears.
        assert!(!is_curated("legacy_cms_article_list_all"));
        assert!(!is_curated("ai_chat"));
    }
}
