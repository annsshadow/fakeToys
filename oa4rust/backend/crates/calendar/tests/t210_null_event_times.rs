// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t210：`cal_event.start_time` / `end_time` 是可空 TEXT
//! （`042_add_calendar_remaining_columns.sql:21-22`），`event_update` 在请求未带
//! 新值时回读旧行并用 `existing.get::<_, String>(...)` 解码：一行显式 NULL
//! 就让 tokio-postgres 的 `Row::get` panic → 500。
//!
//! 本测试在一次性 scratch 库造 start_time/end_time 为 NULL 的事件，带会话直调
//! handler，断言不 panic 且按空串兜底（同文件 Option<String>.unwrap_or_default 惯例）。

use axum::extract::{Extension, Json};
use calendar::{UpdateEventRequest, event_update};
use deadpool_postgres::Pool;
use shared::session::Session;

const SCRATCH_DB: &str = "oa_t210_cal_event";
const PERSON: &str = "t210-person@P";

fn session_for(person: &str) -> Extension<Session> {
    // Session 的 NaiveDateTime 字段经 serde 反序列化，避免为本 crate 新增 chrono 依赖。
    let s: Session = serde_json::from_value(serde_json::json!({
        "token": "t210-probe",
        "person_unique": person,
        "created_at": "2026-01-01T00:00:00",
        "expires_at": "2099-01-01T00:00:00"
    }))
    .expect("构造测试 Session");
    Extension(s)
}

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:scratch@localhost:55571/oa4rust_test".into());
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
        .expect("scratch 库迁移");
    let c = pool.get().await.expect("scratch 连接");
    // t155：event_update 现在先对事件所属日历做 Write 门，事件必须挂在真实且
    // 属主匹配的日历上（本用例只关心 NULL 时间解码，不改变其断言强度）。
    c.execute(
        "INSERT INTO cal_calendar (id, name, type, createor, is_public, status) \
         VALUES ('cal', 't210-cal', 'PERSON', $1, false, 'OPEN')",
        &[&PERSON.to_string()],
    )
    .await
    .expect("seed cal_calendar");
    c.execute(
        "INSERT INTO cal_event \
         (id, calendar_id, title, content, location, start_time, end_time, all_day, visibility, status, createor) \
         VALUES ('t210-event', 'cal', 't', 'c', 'l', NULL, NULL, false, 'public', 'OPEN', $1)",
        &[&PERSON.to_string()],
    )
    .await
    .expect("seed start_time/end_time IS NULL");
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

#[tokio::test]
async fn null_start_end_time_do_not_panic_event_update() {
    let pool = fresh_scratch().await;
    let req = UpdateEventRequest {
        id: Some("t210-event".to_string()),
        title: None,
        content: None,
        location: None,
        start_time: None,
        end_time: None,
        all_day: None,
        visibility: None,
        status: None,
    };

    // 旧实现 panic at lib.rs:530（start_time）。
    let res = event_update(Extension(pool), session_for(PERSON), Json(req))
        .await
        .expect("event_update 不得 panic");
    let event = res.0.data.expect("缺 data");
    assert_eq!(event.start_time, "", "NULL start_time 必须按空串兜底");
    assert_eq!(event.end_time, "", "NULL end_time 必须按空串兜底");
    drop_scratch().await;
}
