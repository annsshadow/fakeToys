// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t159：calendar_core_entity（ORM 版）属主与可见性回归。
//!
//! RED 名对应 t159 任务书 ⑤：
//! `calendarCore.get.missingReturns404`、`calendarCore.get.publicAnonymousRead`、
//! `calendarCore.requireOwner.normalizedIdentity`、`calendarCore.listPublic.excludesDeletedAt`、
//! `calendarCore.listMy.includesTargetShared`、`calendar.foreignPrivate.uniform404`、
//! `calendar.eventCreate.rejectForeignCalendar`、`calendar.eventList.closedOrMissing.404`、
//! `calendar.eventList.privateVisibilityFiltered`、`calendar.eventUpdate.statusWhitelist`、
//! `calendar.create.targetNotSpoofable`。
//!
//! 仅在真实数据库可用时运行（`shared::testing::test_sea_orm_pool`，同 b70 口径）；
//! 每个用例用独立 `t159-<tag>-` 前缀，先清后种，结束再清，可并行。

use super::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use sea_orm::{DbBackend, Statement};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn db_or_skip(test: &str) -> Option<DatabaseConnection> {
    match shared::testing::test_sea_orm_pool().await {
        Ok(db) => Some(db),
        Err(reason) => {
            eprintln!("SKIP {test}: no database ({reason})");
            None
        }
    }
}

async fn call(
    app: Router,
    who: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut app = app;
    if let Some(person) = who {
        app = app.layer(Extension(shared::testing::test_session(person)));
    }
    let mut builder = Request::builder().uri(uri).method(method);
    let body = match body {
        Some(v) => {
            builder = builder.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.oneshot(builder.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn cleanup_tag(db: &DatabaseConnection, tag: &str) {
    for sql in [
        format!("DELETE FROM x_cal_event WHERE id LIKE '{tag}%' OR calendar_id LIKE '{tag}%'"),
        format!("DELETE FROM x_cal_calendar WHERE id LIKE '{tag}%'"),
    ] {
        let _ = db
            .execute_raw(Statement::from_string(DbBackend::Postgres, sql))
            .await;
    }
}

#[allow(clippy::too_many_arguments)]
async fn seed_calendar(
    db: &DatabaseConnection,
    id: &str,
    createor: &str,
    target: &str,
    is_public: bool,
    status: &str,
    deleted: bool,
) {
    let deleted_expr = if deleted { "NOW()" } else { "NULL::timestamp" };
    let sql = format!(
        "INSERT INTO x_cal_calendar \
         (id, name, type, target, color, createor, is_public, status, create_time, deleted_at) \
         VALUES ($1, 't159', 'PERSON', $2, '#000000', $3, $4, $5, NOW(), {deleted_expr}) \
         ON CONFLICT (id) DO UPDATE SET target = EXCLUDED.target, createor = EXCLUDED.createor, \
         is_public = EXCLUDED.is_public, status = EXCLUDED.status, deleted_at = EXCLUDED.deleted_at"
    );
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        vec![
            id.into(),
            target.into(),
            createor.into(),
            is_public.into(),
            status.into(),
        ],
    ))
    .await
    .expect("seed x_cal_calendar");
}

async fn seed_event(
    db: &DatabaseConnection,
    id: &str,
    calendar_id: &str,
    createor: &str,
    visibility: &str,
) {
    let sql = "INSERT INTO x_cal_event \
         (id, calendar_id, title, start_time, end_time, all_day, visibility, status, createor, create_time) \
         VALUES ($1, $2, 't159', '2026-10-18 00:00:00', '2026-10-18 01:00:00', false, $3, 'OPEN', $4, NOW()) \
         ON CONFLICT (id) DO UPDATE SET calendar_id = EXCLUDED.calendar_id, \
         createor = EXCLUDED.createor, visibility = EXCLUDED.visibility, status = 'OPEN'";
    db.execute_raw(Statement::from_sql_and_values(
        DbBackend::Postgres,
        sql,
        vec![
            id.into(),
            calendar_id.into(),
            visibility.into(),
            createor.into(),
        ],
    ))
    .await
    .expect("seed x_cal_event");
}

fn ids(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(obj) = v.get("data").and_then(|d| d.as_object()) {
        for arr in obj.values().filter_map(|x| x.as_array()) {
            for item in arr {
                if let Some(id) = item.get("id").and_then(|i| i.as_str()) {
                    out.push(id.to_string());
                }
            }
        }
    }
    out
}

#[tokio::test]
async fn calendar_core_get_missing_is_404() {
    // RED: calendarCore.get.missingReturns404
    let Some(db) = db_or_skip("calendarCore.get.missingReturns404").await else {
        return;
    };
    let app = crate::calendar_core_entity_router(db);
    let (st, _) = call(
        app,
        None,
        "GET",
        "/calendar/core/entity/calendar/t159-get-absent",
        None,
    )
    .await;
    assert_eq!(
        st,
        StatusCode::NOT_FOUND,
        "缺失日历匿名读须 404，不得先 401"
    );
}

#[tokio::test]
async fn calendar_core_get_public_allows_anonymous() {
    // RED: calendarCore.get.publicAnonymousRead
    let Some(db) = db_or_skip("calendarCore.get.publicAnonymousRead").await else {
        return;
    };
    cleanup_tag(&db, "t159-getpub-").await;
    seed_calendar(&db, "t159-getpub-cal", "t159-bob", "", true, "OPEN", false).await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, v) = call(
        app,
        None,
        "GET",
        "/calendar/core/entity/calendar/t159-getpub-cal",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "公开日历匿名读应 200");
    assert_eq!(v["data"]["id"], "t159-getpub-cal");
    cleanup_tag(&db, "t159-getpub-").await;
}

#[tokio::test]
async fn calendar_core_require_owner_normalizes_identity() {
    // RED: calendarCore.requireOwner.normalizedIdentity
    let Some(db) = db_or_skip("calendarCore.requireOwner.normalizedIdentity").await else {
        return;
    };
    cleanup_tag(&db, "t159-norm-").await;
    seed_calendar(
        &db,
        "t159-norm-cal",
        " T159-Owner ",
        "",
        false,
        "OPEN",
        false,
    )
    .await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, _) = call(
        app,
        Some("t159-owner"),
        "POST",
        "/calendar/core/entity/calendar/update",
        Some(json!({"id": "t159-norm-cal", "name": "renamed"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "属主比对须 trim+小写归一后放行");
    cleanup_tag(&db, "t159-norm-").await;
}

#[tokio::test]
async fn calendar_core_list_public_excludes_deleted() {
    // RED: calendarCore.listPublic.excludesDeletedAt
    let Some(db) = db_or_skip("calendarCore.listPublic.excludesDeletedAt").await else {
        return;
    };
    cleanup_tag(&db, "t159-pub-").await;
    seed_calendar(&db, "t159-pub-active", "t159-bob", "", true, "OPEN", false).await;
    seed_calendar(&db, "t159-pub-deleted", "t159-bob", "", true, "OPEN", true).await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, v) = call(
        app,
        None,
        "GET",
        "/calendar/core/entity/calendar/list/public",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let list: Vec<String> = v["data"]["data"]
        .as_array()
        .expect("公开列表 data 数组")
        .iter()
        .filter_map(|x| x["id"].as_str().map(str::to_string))
        .collect();
    assert!(list.contains(&"t159-pub-active".to_string()));
    assert!(
        !list.contains(&"t159-pub-deleted".to_string()),
        "软删日历不得出现在公开列表"
    );
    cleanup_tag(&db, "t159-pub-").await;
}

#[tokio::test]
async fn calendar_core_list_my_includes_target_shared() {
    // RED: calendarCore.listMy.includesTargetShared
    let Some(db) = db_or_skip("calendarCore.listMy.includesTargetShared").await else {
        return;
    };
    cleanup_tag(&db, "t159-my-").await;
    seed_calendar(
        &db,
        "t159-my-target",
        "t159-bob",
        "t159-alice",
        false,
        "OPEN",
        false,
    )
    .await;
    seed_calendar(
        &db,
        "t159-my-bobprivate",
        "t159-bob",
        "",
        false,
        "OPEN",
        false,
    )
    .await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, v) = call(
        app,
        Some("t159-alice"),
        "GET",
        "/calendar/core/entity/calendar/list/my",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let list = ids(&v);
    assert!(
        list.contains(&"t159-my-target".to_string()),
        "target 指向本人的共享日历应出现在 list/my（与 SQL 版语义对齐）"
    );
    assert!(!list.contains(&"t159-my-bobprivate".to_string()));
    cleanup_tag(&db, "t159-my-").await;
}

#[tokio::test]
async fn calendar_core_target_shared_can_read_detail_and_events() {
    let Some(db) = db_or_skip("calendarCore.get.targetSharedRead").await else {
        return;
    };
    cleanup_tag(&db, "t159-read-").await;
    seed_calendar(
        &db,
        "t159-read-shared",
        "t159-bob",
        "t159-alice",
        false,
        "OPEN",
        false,
    )
    .await;
    seed_calendar(
        &db,
        "t159-read-foreign",
        "t159-bob",
        "",
        false,
        "OPEN",
        false,
    )
    .await;
    seed_event(
        &db,
        "t159-read-event",
        "t159-read-shared",
        "t159-bob",
        "PUBLIC",
    )
    .await;
    let app = crate::calendar_core_entity_router(db.clone());

    let (st, _) = call(
        app.clone(),
        Some("t159-alice"),
        "GET",
        "/calendar/core/entity/calendar/t159-read-shared",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "target 指向本人应可读日历详情");
    let (st, v) = call(
        app.clone(),
        Some("t159-alice"),
        "GET",
        "/calendar/core/entity/event/list/t159-read-shared",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "target 指向本人应可读事件列表");
    assert!(
        v["data"].to_string().contains("t159-read-event"),
        "事件列表应含公开事件"
    );
    let (st, _) = call(
        app.clone(),
        Some("t159-alice"),
        "GET",
        "/calendar/core/entity/calendar/t159-read-foreign",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "非共享私有日历仍须 404");
    let (st, _) = call(
        app,
        Some("t159-alice"),
        "POST",
        "/calendar/core/entity/calendar/update",
        Some(json!({"id": "t159-read-shared", "name": "hijack"})),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::NOT_FOUND,
        "共享 target 可读但不可写（私有目标日历按防枚举折叠 404）"
    );
    cleanup_tag(&db, "t159-read-").await;
}

#[tokio::test]
async fn calendar_core_foreign_private_is_uniform_404() {
    // RED: calendar.foreignPrivate.uniform404
    let Some(db) = db_or_skip("calendar.foreignPrivate.uniform404").await else {
        return;
    };
    cleanup_tag(&db, "t159-404-").await;
    seed_calendar(&db, "t159-404-cal", "t159-bob", "", false, "OPEN", false).await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, _) = call(
        app,
        Some("t159-alice"),
        "GET",
        "/calendar/core/entity/calendar/t159-404-cal",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "私有非属主须统一 404 防枚举");
    cleanup_tag(&db, "t159-404-").await;
}

#[tokio::test]
async fn calendar_core_event_create_requires_calendar_write() {
    // RED: calendar.eventCreate.rejectForeignCalendar
    let Some(db) = db_or_skip("calendar.eventCreate.rejectForeignCalendar").await else {
        return;
    };
    cleanup_tag(&db, "t159-evc-").await;
    seed_calendar(
        &db,
        "t159-evc-private",
        "t159-bob",
        "",
        false,
        "OPEN",
        false,
    )
    .await;
    seed_calendar(&db, "t159-evc-public", "t159-bob", "", true, "OPEN", false).await;
    let app = crate::calendar_core_entity_router(db.clone());
    let body = |cal: &str| {
        Some(json!({
            "calendar_id": cal,
            "title": "t159",
            "start_time": "2026-10-18T00:00:00",
            "end_time": "2026-10-18T01:00:00"
        }))
    };
    let (st, v) = call(
        app.clone(),
        Some("t159-alice"),
        "POST",
        "/calendar/core/entity/event/create",
        body("t159-evc-private"),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::NOT_FOUND,
        "私有他人日历写事件须 404，实得 {v}"
    );
    let (st, _) = call(
        app,
        Some("t159-alice"),
        "POST",
        "/calendar/core/entity/event/create",
        body("t159-evc-public"),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "公开他人日历写事件须 403");
    cleanup_tag(&db, "t159-evc-").await;
}

#[tokio::test]
async fn calendar_core_event_list_closed_or_missing_is_404() {
    // RED: calendar.eventList.closedOrMissing.404
    let Some(db) = db_or_skip("calendar.eventList.closedOrMissing.404").await else {
        return;
    };
    cleanup_tag(&db, "t159-evl-").await;
    seed_calendar(
        &db,
        "t159-evl-closed",
        "t159-bob",
        "",
        false,
        "CLOSED",
        false,
    )
    .await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, _) = call(
        app.clone(),
        None,
        "GET",
        "/calendar/core/entity/event/list/t159-evl-absent",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "缺失日历事件列表须 404");
    let (st, _) = call(
        app,
        None,
        "GET",
        "/calendar/core/entity/event/list/t159-evl-closed",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "关闭日历事件列表须 404");
    cleanup_tag(&db, "t159-evl-").await;
}

#[tokio::test]
async fn calendar_core_event_list_filters_private_visibility() {
    // RED: calendar.eventList.privateVisibilityFiltered
    let Some(db) = db_or_skip("calendar.eventList.privateVisibilityFiltered").await else {
        return;
    };
    cleanup_tag(&db, "t159-evv-").await;
    seed_calendar(&db, "t159-evv-cal", "t159-bob", "", true, "OPEN", false).await;
    seed_event(&db, "t159-evv-public", "t159-evv-cal", "t159-bob", "PUBLIC").await;
    seed_event(&db, "t159-evv-bob", "t159-evv-cal", "t159-bob", "PRIVATE").await;
    seed_event(
        &db,
        "t159-evv-alice",
        "t159-evv-cal",
        "t159-alice",
        "PRIVATE",
    )
    .await;
    let app = crate::calendar_core_entity_router(db.clone());
    let titles = |v: &Value| -> Vec<String> {
        v["data"]["data"]
            .as_array()
            .expect("事件 data 数组")
            .iter()
            .filter_map(|x| x["id"].as_str().map(str::to_string))
            .collect()
    };
    let (st, v) = call(
        app.clone(),
        Some("t159-alice"),
        "GET",
        "/calendar/core/entity/event/list/t159-evv-cal",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let list = titles(&v);
    assert!(list.contains(&"t159-evv-public".to_string()));
    assert!(
        list.contains(&"t159-evv-alice".to_string()),
        "本人创建私密事件可见"
    );
    assert!(
        !list.contains(&"t159-evv-bob".to_string()),
        "他人私密事件须过滤"
    );
    let (st, v) = call(
        app,
        None,
        "GET",
        "/calendar/core/entity/event/list/t159-evv-cal",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let list = titles(&v);
    assert!(list.contains(&"t159-evv-public".to_string()));
    assert!(!list.contains(&"t159-evv-bob".to_string()));
    assert!(!list.contains(&"t159-evv-alice".to_string()));
    cleanup_tag(&db, "t159-evv-").await;
}

#[tokio::test]
async fn calendar_core_event_update_status_whitelist() {
    // RED: calendar.eventUpdate.statusWhitelist
    let Some(db) = db_or_skip("calendar.eventUpdate.statusWhitelist").await else {
        return;
    };
    cleanup_tag(&db, "t159-evu-").await;
    seed_calendar(&db, "t159-evu-cal", "t159-alice", "", false, "OPEN", false).await;
    seed_event(&db, "t159-evu-ev", "t159-evu-cal", "t159-alice", "PUBLIC").await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, v) = call(
        app,
        Some("t159-alice"),
        "POST",
        "/calendar/core/entity/event/update",
        Some(json!({"id": "t159-evu-ev", "status": "HACKED"})),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::BAD_REQUEST,
        "status 白名单外须 400，实得 {v}"
    );
    assert!(
        v["message"]
            .as_str()
            .unwrap_or_default()
            .contains("unsupported status"),
        "400 须来自 status 白名单而不是时间解析，实得 {v}"
    );
    let (st, _) = call(
        crate::calendar_core_entity_router(db.clone()),
        Some("t159-alice"),
        "POST",
        "/calendar/core/entity/event/update",
        Some(json!({"id": "t159-evu-ev", "status": "CLOSED"})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "白名单内 status 应更新成功");
    cleanup_tag(&db, "t159-evu-").await;
}

#[tokio::test]
async fn calendar_core_create_target_not_spoofable() {
    // RED: calendar.create.targetNotSpoofable
    let Some(db) = db_or_skip("calendar.create.targetNotSpoofable").await else {
        return;
    };
    cleanup_tag(&db, "t159-tgt-").await;
    let app = crate::calendar_core_entity_router(db.clone());
    let (st, _) = call(
        app,
        Some("t159-alice"),
        "POST",
        "/calendar/core/entity/calendar/create",
        Some(json!({"name": "t159", "type": "PERSON", "target": "t159-someone-else"})),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "target 指向他人须 403");
    cleanup_tag(&db, "t159-tgt-").await;
}
