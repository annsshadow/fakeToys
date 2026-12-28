// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `PUT /calendar_assemble_control/event/list/filter` 真库分页与归属契约。
//!
//! 覆盖：两页无重叠、COUNT 为授权后真实总数、page/size 非法返回 400、
//! 管理员与非管理员两套占位符分支（管理员 SQL 参数个数与行查询一致）、
//! 普通用户即使翻遍所有页也看不到他人私密日历中的事件，
//! 以及 `CALENDAR_EVENT_PAGE_MAX` 与默认 size=100 的单一常量口径。
//!
//! 在独立 scratch 库执行全量迁移并造数，跑完 DROP；需 `DB_REQUIRED=1` 真跑。

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use calendar_assemble_control::calendar_assemble_control_router;
use deadpool_postgres::Pool;
use serde_json::{Value, json};
use shared::testing::test_session;
use tower::util::ServiceExt;

const SCRATCH_DB: &str = "oa_t4_event_filter_page";
const ADMIN: &str = "t4-event-admin";
const ALICE: &str = "t4-event-alice";
const BOB: &str = "t4-event-bob";
const PUBLIC_CAL: &str = "t4-cal-public";
const ALICE_PRIVATE_CAL: &str = "t4-cal-alice-private";
const BOB_PRIVATE_CAL: &str = "t4-cal-bob-private";
const TOTAL_ALLOWED_FOR_BOB: i64 = 14; // 12 公开 + 2 本人日历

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
        .expect("scratch 库全量迁移");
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
                "INSERT INTO auth_role (id, name, disable) VALUES ('t4-event-admin-role', 'admin', false)",
                &[],
            )
            .await
            .expect("造 admin 角色");
            "t4-event-admin-role".to_string()
        }
    };
    for (id, unique_id, name) in [
        ("t4-p-admin", ADMIN, "Admin"),
        ("t4-p-alice", ALICE, "Alice"),
        ("t4-p-bob", BOB, "Bob"),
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
         VALUES ('t4-p-admin', $1, 't4-event-unit')",
        &[&admin_role_id],
    )
    .await
    .expect("授予 admin 角色");

    c.batch_execute(
        "INSERT INTO cal_calendar (id, name, type, is_public, status, createor) VALUES \
           ('t4-cal-public', 'Public', 'PERSON', true, 'OPEN', 't4-event-alice'), \
           ('t4-cal-alice-private', 'Alice Private', 'PERSON', false, 'OPEN', 't4-event-alice'), \
           ('t4-cal-bob-private', 'Bob Private', 'PERSON', false, 'OPEN', 't4-event-bob'); \
         INSERT INTO cal_event (id, calendar_id, title, start_time, all_day, status, createor) \
           SELECT 't4-ev-pub-' || lpad(g::text, 2, '0'), 't4-cal-public', 'pub-' || g, \
                  '2026-12-' || lpad(g::text, 2, '0') || ' 09:00:00', false, 'OPEN', 't4-event-alice' \
           FROM generate_series(1, 12) AS g; \
         INSERT INTO cal_event (id, calendar_id, title, start_time, all_day, status, createor) \
           SELECT 't4-ev-alice-' || lpad(g::text, 2, '0'), 't4-cal-alice-private', 'alice-' || g, \
                  '2026-12-' || lpad(g::text, 2, '0') || ' 10:00:00', false, 'OPEN', 't4-event-alice' \
           FROM generate_series(1, 3) AS g; \
         INSERT INTO cal_event (id, calendar_id, title, start_time, all_day, status, createor) \
           SELECT 't4-ev-bob-' || lpad(g::text, 2, '0'), 't4-cal-bob-private', 'bob-' || g, \
                  '2026-12-' || lpad(g::text, 2, '0') || ' 11:00:00', false, 'OPEN', 't4-event-bob' \
           FROM generate_series(1, 2) AS g; \
         INSERT INTO cal_event (id, calendar_id, title, start_time, all_day, status, createor) \
           VALUES ('t4-ev-draft', 't4-cal-public', 'draft-secret', \
                   '2026-12-31 23:00:00', false, 'DRAFT', 't4-event-alice');",
    )
    .await
    .expect("造日历与事件");
    drop(c);
}

fn filter_url() -> &'static str {
    "/calendar_assemble_control/event/list/filter"
}

async fn call_filter(app: &axum::Router, person_unique: &str, body: Value) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .uri(filter_url())
        .method(Method::PUT)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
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

fn unpack_success(body: &Value) -> (Vec<String>, i64, i64) {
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

#[test]
fn calendar_event_page_max_is_single_source() {
    assert_eq!(shared::calendar_access::CALENDAR_EVENT_PAGE_MAX, 100);
    assert_eq!(
        calendar::CALENDAR_EVENT_PAGE_MAX,
        shared::calendar_access::CALENDAR_EVENT_PAGE_MAX
    );
}

#[tokio::test]
async fn event_list_filter_pagination_and_owner_scope_contract() {
    if !shared::testing::is_db_available().await {
        println!("EVENT_FILTER_PAGINATION_SKIP: no database");
        return;
    }
    let pool = fresh_scratch().await;
    let app = calendar_assemble_control_router(pool.clone());

    // 1) 默认页长与 CALENDAR_EVENT_PAGE_MAX 对齐。
    let (status, body) = call_filter(&app, BOB, json!({})).await;
    assert_eq!(status, StatusCode::OK);
    let (default_ids, default_count, default_size) = unpack_success(&body);
    assert_eq!(
        default_size,
        shared::calendar_access::CALENDAR_EVENT_PAGE_MAX
    );
    assert_eq!(
        default_count, TOTAL_ALLOWED_FOR_BOB,
        "count 必须是授权后真实总数"
    );
    assert_eq!(default_ids.len(), TOTAL_ALLOWED_FOR_BOB as usize);

    // 2) 两页无重叠且首尾确定，count 恒为授权后总数而非页长。
    let (status, p1_body) = call_filter(&app, BOB, json!({"page": 1, "size": 10})).await;
    assert_eq!(status, StatusCode::OK);
    let (p1, p1_count, p1_size) = unpack_success(&p1_body);
    let (status, p2_body) = call_filter(&app, BOB, json!({"page": 2, "size": 10})).await;
    assert_eq!(status, StatusCode::OK);
    let (p2, p2_count, p2_size) = unpack_success(&p2_body);
    assert_eq!(p1.len(), 10);
    assert_eq!(p2.len(), 4);
    assert_eq!((p1_count, p1_size), (TOTAL_ALLOWED_FOR_BOB, 10));
    assert_eq!((p2_count, p2_size), (TOTAL_ALLOWED_FOR_BOB, 10));
    assert!(p1.iter().all(|id| !p2.contains(id)), "两页不得有重叠");
    assert_eq!(p1[0], "t4-ev-pub-01");
    assert_eq!(p1[9], "t4-ev-pub-08");
    assert_eq!(p2[0], "t4-ev-pub-09");

    // 3) 普通用户翻遍所有页也不能枚举他人私密日历事件及非 OPEN 事件。
    let mut bob_seen: Vec<String> = Vec::new();
    for page in 1..=3 {
        let (status, body) = call_filter(&app, BOB, json!({"page": page, "size": 10})).await;
        assert_eq!(status, StatusCode::OK);
        let (ids, count, _) = unpack_success(&body);
        assert_eq!(count, TOTAL_ALLOWED_FOR_BOB);
        bob_seen.extend(ids);
    }
    assert_eq!(bob_seen.len(), TOTAL_ALLOWED_FOR_BOB as usize);
    assert!(
        bob_seen
            .iter()
            .all(|id| !id.starts_with("t4-ev-alice-") && id != "t4-ev-draft"),
        "普通用户不得借分页枚举他人私密事件或非 OPEN 事件: {bob_seen:?}"
    );
    assert!(bob_seen.iter().any(|id| id.starts_with("t4-ev-bob-")));
    let (status, body) = call_filter(&app, BOB, json!({"calendarId": BOB_PRIVATE_CAL})).await;
    assert_eq!(status, StatusCode::OK);
    let (ids, count, _) = unpack_success(&body);
    assert_eq!(count, 2, "本人私密日历事件可见");
    assert!(ids.iter().all(|id| id.starts_with("t4-ev-bob-")));
    let (status, body) = call_filter(&app, BOB, json!({"calendarId": ALICE_PRIVATE_CAL})).await;
    assert_eq!(status, StatusCode::OK);
    let (ids, count, _) = unpack_success(&body);
    assert_eq!((count, ids.len()), (0, 0), "他人私密日历必须不可见");
    let (status, body) = call_filter(&app, BOB, json!({"calendarId": PUBLIC_CAL})).await;
    assert_eq!(status, StatusCode::OK);
    let (ids, count, _) = unpack_success(&body);
    assert_eq!((count, ids.len()), (12, 12), "公开日历事件全量可见");

    // 4) 管理员分支行数占位符随参数个数生成：全量 17 条（12+3+2，不含 DRAFT）。
    let (status, body) = call_filter(&app, ADMIN, json!({"page": 1, "size": 10})).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "管理员分支不得因 $5 缺失返回 500: {body}"
    );
    let (admin_p1, admin_total, admin_size) = unpack_success(&body);
    assert_eq!(admin_total, 17, "管理员 count 必须是全部 OPEN 事件真实总数");
    assert_eq!(admin_size, 10);
    assert_eq!(admin_p1.len(), 10);
    let (status, body) = call_filter(&app, ADMIN, json!({"page": 2, "size": 10})).await;
    assert_eq!(status, StatusCode::OK);
    let (admin_p2, admin_total, _) = unpack_success(&body);
    assert_eq!(admin_total, 17);
    assert_eq!(admin_p2.len(), 7);
    assert!(admin_p1.iter().all(|id| !admin_p2.contains(id)));
    let admin_all: Vec<&String> = admin_p1.iter().chain(admin_p2.iter()).collect();
    assert!(admin_all.iter().any(|id| id.starts_with("t4-ev-alice-")));
    assert!(admin_all.iter().any(|id| id.starts_with("t4-ev-bob-")));
    assert_eq!(admin_p2.last().map(String::as_str), Some("t4-ev-pub-12"));
    // 管理员带 calendarId + title 过滤仍保持动态占位符一致。
    let (status, body) = call_filter(
        &app,
        ADMIN,
        json!({"calendarId": ALICE_PRIVATE_CAL, "title": "alice-", "page": 1, "size": 2}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (admin_filtered, admin_filtered_count, admin_filtered_size) = unpack_success(&body);
    assert_eq!(admin_filtered_count, 3);
    assert_eq!(admin_filtered_size, 2);
    assert_eq!(admin_filtered.len(), 2);

    // 5) 非法 page/size 与字符串/布尔类型返回 400，不静默截断。
    for bad in [
        json!({"page": 0}),
        json!({"page": -1}),
        json!({"size": 0}),
        json!({"size": -5}),
        json!({"size": 101}),
        json!({"size": 200}),
        json!({"page": 1, "size": "abc"}),
        json!({"page": true}),
        json!({"page": i64::MAX, "size": 100}),
    ] {
        for person in [BOB, ADMIN] {
            let (status, body) = call_filter(&app, person, bad.clone()).await;
            assert_eq!(
                status,
                StatusCode::BAD_REQUEST,
                "非法参数必须 400: {bad}, {body}"
            );
            assert_eq!(body["type"], "error");
        }
    }
    // 字符串形式的合法分页仍按整数解析。
    let (status, body) = call_filter(&app, BOB, json!({"page": "2", "size": "5"})).await;
    assert_eq!(status, StatusCode::OK);
    let (ids, count, size) = unpack_success(&body);
    assert_eq!((count, size), (TOTAL_ALLOWED_FOR_BOB, 5));
    assert_eq!(ids.len(), 5);
    assert!(p1.contains(&ids[0]));

    // 6) 样例端点固定 LIMIT 10（保留样例语义，非缺陷）。
    let sample_app = calendar_assemble_control_router(pool.clone());
    let mut req = Request::builder()
        .uri("/calendar_assemble_control/event/list/filter/sample")
        .method(Method::PUT)
        .header("content-type", "application/json")
        .body(Body::from(json!({"page": 99, "size": 999}).to_string()))
        .unwrap();
    req.extensions_mut().insert(test_session(ADMIN));
    let resp = sample_app.oneshot(req).await.expect("sample oneshot");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .expect("sample body");
    let sample: Value = serde_json::from_slice(&bytes).expect("sample json");
    let (sample_ids, sample_count, sample_size) = unpack_success(&sample);
    assert_eq!(sample_ids.len(), 10);
    assert_eq!(sample_count, 10);
    assert_eq!(sample_size, 0);

    drop(app);
    drop_scratch().await;
}
