// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t210：`x_general_assemble_worktime` 的 `is_holiday` / `is_workday` /
//! `is_worktime` 在迁移里都是可空 BOOLEAN（无 NOT NULL、无 DEFAULT），
//! 五个读 handler 却用非 Option 的 `row.get("is_*")` 解码：
//! 只要命中一行 NULL，tokio-postgres 的 `Row::get` 就 panic → 500。
//!
//! 每个 handler 一个独立测试（各自 scratch 库，可并行），造一行对应布尔列为 NULL
//! 的数据，断言「不 panic + 按同 crate 惯例降级为 false」。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use general_assemble_control::{
    worktime_indefinedholiday_date, worktime_indefinedworkday_date, worktime_isholiday_date,
    worktime_isworkday_date, worktime_isworktime_date,
};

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

/// 建好 scratch 库并种一行 date 命中、目标布尔列为 NULL 的数据。
async fn fresh_scratch(dbname: &str) -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin 连接");
    c.execute(
        &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {dbname}"), &[])
        .await
        .expect("create scratch");
    drop(c);
    let pool = pool_to(dbname);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch 库迁移");
    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_general_assemble_worktime (id, date, creator) \
         VALUES ('t210-null', '2026-03-01', 't210-probe')",
        &[],
    )
    .await
    .expect("seed 三个布尔列全 NULL");
    pool
}

async fn drop_scratch(dbname: &str) {
    if let Ok(c) = pool_to("postgres").get().await {
        let _ = c
            .execute(
                &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
                &[],
            )
            .await;
    }
}

#[tokio::test]
async fn indefinedholiday_null_is_holiday_does_not_panic() {
    let db = "oa_t210_wt_indef_holiday";
    let pool = fresh_scratch(db).await;
    // 旧实现 panic at lib.rs:2716。
    let v = worktime_indefinedholiday_date(Extension(pool), Path("2026-03-01".to_string()))
        .await
        .expect("indefinedholiday 不得 panic");
    assert_eq!(v.0.get("isHoliday"), Some(&serde_json::Value::Bool(false)));
    assert_eq!(v.0.get("indefined"), Some(&serde_json::Value::Bool(false)));
    drop_scratch(db).await;
}

#[tokio::test]
async fn indefinedworkday_null_is_workday_does_not_panic() {
    let db = "oa_t210_wt_indef_workday";
    let pool = fresh_scratch(db).await;
    // 旧实现 panic at lib.rs:2757。
    let v = worktime_indefinedworkday_date(Extension(pool), Path("2026-03-01".to_string()))
        .await
        .expect("indefinedworkday 不得 panic");
    assert_eq!(v.0.get("isWorkday"), Some(&serde_json::Value::Bool(false)));
    drop_scratch(db).await;
}

#[tokio::test]
async fn isholiday_null_is_holiday_does_not_panic() {
    let db = "oa_t210_wt_isholiday";
    let pool = fresh_scratch(db).await;
    // 旧实现 panic at lib.rs:2798。
    let v = worktime_isholiday_date(Extension(pool), Path("2026-03-01".to_string()))
        .await
        .expect("isholiday 不得 panic");
    assert_eq!(v.0.get("isHoliday"), Some(&serde_json::Value::Bool(false)));
    drop_scratch(db).await;
}

#[tokio::test]
async fn isworkday_null_is_workday_does_not_panic() {
    let db = "oa_t210_wt_isworkday";
    let pool = fresh_scratch(db).await;
    // 旧实现 panic at lib.rs:2838。
    let v = worktime_isworkday_date(Extension(pool), Path("2026-03-01".to_string()))
        .await
        .expect("isworkday 不得 panic");
    assert_eq!(v.0.get("isWorkday"), Some(&serde_json::Value::Bool(false)));
    drop_scratch(db).await;
}

#[tokio::test]
async fn isworktime_null_is_worktime_does_not_panic() {
    let db = "oa_t210_wt_isworktime";
    let pool = fresh_scratch(db).await;
    // 旧实现 panic at lib.rs:2878。
    let v = worktime_isworktime_date(Extension(pool), Path("2026-03-01".to_string()))
        .await
        .expect("isworktime 不得 panic");
    let data = v.0.data.expect("isworktime 缺 data");
    assert_eq!(
        data.get("isWorktime"),
        Some(&serde_json::Value::Bool(false))
    );
    drop_scratch(db).await;
}
