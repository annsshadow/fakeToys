// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t7 回归：#579/#580/#586/#588/#763

use axum::extract::{Extension, Json, Query};
use shared::error::AppError;

use crate::{
    CreateEventRequest, DeleteCalendarRequest, DeleteEventRequest, EventListQuery,
    UpdateCalendarRequest, calendar_remove, calendar_update, event_create, event_list,
    event_remove, validate_event_time_range,
};

fn session(who: &str) -> Extension<shared::session::Session> {
    Extension(shared::testing::test_session(who))
}

#[test]
fn t588_validate_event_time_range() {
    assert!(matches!(
        validate_event_time_range("2026-12-29T11:00", "2026-12-29T10:00"),
        Err(AppError::BadRequest(_))
    ));
    assert!(validate_event_time_range("2026-12-29T11:00", "2026-12-29T11:00").is_ok());
    assert!(validate_event_time_range("2026-12-29 09:00", "2026-12-29 10:00").is_ok());
    assert!(validate_event_time_range("2026-12-29T01:00:00Z", "2026-12-29T00:00:00Z").is_err());
    assert!(validate_event_time_range("legacy", "free").is_ok());
}

#[tokio::test]
async fn t579_t580_t586_t763_nullable_order_and_range() {
    if !shared::testing::is_db_available().await {
        eprintln!("SKIP (no PG): t579_t580_t586_t763_nullable_order_and_range");
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    let cal_id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO CAL_CALENDAR (id, name, type, target, color, createor, is_public, status)

         VALUES ($1, 't7-null-cal', 'PERSON', NULL, NULL, 't7-owner', false, 'OPEN')",
            &[&cal_id],
        )
        .await
        .unwrap();

    // #579: 改名不因 NULL target/color panic，且不把 target 改成空串以外的值。
    let upd = calendar_update(
        Extension(pool.clone()),
        session("t7-owner"),
        Json(UpdateCalendarRequest {
            id: Some(cal_id.clone()),
            name: Some("t7-renamed".to_string()),
            calendar_type: None,
            target: None,
            color: None,
            description: None,
            is_public: None,
        }),
    )
    .await
    .unwrap();
    assert_eq!(upd.data.as_ref().unwrap().name, "t7-renamed");

    // #588: 结束早于开始被拒绝，不落库。
    let bad = event_create(
        Extension(pool.clone()),
        Some(session("t7-owner")),
        Json(CreateEventRequest {
            calendar_id: Some(cal_id.clone()),
            title: Some("inverted".to_string()),
            content: None,
            location: None,
            start_time: Some("2026-12-29T11:00".to_string()),
            end_time: Some("2026-12-29T10:00".to_string()),
            all_day: None,
            visibility: None,
            createor: None,
        }),
    )
    .await;
    assert!(
        matches!(bad, Err(AppError::BadRequest(_))),
        "end-before-start must be rejected"
    );

    let ev_late = uuid::Uuid::new_v4().to_string();
    let ev_early = uuid::Uuid::new_v4().to_string();
    let ev_null = uuid::Uuid::new_v4().to_string();
    client.execute(
        "INSERT INTO CAL_EVENT (id, calendar_id, title, start_time, end_time, visibility, status, createor)

         VALUES ($1, $2, 'late', '2026-12-30 18:00', '2026-12-30 19:00', NULL, 'OPEN', 't7-owner'), 

                ($3, $2, 'early', '2026-12-30T09:00', '2026-12-30T10:00', 'PUBLIC', 'OPEN', 't7-owner'), 

                ($4, $2, 'null-time', NULL, NULL, NULL, 'OPEN', 't7-owner')",
        &[&ev_late, &cal_id, &ev_early, &ev_null],
    ).await.unwrap();

    // #580/#763: 混合时间格式按真实先后排序，NULL visibility/start_time 不 panic。
    let list = event_list(
        Extension(pool.clone()),
        Some(session("t7-owner")),
        axum::extract::Path(cal_id.clone()),
        Query(EventListQuery::default()),
    )
    .await
    .unwrap();
    let list = list.data.as_ref().unwrap();
    let titles: Vec<&str> = list.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["early", "late", "null-time"],
        "normalized time order + NULL-safe"
    );

    // #586: 可选区间与续页参数能取到目标月份/后续页。
    let page = event_list(
        Extension(pool.clone()),
        Some(session("t7-owner")),
        axum::extract::Path(cal_id.clone()),
        Query(EventListQuery {
            start_time: Some("2026-12-30 00:00".to_string()),
            end_time: Some("2026-12-30T23:59".to_string()),
            page: Some(2),
            size: Some(1),
        }),
    )
    .await
    .unwrap();
    let page = page.data.as_ref().unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].title, "late");

    // #580: NULL 时间/visibility 行删除后返回一致回执与状态。
    let removed = event_remove(
        Extension(pool.clone()),
        session("t7-owner"),
        Json(DeleteEventRequest {
            id: Some(ev_null.clone()),
        }),
    )
    .await
    .unwrap();
    assert_eq!(removed.data.as_ref().unwrap().status, "CLOSED");
    let status: String = client
        .query_one("SELECT status FROM CAL_EVENT WHERE id = $1", &[&ev_null])
        .await
        .unwrap()
        .get(0);
    assert_eq!(status, "CLOSED");

    // #579: 删除 NULL target/color 日历响应与状态一致。
    let cal_removed = calendar_remove(
        Extension(pool.clone()),
        session("t7-owner"),
        Json(DeleteCalendarRequest {
            id: Some(cal_id.clone()),
        }),
    )
    .await
    .unwrap();
    assert_eq!(cal_removed.data.as_ref().unwrap().status, "CLOSED");
    let cal_status: String = client
        .query_one("SELECT status FROM CAL_CALENDAR WHERE id = $1", &[&cal_id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(cal_status, "CLOSED");

    client
        .execute("DELETE FROM CAL_EVENT WHERE calendar_id = $1", &[&cal_id])
        .await
        .unwrap();
    client
        .execute("DELETE FROM CAL_CALENDAR WHERE id = $1", &[&cal_id])
        .await
        .unwrap();
}
