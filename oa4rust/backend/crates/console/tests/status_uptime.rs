// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 独立候选（非 O37 时间戳族）：get_status 用 Option<i64> 解码 x_console_status.xuptime，
//! 但迁移 034 定义该列为 VARCHAR -> 有任何 xid='system' 行即 panic/500。
//! baseline FAIL crates/console/src/lib.rs x_console_status xuptime 即此。

use axum::extract::Extension;
use deadpool_postgres::Pool;
use serde_json::Value;

const SCRATCH_DB: &str = "oa_o38_console_uptime";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://o2server:password@localhost:15440/oa4rust_test".into());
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
    let cols: Vec<(String, String)> = c
        .query(
            "SELECT column_name, udt_name FROM information_schema.columns WHERE table_name='x_console_status' AND column_name='xuptime'",
            &[],
        )
        .await
        .expect("schema probe")
        .iter()
        .map(|r| (r.get::<_, String>(0), r.get::<_, String>(1)))
        .collect();
    assert_eq!(
        cols,
        vec![("xuptime".to_string(), "varchar".to_string())],
        "x_console_status.xuptime 必须是 VARCHAR（非整数类型）"
    );
    c.execute(
        "INSERT INTO x_console_status (id, xid, xstatus, xversion, xuptime) VALUES ('o38-up', 'system', 'running', '1.0.0', '12345')",
        &[],
    )
    .await
    .expect("seed x_console_status xuptime=VARCHAR '12345'");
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
async fn get_status_decodes_varchar_uptime_without_500() {
    let pool = fresh_scratch().await;
    let res = console::get_status(Extension(pool.clone()))
        .await
        .expect("get_status 不应因 VARCHAR→i64 解码失败而 500");
    let data = res.0.data.expect("缺 data");
    let uptime = &data["uptime"];
    assert_eq!(
        uptime,
        &Value::Number(serde_json::Number::from(12345)),
        "uptime 必须保留数值语义 12345"
    );
    drop_scratch().await;
}

/// 静态守卫：xuptime 是 VARCHAR，禁用 row.get::<_, Option<i64>>("xuptime") 裸解码。
#[test]
fn get_status_does_not_decode_varchar_uptime_as_i64() {
    let src = include_str!("../src/lib.rs");
    let start = src
        .find("pub async fn get_status(")
        .expect("get_status 定义");
    let body = &src[start..];
    let end = body.find("\npub async fn ").unwrap_or(body.len());
    let body = &body[..end];
    assert!(
        !body.contains("row.get::<_, Option<i64>>(\"xuptime\")"),
        "xuptime 是 VARCHAR，禁用裸 Option<i64> 解码"
    );
    assert!(
        body.contains("parse::<i64>") || body.contains("xuptime::bigint"),
        "xuptime 必须先取字符串再解析为 i64（或在 SQL 转型）"
    );
}
