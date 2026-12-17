// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t174：`x_msg_message.xconsumer` 在迁移里是 **可空**（`034` 的 VARCHAR /
//! `035` 的 TEXT，均无 NOT NULL），真库存在 NULL 行（同 crate `mark_read`
//! 的 t122 修复注释已现场确认）。`update_single`（POST
//! `/message/consume/{id}/type/{type}`）却仍用非 Option 的
//! `row.get::<_, String>("xconsumer")` 解码：命中 NULL 行 → tokio-postgres
//! 在 NULL 上 panic → 500。
//!
//! 本测试在一次性 scratch 库里造一行 xconsumer IS NULL 的消息，直调
//! `update_single`，断言「不 panic + 回错误信封 + 既不误标记也不 403」。
//! 修复前必然 RED（panic: error retrieving column xconsumer）。

use axum::extract::{Extension, Path};
use deadpool_postgres::Pool;
use message::update_single;

const SCRATCH_DB: &str = "oa_msg_t174";

fn pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust_test".into());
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
async fn null_xconsumer_does_not_panic_update_single() {
    let pool = fresh_scratch().await;

    let c = pool.get().await.expect("scratch 连接");
    c.execute(
        "INSERT INTO x_msg_message \
         (id, title, body, type, consumer, xconsumer, is_read, xid, xconsumed) \
         VALUES ('t174-null', 't', 'b', 'info', 'c', NULL, false, 't174-null-xid', false)",
        &[],
    )
    .await
    .expect("seed NULL xconsumer");
    drop(c);

    let resp = update_single(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session("t174-self"))),
        Path(("t174-null-xid".to_string(), "info".to_string())),
    )
    .await
    .expect("NULL 归属不得 panic/500，必须回 200 信封");

    let json = serde_json::to_value(&resp.0).expect("信封序列化");
    assert_eq!(
        json["type"], "error",
        "NULL 归属必须回错误信封而不是伪造成功：{json}"
    );
    assert_eq!(json["message"], "consume not found");
    assert!(
        json.get("data").is_none(),
        "错误信封不得伪造 updated 成功：{json}"
    );

    // 不触发 UPDATE：xconsumed 仍是 false。
    let consumed: bool = pool
        .get()
        .await
        .expect("scratch 连接")
        .query_one(
            "SELECT xconsumed FROM x_msg_message WHERE id = 't174-null'",
            &[],
        )
        .await
        .expect("查 NULL 行")
        .get("xconsumed");
    assert!(!consumed, "NULL 归属行不得被标记已消费");

    drop_scratch().await;
}
