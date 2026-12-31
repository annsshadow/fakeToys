// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t7 回归：控制面日历 #579/#580/#581/#588/#763/#767。

use axum::{
    Json,
    extract::{Extension, Path},
};
use serde_json::json;

#[test]
fn t767_to_ical_datetime_formats() {
    use crate::u2::to_ical_datetime;
    assert_eq!(
        to_ical_datetime(Some("2026-12-30T09:00")),
        "20261230T090000"
    );
    assert_eq!(
        to_ical_datetime(Some("2026-12-30 09:00")),
        "20261230T090000"
    );
    assert_eq!(
        to_ical_datetime(Some("2026-12-30T09:00:15")),
        "20261230T090015"
    );
    assert_eq!(
        to_ical_datetime(Some("2026-12-30T01:00:00Z")),
        "20261230T010000Z"
    );
    assert_eq!(to_ical_datetime(Some("2026-12-30")), "20261230");
}

#[test]
fn t588_u2_validate_event_time_range() {
    use crate::u2::validate_event_time_range;
    assert!(validate_event_time_range(Some("2026-12-30T10:00"), Some("2026-12-30T09:00")).is_err());
    assert!(validate_event_time_range(Some("2026-12-30 10:00"), Some("2026-12-30T10:00")).is_ok());
    assert!(validate_event_time_range(None, Some("2026-12-30T09:00")).is_ok());
}

#[tokio::test]
async fn t580_t581_t763_t767_u2_control_plane_roundtrip() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    const ADMIN: &str = "t7-cal-u2-admin";
    const USER: &str = "t7-cal-u2-user";
    const CAL: &str = "t7-cal-u2";
    let pool = shared::testing::test_pool();
    let c = pool.get().await.expect("db");
    c.execute(
        "DELETE FROM cal_event WHERE id = ANY($1)",
        &[&vec![
            "t7-late".to_string(),
            "t7-null".to_string(),
            "t7-utc".to_string(),
        ]],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM cal_event WHERE createor = ANY($1) OR calendar_id = $2",
        &[&vec![ADMIN.to_string(), USER.to_string()], &CAL],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM cal_calendar WHERE createor = ANY($1) OR id = $2",
        &[&vec![ADMIN.to_string(), USER.to_string()], &CAL],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM auth_person_role WHERE person_id = ANY($1)",
        &[&vec![ADMIN.to_string(), USER.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM auth_person WHERE id = ANY($1)",
        &[&vec![ADMIN.to_string(), USER.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ($1, $1, 't7 admin', 'x'), ($2, $2, 't7 user', 'x')",
        &[&ADMIN, &USER],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) SELECT $1, id, 't7-cal-u2-unit' FROM auth_role WHERE name = 'admin' AND deleted_at IS NULL LIMIT 1",
        &[&ADMIN],
    )
    .await
    .unwrap();

    let admin = Extension(shared::testing::test_session(ADMIN));
    let user = Extension(shared::testing::test_session(USER));
    let created = crate::u2::calendar_create(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session(ADMIN))),
        Json(json!({"name": "t7-cal", "type": "person"})),
    )
    .await
    .expect("calendar_create must succeed");
    let cal_id = created.0.data.as_ref().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    c.execute(
        "UPDATE cal_calendar SET is_public = true WHERE id = $1",
        &[&cal_id],
    )
    .await
    .unwrap();
    let row = c
        .query_one(
            "SELECT target, color FROM cal_calendar WHERE id = $1",
            &[&cal_id],
        )
        .await
        .unwrap();
    assert_eq!(
        row.get::<_, Option<String>>("target").as_deref(),
        Some("person"),
        "#579 target 缺省"
    );
    assert_eq!(
        row.get::<_, Option<String>>("color").as_deref(),
        Some("#1462be"),
        "#579 color 缺省"
    );

    let ev = crate::u2::event_create(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session(ADMIN))),
        Json(json!({"calendarId": cal_id, "title": "t7-default-vis", "startTime": "2026-12-30T08:00", "endTime": "2026-12-30T08:30"})),
    )
    .await
    .expect("event_create without visibility must succeed");
    let ev_id = ev.0.data.as_ref().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let row = c
        .query_one(
            "SELECT visibility, start_time, end_time FROM cal_event WHERE id = $1",
            &[&ev_id],
        )
        .await
        .unwrap();
    assert_eq!(
        row.get::<_, Option<String>>("visibility").as_deref(),
        Some("PUBLIC"),
        "#580 缺省 visibility 必须为 PUBLIC"
    );

    assert!(crate::u2::event_create(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session(ADMIN))),
        Json(json!({"calendarId": cal_id, "title": "t7-inverted", "startTime": "2026-12-30T10:00", "endTime": "2026-12-30T09:00"})),
    )
    .await
    .is_err(), "#588 控制面建事件也必须拒绝结束早于开始");

    c.execute(
        "INSERT INTO cal_event (id, calendar_id, title, start_time, end_time, visibility, status, createor) VALUES 
         ('t7-late', $1, 'late', '2026-12-30 18:00', '2026-12-30 19:00', 'PUBLIC', 'OPEN', $2), 
         ('t7-null', $1, 'null-time', NULL, NULL, NULL, 'OPEN', $2)",
        &[&cal_id, &ADMIN],
    )
    .await
    .unwrap();

    let p1 = crate::u2::event_list_filter(
        Extension(pool.clone()),
        user.clone(),
        Json(json!({"page": 1, "size": 1})),
    )
    .await
    .expect("非管理员第 1 页必须成功");
    let p1 = serde_json::to_value(&p1.0).unwrap();
    assert_eq!(p1["count"].as_i64(), Some(3), "#581 非管理员总数");
    assert_eq!(
        p1["data"][0]["id"].as_str(),
        Some(ev_id.as_str()),
        "#763 08:00 应排最前"
    );
    let p2 = crate::u2::event_list_filter(
        Extension(pool.clone()),
        user.clone(),
        Json(json!({"page": 2, "size": 1})),
    )
    .await
    .expect("非管理员第 2 页必须成功");
    let p2 = serde_json::to_value(&p2.0).unwrap();
    assert_eq!(
        p2["data"][0]["id"].as_str(),
        Some("t7-late"),
        "#763 空格分隔 18:00 排第二"
    );
    let admin_page = crate::u2::event_list_filter(
        Extension(pool.clone()),
        admin.clone(),
        Json(json!({"page": 1, "size": 2})),
    )
    .await
    .expect("#581 管理员分支绑定参数个数必须与 SQL 占位符匹配");
    let admin_page = serde_json::to_value(&admin_page.0).unwrap();
    assert_eq!(admin_page["count"].as_i64(), Some(3));
    let admin_ids: Vec<&str> = admin_page["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap())
        .collect();
    assert_eq!(admin_ids.len(), 2);
    assert_eq!(admin_ids[0], ev_id.as_str());

    let rfc = crate::u2::event_rfc(
        Extension(pool.clone()),
        admin.clone(),
        Path("t7-late".to_string()),
    )
    .await
    .expect("event_rfc 必须成功");
    let text = rfc.0.data.as_ref().unwrap()["rfc"].as_str().unwrap();
    assert!(
        text.contains("DTSTART:20261230T180000"),
        "#767 DTSTART 必须是 iCal 基本格式: {text}"
    );
    assert!(
        text.contains("DTEND:20261230T190000"),
        "#767 DTEND 必须是 iCal 基本格式: {text}"
    );

    c.execute(
        "INSERT INTO cal_event (id, calendar_id, title, start_time, end_time, visibility, status, createor) VALUES 
         ('t7-utc', $1, 'utc', '2026-12-30T01:00:00Z', '2026-12-30T02:00:00Z', 'PUBLIC', 'OPEN', $2)",
        &[&cal_id, &ADMIN],
    )
    .await.unwrap();
    let rfc_utc = crate::u2::event_rfc(Extension(pool.clone()), admin, Path("t7-utc".to_string()))
        .await
        .expect("event_rfc UTC 必须成功");
    assert!(
        rfc_utc.0.data.as_ref().unwrap()["rfc"]
            .as_str()
            .unwrap()
            .contains("DTSTART:20261230T010000Z")
    );

    c.execute(
        "DELETE FROM cal_event WHERE createor = ANY($1) OR calendar_id = $2",
        &[&vec![ADMIN.to_string(), USER.to_string()], &cal_id],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM cal_calendar WHERE createor = ANY($1) OR id = $2",
        &[&vec![ADMIN.to_string(), USER.to_string()], &cal_id],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM auth_person_role WHERE person_id = ANY($1)",
        &[&vec![ADMIN.to_string(), USER.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM auth_person WHERE id = ANY($1)",
        &[&vec![ADMIN.to_string(), USER.to_string()]],
    )
    .await
    .unwrap();
}
