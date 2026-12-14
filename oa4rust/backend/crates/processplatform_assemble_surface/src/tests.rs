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
                .uri("/processplatform/assemble/surface/create")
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
                .uri("/processplatform/assemble/surface/get/surface-1")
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
                .uri("/processplatform/assemble/surface/list/processplatform")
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
                .uri("/processplatform/assemble/surface/save/surface-1")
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
                .uri("/processplatform/assemble/surface/delete/surface-1")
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
                .uri("/processplatform/assemble/surface/preview/surface-1")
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
                .uri("/processplatform/assemble/surface/publish/surface-1")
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
                    .uri("/processplatform/assemble/surface/get/test-id")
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
                    .uri("/processplatform/assemble/surface/list/test-id")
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
                    .uri("/processplatform/assemble/surface/preview/test-id")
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
                    .uri("/processplatform/assemble/surface/create")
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
                    .uri("/processplatform/assemble/surface/delete/test-id")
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
                    .uri("/processplatform/assemble/surface/publish/test-id")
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
                    .uri("/processplatform/assemble/surface/save/test-id")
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
                    .uri("/processplatform/assemble/surface/task/list/date/2024-01-01/hour/09/exclude/draft/true/manage")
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
                    .uri("/processplatform/assemble/surface/task/list/person/p1/exclude/draft/true/manage")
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
                    .uri("/processplatform/assemble/surface/attachment/download/x/work/w/abc.txt.def")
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
        let e = rest
            .find(end)
            .unwrap_or_else(|| panic!("missing {end} after {start}"));
        &rest[..e]
    }

    fn helper_block(src: &str) -> String {
        between(src, "fn u2_taskcompleted_list_row(", "\n#[allow(non_snake_case)]\nasync fn taskcompleted_list_my_filter_page_size_size_core(").to_string()
    }

    fn core_block(src: &str, fn_name: &str) -> String {
        let s = src
            .find(&format!("async fn {fn_name}("))
            .unwrap_or_else(|| panic!("missing {fn_name}"));
        let rest = &src[s..];
        let e = rest
            .find("#[allow(non_snake_case)]\npub async fn")
            .unwrap_or_else(|| panic!("missing wrapper after {fn_name}"));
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
        ("taskStatus", "task_status"),
        ("jobId", "job_id"),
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
            let pattern = format!(
                "(\"{field}\".to_string(),Value::String(row.get::<_,Option<String>>(\"{column}\").unwrap_or_default()))"
            );
            assert!(
                c.contains(&pattern),
                "共享映射未序列化真实字段 {field}←{column}（旧三字段吞噬回归）"
            );
        }
        assert!(
            helper.contains("task_status"),
            "taskStatus 必须来自 119 迁移真实列，不得伪造"
        );
        assert!(
            helper.contains("row.get::<_, Option<String>>"),
            "字段安全取值必须使用 Option<String>.unwrap_or_default"
        );
    }

    #[test]
    fn r46_both_endpoints_consume_shared_mapping() {
        let src = lib_src();
        for (fn_name, label) in [
            (
                "taskcompleted_list_my_filter_page_size_size_core",
                "B-2 filter",
            ),
            (
                "taskcompleted_list_my_paging_page_size_size_core",
                "B-1 paging",
            ),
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

// ── R47 T-02：task 待办列表字段吞噬回归守卫 ───────────────────────────────────
// B-3 task_list_my_filter_page_size_size_core / B-4 task_filter_attribute_filter
// SELECT 23 列却只序列化 id/createTime/updateTime，工作台待办标题/来源/时间恒空。
// 契约断言：共享映射函数逐字段按名安全取值，两个 core handler 都消费该映射
// （B-3 列表 rows.iter().map；B-4 单行 Some(row) 分支）；无 status/source 真列，禁伪造。
#[cfg(test)]
mod r47_task_list_serialization_tests {
    use std::fs;

    fn lib_src() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        fs::read_to_string(path).expect("read processplatform_assemble_surface lib.rs")
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest
            .find(end)
            .unwrap_or_else(|| panic!("missing {end} after {start}"));
        &rest[..e]
    }

    fn helper_block(src: &str) -> String {
        between(
            src,
            "fn u2_task_list_row(",
            "
#[allow(non_snake_case)]
pub async fn task_filter_attribute_filter(",
        )
        .to_string()
    }

    fn core_block(src: &str, marker: &str) -> String {
        let s = src
            .find(marker)
            .unwrap_or_else(|| panic!("missing {marker}"));
        let rest = &src[s..];
        let e = rest
            .find(
                "
#[allow(non_snake_case)]",
            )
            .unwrap_or_else(|| panic!("missing wrapper after {marker}"));
        rest[..e].to_string()
    }

    // 实际 SELECT 23 列（审计报告写 22 列，实测多 xactivityToken）；无 xstatus/status/source。
    const EXPECTED_FIELDS: &[(&str, &str)] = &[
        ("id", "xid"),
        ("job", "xjob"),
        ("title", "xtitle"),
        ("startTime", "xstartTime"),
        ("work", "xwork"),
        ("application", "xapplication"),
        ("applicationName", "xapplicationName"),
        ("applicationAlias", "xapplicationAlias"),
        ("process", "xprocess"),
        ("processName", "xprocessName"),
        ("activity", "xactivity"),
        ("activityName", "xactivityName"),
        ("activityType", "xactivityType"),
        ("activityToken", "xactivityToken"),
        ("person", "xperson"),
        ("identity", "xidentity"),
        ("unit", "xunit"),
        ("creatorPerson", "xcreatorPerson"),
        ("creatorIdentity", "xcreatorIdentity"),
        ("creatorUnit", "xcreatorUnit"),
        ("expireTime", "xexpireTime"),
        ("createTime", "xcreateTime"),
        ("updateTime", "xupdateTime"),
    ];

    fn compact(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn r47_shared_mapping_serializes_all_selected_columns() {
        let src = lib_src();
        let helper = helper_block(&src);
        let c = compact(&helper);
        for (field, column) in EXPECTED_FIELDS {
            let pattern = format!(
                "(\"{field}\".to_string(),Value::String(row.get::<_,Option<String>>(\"{column}\").unwrap_or_default()))"
            );
            assert!(
                c.contains(&pattern),
                "共享映射未序列化真实字段 {field}←{column}（旧三字段吞噬回归）"
            );
        }
        for bogus in ["taskStatus", "status", "source"] {
            assert!(
                !helper.contains(&format!("\"{bogus}\".to_string()")),
                "SELECT 无 {bogus} 真列，禁止伪造"
            );
        }
        assert!(
            helper.contains("row.get::<_, Option<String>>"),
            "字段安全取值必须使用 Option<String>.unwrap_or_default"
        );
    }

    #[test]
    fn r47_b3_and_b4_consume_shared_mapping() {
        let src = lib_src();
        let b3 = core_block(&src, "async fn task_list_my_filter_page_size_size_core(");
        assert!(
            compact(&b3).contains("rows.iter().map(u2_task_list_row).collect()"),
            "B-3 未消费共享 23 列映射（字段吞噬回归）"
        );
        assert!(
            !compact(&b3).contains("Value::Object(serde_json::Map::from_iter(["),
            "B-3 不得内联再造仅三字段序列化"
        );
        let b4 = core_block(&src, "pub async fn task_filter_attribute_filter(");
        assert!(
            b4.contains("let data = u2_task_list_row(&row);"),
            "B-4 函数内必须消费共享映射（字段吞噬回归）"
        );
        assert!(
            !compact(&b4).contains("Value::Object(serde_json::Map::from_iter(["),
            "B-4 不得内联再造仅三字段序列化"
        );
        assert!(
            b4.contains("ActionResult::success(data)"),
            "B-4 成功形状必须保持不变"
        );
        assert!(
            b4.contains("task not found"),
            "B-4 None 分支语义必须保持不变"
        );
    }
}
// ── R48 T-03：read 待阅列表字段吞噬回归守卫 ─────────────────────────────────────
// read_list_my_paging_page_size_size_core SELECT 17 列却只序列化 id/createTime/updateTime，
// 抄送我的待阅页标题/应用/流程恒为破折号。契约断言：共享映射逐字段按名安全取值，
// core 消费该映射；无 status/source 真列，禁伪造。
#[cfg(test)]
mod r48_read_list_serialization_tests {
    use std::fs;

    fn lib_src() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        fs::read_to_string(path).expect("read processplatform_assemble_surface lib.rs")
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest
            .find(end)
            .unwrap_or_else(|| panic!("missing {end} after {start}"));
        &rest[..e]
    }

    fn helper_block(src: &str) -> String {
        between(
            src,
            "fn u2_read_list_row(",
            "#[allow(non_snake_case)]\nasync fn read_list_my_paging_page_size_size_core(",
        )
        .to_string()
    }

    fn core_block(src: &str) -> String {
        between(
            src,
            "async fn read_list_my_paging_page_size_size_core(",
            "#[allow(non_snake_case)]\npub async fn read_list_my_paging_page_size_size(",
        )
        .to_string()
    }

    // 实际 SELECT 17 列；无 status/source 真列。
    const EXPECTED_FIELDS: &[(&str, &str)] = &[
        ("id", "xid"),
        ("job", "xjob"),
        ("work", "xwork"),
        ("workCompleted", "xworkCompleted"),
        ("read", "xread"),
        ("title", "xtitle"),
        ("application", "xapplication"),
        ("applicationName", "xapplicationName"),
        ("applicationAlias", "xapplicationAlias"),
        ("process", "xprocess"),
        ("processName", "xprocessName"),
        ("serial", "xserial"),
        ("person", "xperson"),
        ("identity", "xidentity"),
        ("unit", "xunit"),
        ("createTime", "xcreateTime"),
        ("updateTime", "xupdateTime"),
    ];

    fn compact(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn r48_shared_mapping_serializes_all_selected_columns() {
        let src = lib_src();
        let helper = helper_block(&src);
        let c = compact(&helper);
        for (field, column) in EXPECTED_FIELDS {
            let pattern = format!(
                "(\"{field}\".to_string(),Value::String(row.get::<_,Option<String>>(\"{column}\").unwrap_or_default()))"
            );
            assert!(
                c.contains(&pattern),
                "共享映射未序列化真实字段 {field}←{column}（旧三字段吞噬回归）"
            );
        }
        for bogus in ["status", "source"] {
            assert!(
                !helper.contains(&format!("\"{bogus}\".to_string()")),
                "SELECT 无 {bogus} 真列，禁止伪造"
            );
        }
        assert!(
            helper.contains("row.get::<_, Option<String>>"),
            "字段安全取值必须使用 Option<String>.unwrap_or_default"
        );
    }

    #[test]
    fn r48_core_consumes_shared_mapping() {
        let src = lib_src();
        let core = core_block(&src);
        assert!(
            compact(&core).contains("rows.iter().map(u2_read_list_row).collect()"),
            "read paging core 未消费共享 17 列映射（字段吞噬回归）"
        );
        assert!(
            !compact(&core).contains("Value::Object(serde_json::Map::from_iter(["),
            "core 不得内联再造仅三字段序列化"
        );
        assert!(
            core.contains("ActionResult::legacy_success"),
            "core 成功形状必须保持不变"
        );
    }
}

// ── R63 T-03：read_id 单条 GET 17 列字段吞噬回归守卫 ────────────────────────
// read_id SELECT 17 列却只序列化 id/createTime/updateTime 三字段，ProcessWork
// viewRead 恒降级。契约断言：u2_read_id_row 逐字段按名安全取值，read_id 消费
// 该映射；三原字段兼容；无 status/source 真列禁伪造；成功/未找到形状不变。
#[cfg(test)]
mod r63_read_id_serialization_tests {
    use std::fs;

    fn lib_src() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        fs::read_to_string(path).expect("read processplatform_assemble_surface lib.rs")
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest
            .find(end)
            .unwrap_or_else(|| panic!("missing {end} after {start}"));
        &rest[..e]
    }

    fn helper_block(src: &str) -> String {
        between(
            src,
            "fn u2_read_id_row(",
            "#[allow(non_snake_case)]\npub async fn read_id(",
        )
        .to_string()
    }

    fn read_id_block(src: &str) -> String {
        between(
            src,
            "pub async fn read_id(",
            "#[allow(non_snake_case)]\npub async fn read_id_manage(",
        )
        .to_string()
    }

    // read_id SELECT 与 read list 同源，实际 17 列；无 status/source 真列。
    const EXPECTED_FIELDS: &[(&str, &str)] = &[
        ("id", "xid"),
        ("job", "xjob"),
        ("work", "xwork"),
        ("workCompleted", "xworkCompleted"),
        ("read", "xread"),
        ("title", "xtitle"),
        ("application", "xapplication"),
        ("applicationName", "xapplicationName"),
        ("applicationAlias", "xapplicationAlias"),
        ("process", "xprocess"),
        ("processName", "xprocessName"),
        ("serial", "xserial"),
        ("person", "xperson"),
        ("identity", "xidentity"),
        ("unit", "xunit"),
        ("createTime", "xcreateTime"),
        ("updateTime", "xupdateTime"),
    ];

    fn compact(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn r63_read_id_helper_serializes_all_selected_columns() {
        let src = lib_src();
        let helper = helper_block(&src);
        let c = compact(&helper);
        for (field, column) in EXPECTED_FIELDS {
            let pattern = format!(
                "(\"{field}\".to_string(),Value::String(row.get::<_,Option<String>>(\"{column}\").unwrap_or_default()))"
            );
            assert!(
                c.contains(&pattern),
                "read_id 映射未序列化真实字段 {field}←{column}（17→3 吞噬回归）"
            );
        }
        for bogus in ["status", "source"] {
            assert!(
                !helper.contains(&format!("\"{bogus}\".to_string()")),
                "SELECT 无 {bogus} 真列，禁止伪造"
            );
        }
        assert!(
            helper.contains("row.get::<_, Option<String>>"),
            "字段安全取值必须使用 Option<String>.unwrap_or_default"
        );
    }

    #[test]
    fn r63_read_id_consumes_mapping_and_keeps_shape() {
        let src = lib_src();
        let core = read_id_block(&src);
        let cc = compact(&core);
        assert!(
            cc.contains("letdata=u2_read_id_row(&row);"),
            "read_id 必须消费共享 17 列映射"
        );
        assert!(
            !cc.contains("Value::Object(serde_json::Map::from_iter(["),
            "read_id 不得内联再造仅三字段序列化"
        );
        assert!(
            core.contains("ActionResult::success(data)"),
            "成功响应形状必须保持不变"
        );
        assert!(
            core.contains("read not found"),
            "None 分支错误形状必须保持不变"
        );
        for col in [
            "xid",
            "xjob",
            "xwork",
            "xworkCompleted",
            "xread",
            "xtitle",
            "xapplication",
            "xapplicationName",
            "xapplicationAlias",
            "xprocess",
            "xprocessName",
            "xserial",
            "xperson",
            "xidentity",
            "xunit",
            "xcreateTime",
            "xupdateTime",
        ] {
            assert!(core.contains(col), "SELECT 未真查 {col}");
        }
    }
}

// ── R79：record list work 域流转记录 xtitle→title 真列映射守卫 ───────────────
// 列表 handler 与分页 core 原仅序列化 id/createTime/updateTime，SELECT 中的 xtitle
// 被吞噬导致移动端 process.vue textOf(r,['title','id'],'记录') 恒退化为不可读 UUID。
// 守卫锁死两处 title←xtitle 按名安全映射，保三字段兼容与 SELECT 五列，禁伪字段。
#[cfg(test)]
mod r79_record_title_serialization_tests {
    use std::fs;

    fn lib_src() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        fs::read_to_string(path).expect("read processplatform_assemble_surface lib.rs")
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest
            .find(end)
            .unwrap_or_else(|| panic!("missing {end} after {start}"));
        &rest[..e]
    }

    fn handler_block(src: &str) -> String {
        between(src, "pub async fn record_list_workorworkcompleted_workOrWorkCompleted(", "#[allow(non_snake_case)]\nasync fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core(").to_string()
    }

    fn core_block(src: &str) -> String {
        between(src, "async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core(", "#[allow(non_snake_case)]\npub async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size(").to_string()
    }

    fn compact(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn r79_handler_and_core_map_title_from_xtitle() {
        let src = lib_src();
        let pattern =
            "(\"title\".to_string(),Value::String(row.get::<_,Option<String>>(\"xtitle\")";
        for (name, block) in [("handler", handler_block(&src)), ("core", core_block(&src))] {
            let c = compact(&block);
            assert!(
                c.contains(pattern),
                "{name} 未序列化 title←xtitle 真列（17→3 吞噬回归）"
            );
            for (field, column) in [
                ("id", "xid"),
                ("createTime", "xcreateTime"),
                ("updateTime", "xupdateTime"),
            ] {
                let p = format!(
                    "(\"{field}\".to_string(),Value::String(row.get::<_,Option<String>>(\"{column}\""
                );
                assert!(c.contains(&p), "{name} 丢失原三字段兼容 {field}←{column}");
            }
            for bogus in ["status", "source", "text", "opinion"] {
                assert!(
                    !block.contains(&format!("\"{bogus}\".to_string()")),
                    "SELECT 无 {bogus} 真列，禁止伪造"
                );
            }
        }
    }

    #[test]
    fn r79_select_still_reads_five_columns_and_keeps_shape() {
        let src = lib_src();
        for (name, block) in [("handler", handler_block(&src)), ("core", core_block(&src))] {
            let c = compact(&block);
            assert!(
                c.contains("SELECTxid,xjob,xtitle,"),
                "{name} SELECT 必须以 xid/xjob/xtitle 开头（五列）"
            );
            assert!(
                c.contains("FROMx_recordr"),
                "{name} 必须改读 x_record 真事件表（PP_C_RECORD 无 INSERT 写入方，恒空）"
            );
            assert!(
                c.contains("LOWER(TRIM(r.record_type))IN('complete','reject','terminate')"),
                "{name} 必须按 record_type 白名单（complete/reject/terminate）过滤"
            );
            assert!(
                c.contains("WHERErec.xwork=$1"),
                "{name} 必须保留 xwork=$1 同域过滤"
            );
            assert!(
                block.contains("ActionResult::legacy_success"),
                "{name} 成功响应形状必须保持不变"
            );
        }
    }
}
// ── R53b T-03：worklog work 域流转记录字段吞噬回归守卫 ──────────────────────
// worklog_list_workorworkcompleted_workOrWorkCompleted SELECT 12 列却只序列化
// id/createTime/updateTime，审批详情流转记录恒为破折号。契约断言：共享映射逐字段
// 按名安全取值，handler 消费该映射；无 status/source 真列，禁伪造。
#[cfg(test)]
mod r53b_worklog_serialization_tests {
    use std::fs;

    fn lib_src() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
        fs::read_to_string(path).expect("read processplatform_assemble_surface lib.rs")
    }

    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src.find(start).unwrap_or_else(|| panic!("missing {start}"));
        let rest = &src[s..];
        let e = rest
            .find(end)
            .unwrap_or_else(|| panic!("missing {end} after {start}"));
        &rest[..e]
    }

    fn helper_block(src: &str) -> String {
        between(src, "fn u2_worklog_list_row(", "#[allow(non_snake_case)]\npub async fn worklog_list_workorworkcompleted_workOrWorkCompleted(").to_string()
    }

    fn core_block(src: &str) -> String {
        between(
            src,
            "pub async fn worklog_list_workorworkcompleted_workOrWorkCompleted(",
            "// ═════════ plan002 U2",
        )
        .to_string()
    }

    // 实际 SELECT 12 列；无 status/source/text/opinion 真列。
    const EXPECTED_FIELDS: &[(&str, &str)] = &[
        ("id", "xid"),
        ("job", "xjob"),
        ("work", "xwork"),
        ("workCompleted", "xworkCompleted"),
        ("title", "xtitle"),
        ("person", "xperson"),
        ("identity", "xidentity"),
        ("activity", "xactivity"),
        ("activityName", "xactivityName"),
        ("activityType", "xactivityType"),
        ("createTime", "xcreateTime"),
        ("updateTime", "xupdateTime"),
    ];

    fn compact(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn r53b_shared_mapping_serializes_all_selected_columns() {
        let src = lib_src();
        let helper = helper_block(&src);
        let c = compact(&helper);
        for (field, column) in EXPECTED_FIELDS {
            let pattern = format!(
                "(\"{field}\".to_string(),Value::String(row.get::<_,Option<String>>(\"{column}\").unwrap_or_default()))"
            );
            assert!(
                c.contains(&pattern),
                "共享映射未序列化真实字段 {field}←{column}（旧三字段吞噬回归）"
            );
        }
        for bogus in ["status", "source", "text", "opinion"] {
            assert!(
                !helper.contains(&format!("\"{bogus}\".to_string()")),
                "SELECT 无 {bogus} 真列，禁止伪造"
            );
        }
        assert!(
            helper.contains("row.get::<_, Option<String>>"),
            "字段安全取值必须使用 Option<String>.unwrap_or_default"
        );
    }

    #[test]
    fn r53b_core_consumes_shared_mapping() {
        let src = lib_src();
        let core = core_block(&src);
        assert!(
            compact(&core).contains("rows.iter().map(u2_worklog_list_row).collect()"),
            "worklog core 未消费共享 12 列映射（字段吞噬回归）"
        );
        assert!(
            !compact(&core).contains("Value::Object(serde_json::Map::from_iter(["),
            "core 不得内联再造仅三字段序列化"
        );
        assert!(
            core.contains("ActionResult::legacy_success"),
            "core 成功形状必须保持不变"
        );
    }
}
