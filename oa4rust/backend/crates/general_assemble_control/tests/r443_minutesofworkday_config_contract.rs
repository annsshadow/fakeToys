// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! #443：`worktime_minutesofworkday` 不再丢弃数据库连接恒返 420，
//! 改为与同 crate 其他工时端点共用 `x_general_assemble_worktime` 配置。
//! 无配置（或没有正向分钟数）时仍回退默认 420；配置变化后返回值必须跟随变化。

use axum::body::Body;
use axum::http::{Request, StatusCode};
use deadpool_postgres::Pool;
use general_assemble_control::general_assemble_control_router;
use serde_json::Value;
use tower::ServiceExt;

const SCRATCH_DB: &str = "oa_par_general_r443";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("R443 需 DATABASE_URL 指向临时 PG");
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
        .expect("scratch 迁移");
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

async fn get_value(pool: &Pool) -> i64 {
    let app = general_assemble_control_router(pool.clone());
    let r = app
        .oneshot(
            Request::builder()
                .uri("/general/assemble/control/worktime/minutesofworkday")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("oneshot");
    assert_eq!(r.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(r.into_body(), usize::MAX)
        .await
        .expect("body");
    let json: Value = serde_json::from_slice(&bytes).expect("json");
    let obj = json
        .get("data")
        .and_then(Value::as_object)
        .expect("data 对象");
    assert_eq!(obj.len(), 1, "ActionMinutesOfWorkDay 契约只允许 value 键");
    obj["value"].as_i64().expect("value 为整数")
}

#[tokio::test]
async fn minutesofworkday_follows_worktime_config() {
    let pool = fresh_scratch().await;
    assert_eq!(get_value(&pool).await, 420, "无配置时回退默认 420");

    let c = pool.get().await.expect("scratch 连接");
    c.execute("DELETE FROM x_general_assemble_worktime", &[])
        .await
        .expect("清空worktime");
    c.execute(
        "INSERT INTO x_general_assemble_worktime \
         (id, date, is_holiday, is_workday, is_worktime, minutes, creator) \
         VALUES ('r443-1', '2026-01-01', false, true, true, 480, 'r443-probe'), \
                ('r443-2', '2026-01-02', false, true, false, 999, 'r443-probe'), \
                ('r443-3', '2026-01-03', false, true, true, NULL, 'r443-probe')",
        &[],
    )
    .await
    .expect("seed worktime");
    assert_eq!(
        get_value(&pool).await,
        480,
        "非默认工时配置应按 is_worktime=true 的 minutes 求和，忽略非工时行与 NULL"
    );

    c.execute(
        "UPDATE x_general_assemble_worktime SET minutes = 450 WHERE id = 'r443-1'",
        &[],
    )
    .await
    .expect("更新工时");
    assert_eq!(get_value(&pool).await, 450, "配置变更后返回值必须跟随");

    c.execute("DELETE FROM x_general_assemble_worktime", &[])
        .await
        .expect("清空worktime");
    assert_eq!(get_value(&pool).await, 420, "清空配置后回到默认 420");
    drop(c);
    drop_scratch().await;
}
