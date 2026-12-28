// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `GET /attendance/assemble/control/attendancedetail/mobile/filter/list/page/{page}/count/{count}`
//! 分页契约：count 必须是同谓词、同权限作用域下的独立 COUNT(*) 真总数，且 size 为实际页长。
//!
//! 回归点：旧实现用 `data.len() as i64` 冒充 count 且 size 恒为 0，
//! 移动端分页器会把本页条数当总数，导致翻页提前终止。
//! 在 scratch 库执行全量迁移后 DROP；无数据库时跳过（`DB_REQUIRED=1` 时失败）。

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::testing::test_session;
use tower::util::ServiceExt;

const SCRATCH_DB: &str = "oa_t7_attendance_mobile_page";
const ADMIN: &str = "t7-att-admin";
const ALICE: &str = "t7-att-alice";
const BOB: &str = "t7-att-bob";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("真库测试需要 DATABASE_URL");
    let mut cfg: deadpool_postgres::tokio_postgres::Config =
        url.parse().expect("DATABASE_URL 解析失败");
    cfg.dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    deadpool_postgres::Pool::builder(mgr)
        .max_size(4)
        .build()
        .unwrap()
}

async fn fresh_scratch() -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {SCRATCH_DB}"), &[])
        .await
        .expect("create scratch");
    drop(c);

    let pool = pool_to(SCRATCH_DB);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 全量迁移");
    seed(&pool).await;
    pool
}

async fn drop_scratch() {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {SCRATCH_DB} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("scratch 连接");
    let role_row = c
        .query_opt(
            "SELECT id FROM auth_role WHERE name = 'admin' AND deleted_at IS NULL AND disable = false LIMIT 1",
            &[],
        )
        .await
        .expect("查 admin 角色");
    let admin_role_id = match role_row {
        Some(r) => r.get::<_, String>("id"),
        None => {
            c.execute(
                "INSERT INTO auth_role (id, name, disable) VALUES ('t7-att-admin-role', 'admin', false)",
                &[],
            )
            .await
            .expect("造 admin 角色");
            "t7-att-admin-role".to_string()
        }
    };
    for (id, unique_id, name) in [
        ("t7-p-admin", ADMIN, "Admin"),
        ("t7-p-alice", ALICE, "Alice"),
        ("t7-p-bob", BOB, "Bob"),
    ] {
        c.execute(
            "INSERT INTO auth_person (id, unique_id, name, password_hash) \
             VALUES ($1, $2, $3, 'not-a-real-hash') \
             ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id",
            &[&id, &unique_id, &name],
        )
        .await
        .expect("造 auth_person");
    }
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
         VALUES ('t7-p-admin', $1, 't7-att-unit')",
        &[&admin_role_id],
    )
    .await
    .expect("授予 admin 角色");

    c.batch_execute(
        "INSERT INTO x_attendance_detail (id, person_id, date, status) \
         SELECT 't7-att-alice-' || lpad(g::text, 2, '0'), 't7-att-alice', \
                '2026-12-' || lpad(g::text, 2, '0'), 'NORMAL' \
         FROM generate_series(1, 12) AS g; \
         INSERT INTO x_attendance_detail (id, person_id, date, status) \
         SELECT 't7-att-bob-' || lpad(g::text, 2, '0'), 't7-att-bob', \
                '2026-12-' || lpad(g::text, 2, '0'), 'NORMAL' \
         FROM generate_series(1, 3) AS g;",
    )
    .await
    .expect("造考勤明细");
    drop(c);
}

async fn call_mobile_page(
    app: &axum::Router,
    person_unique: &str,
    page: i64,
    size: i64,
) -> (StatusCode, Value) {
    let uri = format!(
        "/attendance/assemble/control/attendancedetail/mobile/filter/list/page/{page}/count/{size}"
    );
    let mut req = Request::builder()
        .uri(uri)
        .method(Method::GET)
        .body(Body::empty())
        .unwrap();
    req.extensions_mut().insert(test_session(person_unique));
    let resp = app.clone().oneshot(req).await.expect("oneshot 响应");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("读取响应体");
    let json: Value = serde_json::from_slice(&bytes).expect("JSON 响应");
    (status, json)
}

fn unpack(body: &Value) -> (Vec<String>, i64, i64) {
    assert_eq!(body["type"], "success", "期望 success，实际 {body}");
    let ids = body["data"]
        .as_array()
        .expect("data 必须是数组")
        .iter()
        .map(|v| v["id"].as_str().expect("id 必须是字符串").to_string())
        .collect();
    (
        ids,
        body["count"].as_i64().expect("count 必须是数字"),
        body["size"].as_i64().expect("size 必须是数字"),
    )
}

#[tokio::test]
async fn attendance_mobile_filter_page_count_is_real_total_and_scope_bound() {
    if !shared::testing::is_db_available().await {
        println!("ATTENDANCE_MOBILE_PAGE_SKIP: no database");
        return;
    }
    let pool = fresh_scratch().await;
    let app = attendance_assemble_control::routes::attendance_assemble_control_routes(pool.clone());

    // 1) 普通用户：count 为权限作用域内真实总数 3，而非第一页长度 2；size 为实际页长。
    let (status, body) = call_mobile_page(&app, BOB, 1, 2).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (p1, p1_count, p1_size) = unpack(&body);
    assert_eq!((p1.len(), p1_count, p1_size), (2, 3, 2));
    assert!(p1.iter().all(|id| id.starts_with("t7-att-bob-")));

    // 2) 第二页仍有数据且 count 恒为 3；两页无重叠。
    let (status, body) = call_mobile_page(&app, BOB, 2, 2).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (p2, p2_count, p2_size) = unpack(&body);
    assert_eq!((p2.len(), p2_count, p2_size), (1, 3, 2));
    assert!(p1.iter().all(|id| !p2.contains(id)));

    // 3) 越界页返回空数据但 count 仍为总数（页长冒充总数在旧实现下会变成 count=0）。
    let (status, body) = call_mobile_page(&app, BOB, 5, 2).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (p5, p5_count, p5_size) = unpack(&body);
    assert_eq!((p5.len(), p5_count, p5_size), (0, 3, 2));

    // 4) 管理员：count 为全公司 15 条，size 与实际页长一致，能看到 Alice/Bob 数据。
    let (status, body) = call_mobile_page(&app, ADMIN, 1, 10).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (admin_p1, admin_count, admin_size) = unpack(&body);
    assert_eq!((admin_p1.len(), admin_count, admin_size), (10, 15, 10));
    let (status, body) = call_mobile_page(&app, ADMIN, 2, 10).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (admin_p2, admin_count, _) = unpack(&body);
    assert_eq!((admin_p2.len(), admin_count), (5, 15));
    assert!(admin_p1.iter().all(|id| !admin_p2.contains(id)));
    assert!(admin_p1.iter().any(|id| id.starts_with("t7-att-alice-")));
    assert!(admin_p2.iter().any(|id| id.starts_with("t7-att-bob-")));

    // 5) 真实错误语义：非法分页参数必须走 HTTP 400 + type:error，
    //    不能用 HTTP 200 + type:error 假成功（前端 2xx 信封解析会吞掉错误）。
    for (page, size) in [(1, 0), (1, 201), (1, -1)] {
        let (status, body) = call_mobile_page(&app, BOB, page, size).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "非法分页必须 400: {body}");
        assert_eq!(body["type"], "error");
        assert!(
            body["message"]
                .as_str()
                .is_some_and(|m| !m.trim().is_empty()),
            "错误信封必须带真实业务原因: {body}"
        );
    }
    // 缺 Session 必须走 401，不得返回 200 + type:error。
    let req = Request::builder()
        .uri("/attendance/assemble/control/attendancedetail/mobile/filter/list/page/1/count/2")
        .method(Method::GET)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.expect("oneshot 无 Session");
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("读取无 Session 响应体");
    let no_session: Value = serde_json::from_slice(&bytes).expect("JSON 响应");
    assert_eq!(no_session["type"], "error");

    drop(app);
    drop_scratch().await;
}
