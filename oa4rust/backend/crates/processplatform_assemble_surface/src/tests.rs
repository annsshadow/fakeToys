// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use deadpool_postgres::tokio_postgres::{Config, NoTls};
use deadpool_postgres::{Manager, Pool};
use serde_json::json;
use tower::util::ServiceExt;

fn build_test_pool() -> Pool {
    let mgr = Manager::new(Config::new(), NoTls);
    Pool::builder(mgr).max_size(1).build().unwrap()
}

#[test]
fn test_create_surface_action_result_format() {
    let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
        "created": true,
        "id": "surface-1",
        "name": "My Surface",
        "description": "A process surface"
    }));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["created"], true);
}

#[test]
fn test_get_surface_action_result_format() {
    let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
        "id": "surface-1",
        "name": "Process Surface",
        "category": "default"
    }));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["id"], "surface-1");
}

#[test]
fn test_list_surfaces_action_result_format() {
    let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
        "count": 1,
        "data": [{"id": "surface-1", "category": "processplatform"}]
    }));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["count"], 1);
}

#[test]
fn test_save_surface_action_result_format() {
    let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
        "id": "surface-1",
        "saved": true,
        "updated_at": "2024-01-01T00:00:00Z"
    }));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["saved"], true);
}

#[test]
fn test_delete_surface_action_result_format() {
    let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
        "id": "surface-1",
        "deleted": true
    }));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["deleted"], true);
}

#[test]
fn test_preview_surface_action_result_format() {
    let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
        "id": "surface-1",
        "preview_url": "/preview/surface/surface-1",
        "category": "default"
    }));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["type"], "success");
    assert_eq!(json["data"]["preview_url"], "/preview/surface/surface-1");
}

#[tokio::test]
async fn test_create_surface_route_exists() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let req = serde_json::to_string(&json!({
        "name": "My Surface",
        "description": "A process surface"
    }))
    .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/processplatform/assemble/surface/create")
                .method(Method::POST)
                .header("content-type", "application/json")
                .body(Body::from(req))
                .unwrap(),
        )
        .await
        .unwrap();

    // 本批给表面写收 admin 门：无会话先于读库回 401（而非原先无门的 500）。
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_get_surface_route_exists() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/processplatform/assemble/surface/get/surface-1")
                .method(Method::GET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // B-b6：get_surface 先收会话门，无会话 401，早于取库失败。
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_list_surfaces_route_exists() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/processplatform/assemble/surface/list/processplatform")
                .method(Method::GET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn test_save_surface_route_exists() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let req = serde_json::to_string(&json!({
        "category": "default"
    }))
    .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/processplatform/assemble/surface/save/surface-1")
                .method(Method::POST)
                .header("content-type", "application/json")
                .body(Body::from(req))
                .unwrap(),
        )
        .await
        .unwrap();

    // 表面写收 admin 门：无会话先于读库回 401。
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_delete_surface_route_exists() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/processplatform/assemble/surface/delete/surface-1")
                .method(Method::POST)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // 表面写收 admin 门：无会话先于读库回 401。
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_preview_surface_route_exists() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/processplatform/assemble/surface/preview/surface-1")
                .method(Method::GET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // B-b6：preview_surface 先收会话门，无会话 401，早于取库失败。
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_publish_surface_route_exists() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/processplatform/assemble/surface/publish/surface-1")
                .method(Method::POST)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // 表面写收 admin 门：无会话先于读库回 401。
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use tower::util::ServiceExt;

    #[tokio::test]
    async fn test_get_processplatform_assemble_surface_g() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/get/test-id")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_get_processplatform_assemble_surface_l() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/list/test-id")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_get_processplatform_assemble_surface_p() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/preview/test-id")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_post_processplatform_assemble_surface_c() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/create")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_post_processplatform_assemble_surface_d() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/delete/test-id")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_post_processplatform_assemble_surface_p() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/publish/test-id")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_post_processplatform_assemble_surface_s() {
        let pool = build_test_pool();
        let app = crate::router(pool);
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/save/test-id")
                    .method(Method::POST)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn u2_test_get_task_list_date_manage_route() {
        let app = crate::router(build_test_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/task/list/date/2024-01-01/hour/09/exclude/draft/true/manage")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn u2_test_get_task_list_person_manage_route() {
        let app = crate::router(build_test_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/task/list/person/p1/exclude/draft/true/manage")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn u2_test_get_attachment_ext_unsupported_route() {
        let app = crate::router(build_test_pool());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/processplatform/assemble/surface/attachment/download/x/work/w/abc.txt.def")
                    .method(Method::GET)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NOT_FOUND);
    }
}

// ── R46 T-01：taskcompleted 已办列表字段吞噬回归守卫 ─────────────────────────
// B-1/B-2 SELECT 18 列却只序列化 id/createTime/updateTime，前端已办页标题/时间
// 恒空。契约断言：共享映射函数逐字段按名安全取值，且两个 core handler 都消费该
// 映射（禁止绕过映射回到三字段吞噬）；taskStatus 无真实列，禁止伪造。
#[cfg(test)]
mod r46_taskcompleted_serialization_tests {
    // R46-GREEN-VERIFY: shared mapping contract
    use std::fs;

    fn lib_src() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        fs::read_to_string(path).expect("read processplatform_assemble_surface lib.rs")
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest.find(end).unwrap_or_else(|| panic!("missing {end} after {start}"));
        &rest[..e]
    }

    fn helper_block(src: &str) -> String {
        between(src, "fn u2_taskcompleted_list_row(", "\n#[allow(non_snake_case)]\nasync fn taskcompleted_list_my_filter_page_size_size_core(").to_string()
    }

    fn core_block(src: &str, fn_name: &str) -> String {
        let s = src.find(&format!("async fn {fn_name}(")).unwrap_or_else(|| panic!("missing {fn_name}"));
        let rest = &src[s..];
        let e = rest.find("#[allow(non_snake_case)]\npub async fn").unwrap_or_else(|| panic!("missing wrapper after {fn_name}"));
        rest[..e].to_string()
    }

    const EXPECTED_FIELDS: &[(&str, &str)] = &[
        ("id", "xid"),
        ("job", "xjob"),
        ("title", "xtitle"),
        ("startTime", "xstartTime"),
        ("completedTime", "xcompletedTime"),
        ("creatorPerson", "xcreatorPerson"),
        ("creatorIdentity", "xcreatorIdentity"),
        ("creatorUnit", "xcreatorUnit"),
        ("application", "xapplication"),
        ("applicationName", "xapplicationName"),
        ("applicationAlias", "xapplicationAlias"),
        ("process", "xprocess"),
        ("processName", "xprocessName"),
        ("serial", "xserial"),
        ("person", "xperson"),
        ("activityUnique", "xactivityUnique"),
        ("createTime", "xcreateTime"),
        ("updateTime", "xupdateTime"),
    ];

    fn compact(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn r46_shared_mapping_serializes_all_selected_columns() {
        let src = lib_src();
        let helper = helper_block(&src);
        let c = compact(&helper);
        for (field, column) in EXPECTED_FIELDS {
            let pattern = format!("(\"{field}\".to_string(),Value::String(row.get::<_,Option<String>>(\"{column}\").unwrap_or_default()))");
            assert!(
                c.contains(&pattern),
                "共享映射未序列化真实字段 {field}←{column}（旧三字段吞噬回归）"
            );
        }
        assert!(!helper.contains("taskStatus"), "禁止伪造 SELECT 不存在的 taskStatus 字段");
        assert!(helper.contains("row.get::<_, Option<String>>"), "字段安全取值必须使用 Option<String>.unwrap_or_default");
    }

    #[test]
    fn r46_both_endpoints_consume_shared_mapping() {
        let src = lib_src();
        for (fn_name, label) in [
            ("taskcompleted_list_my_filter_page_size_size_core", "B-2 filter"),
            ("taskcompleted_list_my_paging_page_size_size_core", "B-1 paging"),
        ] {
            let block = core_block(&src, fn_name);
            assert!(
                compact(&block).contains("rows.iter().map(u2_taskcompleted_list_row).collect()"),
                "{label} 未消费共享 18 列映射（字段吞噬回归）"
            );
            assert!(
                !compact(&block).contains("Value::Object(serde_json::Map::from_iter(["),
                "{label} 不得内联再造仅三字段序列化"
            );
        }
    }
}
