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

// ── R79：record list work 域流转记录 xtitle→title 真列映射守卫 ───────────────
// 列表 handler 与分页 core 原仅序列化 id/createTime/updateTime，SELECT 中的 xtitle
// 被吞噬导致移动端 process.vue textOf(r,['title','id'],'记录') 恒退化为不可读 UUID。
// 旧守卫从 lib.rs 截源码，函数迁到 record.rs 后必然 panic；现在直接对 record.rs 的
// 真实实现做契约断言：键集恰好四键、title 读 xtitle、外层投影五列、x_record 白名单
// 与 xwork 同域过滤、legacy_success 形状，且禁止伪造 status/source/text/opinion。
#[cfg(test)]
mod r79_record_title_serialization_tests {
    use crate::dto::contract::{function_body, select_aliases};

    const RECORD_SRC: &str = include_str!("record.rs");
    const HANDLER: &str = "record_list_workorworkcompleted_workOrWorkCompleted";
    const CORE: &str =
        "record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core";

    fn blocks() -> [(&'static str, &'static str); 2] {
        [
            ("handler", function_body(RECORD_SRC, HANDLER)),
            ("core", function_body(RECORD_SRC, CORE)),
        ]
    }

    fn row_map(block: &str) -> &str {
        let start = block.find("Map::from_iter([").expect("行映射必须存在");
        let rest = &block[start..];
        let end = rest.find("]))").expect("行映射必须闭合");
        &rest[..end]
    }

    fn map_keys(map: &str) -> Vec<String> {
        let mut keys = Vec::new();
        let mut rest = map;
        while let Some(i) = rest.find("\".to_string()") {
            let open = rest[..i].rfind('"').expect("键字面量必须有开引号");
            keys.push(rest[open + 1..i].to_string());
            rest = &rest[i + "\".to_string()".len()..];
        }
        keys.sort();
        keys.dedup();
        keys
    }

    fn entry<'a>(map: &'a str, key: &str) -> &'a str {
        let needle = format!("\"{key}\".to_string()");
        let start = map.find(&needle).unwrap_or_else(|| panic!("缺少键 {key}"));
        let rest = &map[start..];
        let end = rest[needle.len()..]
            .find("\".to_string()")
            .map(|i| needle.len() + i)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    #[test]
    fn r79_rows_expose_only_id_title_create_time_update_time() {
        for (name, block) in blocks() {
            assert_eq!(
                map_keys(row_map(block)),
                ["createTime", "id", "title", "updateTime"],
                "{name} 的列表行键集必须恰好是 id/title/createTime/updateTime（少键=字段吞噬，多键=伪造）"
            );
            for bogus in ["status", "source", "text", "opinion"] {
                assert!(
                    !block.contains(format!("\"{bogus}\".to_string()").as_str()),
                    "{name} 禁止伪造 {bogus} 字段"
                );
            }
        }
    }

    #[test]
    fn r79_title_comes_from_xtitle_column() {
        for (name, block) in blocks() {
            let map = row_map(block);
            for (key, column) in [
                ("id", "xid"),
                ("title", "xtitle"),
                ("createTime", "xcreateTime"),
                ("updateTime", "xupdateTime"),
            ] {
                assert!(
                    entry(map, key).contains(format!("\"{column}\"").as_str()),
                    "{name} 的 {key} 必须读取真实列 {column}"
                );
            }
        }
    }

    #[test]
    fn r79_select_reads_five_columns_from_x_record_with_same_scope() {
        for (name, block) in blocks() {
            assert_eq!(
                select_aliases(block, "SELECT ", " FROM (SELECT"),
                ["xid", "xjob", "xtitle", "xcreateTime", "xupdateTime"],
                "{name} 的外层 SELECT 必须恰好投影五列"
            );
            assert!(
                block.contains("FROM x_record r"),
                "{name} 必须读 x_record 真事件表（PP_C_RECORD 无 INSERT 写入方，恒空）"
            );
            assert!(
                block.contains("LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate')"),
                "{name} 必须按 record_type 白名单（complete/reject/terminate）过滤"
            );
            assert!(
                block.contains("WHERE rec.xwork = $1"),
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
