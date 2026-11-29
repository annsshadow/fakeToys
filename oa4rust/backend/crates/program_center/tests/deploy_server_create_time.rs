// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 独立候选 t11：deploy_server_o2 用 Option<String> 解码 x_program_deploy_server.create_time，
//! 但迁移 036:411 定义该列为 TIMESTAMPTZ（无 ALTER TYPE）→ 有 o2 行必 panic/500。
//! baseline FAIL crates/program_center/src/lib.rs x_program_deploy_server create_time 即此。

use axum::extract::Extension;
use deadpool_postgres::Pool;
use serde_json::Value;

const SCRATCH_DB: &str = "oa_t11_deploy_ct";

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
    let cols: Vec<(String, String)> = c.query(
        "SELECT column_name, udt_name FROM information_schema.columns WHERE table_name='x_program_deploy_server' AND column_name='create_time'", &[])
        .await.expect("schema probe").iter()
        .map(|r| (r.get::<_, String>(0), r.get::<_, String>(1))).collect();
    assert_eq!(
        cols,
        vec![("create_time".to_string(), "timestamptz".to_string())],
        "x_program_deploy_server.create_time 必须是 TIMESTAMPTZ"
    );
    c.execute(
        "INSERT INTO x_program_deploy_server (id, server_url, status, creator, create_time, server_type) VALUES ('t11-o2', 'https://o2.example', 'active', 't11-owner', NOW(), 'o2')", &[])
        .await.expect("seed x_program_deploy_server o2 row");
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
async fn deploy_server_o2_decodes_timestamptz_create_time() {
    let pool = fresh_scratch().await;
    let res = program_center::deploy_server_o2(Extension(pool.clone()))
        .await
        .expect("deploy_server_o2 不应因 TIMESTAMPTZ→String 解码失败而 500");
    let data = res.0.data.expect("缺 data");
    assert_eq!(data["id"], Value::String("t11-o2".into()));
    let ct = data["createTime"].as_str().unwrap_or("");
    assert!(!ct.is_empty(), "createTime 必须保留时间字符串");
    drop_scratch().await;
}

/// 静态守卫：create_time 是 TIMESTAMPTZ，禁用裸 Option<String> 解码。
#[test]
fn deploy_server_o2_casts_create_time_to_text() {
    let src = include_str!("../src/lib.rs");
    let start = src
        .find("pub async fn deploy_server_o2(")
        .expect("deploy_server_o2 定义");
    let body = &src[start..];
    let end = body.find("\npub async fn ").unwrap_or(body.len());
    let body = &body[..end];
    assert!(
        body.contains("create_time::text AS create_time"),
        "deploy_server_o2 必须用 create_time::text AS create_time 解码 TIMESTAMPTZ"
    );
    assert!(
        body.contains("FROM x_program_deploy_server WHERE"),
        "SQL 必须仍查 x_program_deploy_server"
    );
}
