// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R653b: ai_core_entity conversation_list 归属门真修复回归契约。
//! 真父: conversation_list 仅 db 无会话, 全表返回含他人对话标题/userId。
//! 修复: require_session → Unauthorized; 非管理员按 user_id = 会话人过滤;
//!       管理员放行全表。此文件在真父 lib.rs 下必须 RED。

use ai_core_entity::ai_core_entity_router;
use axum::{
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
    Router,
};
use deadpool_postgres::{Manager, Pool};
use sea_orm::{Database, DatabaseConnection};
use serde_json::Value;
use tower::ServiceExt;

fn pg_pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let mut cfg: deadpool_postgres::tokio_postgres::Config = url.parse().expect("DATABASE_URL");
    cfg.dbname(dbname);
    let mgr = Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(4).build().unwrap()
}

fn orm_url_to(dbname: &str) -> String {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    match url.rsplit_once('/') {
        Some((prefix, _)) => format!("{prefix}/{dbname}"),
        None => url,
    }
}

async fn fresh_scratch(dbname: &str) -> (Pool, DatabaseConnection) {
    let admin = pg_pool_to("postgres");
    let c = admin.get().await.expect("admin conn");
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
    let pool = pg_pool_to(dbname);
    shared::migrate::run_migrations(&pool)
        .await
        .expect("scratch migration");
    let db = Database::connect(orm_url_to(dbname))
        .await
        .expect("sea_orm conn");
    (pool, db)
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("seed conn");
    c.batch_execute("INSERT INTO auth_person (id,unique_id,name,password_hash) VALUES ('r653b-alice','r653b-alice','alice','x'),('r653b-bob','r653b-bob','bob','x'),('r653b-admin','r653b-admin','admin','x') ON CONFLICT (id) DO NOTHING;").await.expect("seed persons");
    c.batch_execute("INSERT INTO auth_role (id,name,deleted_at,disable) VALUES ('r653b-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING;").await.expect("seed role");
    c.batch_execute("INSERT INTO auth_person_role (person_id,role_id,unit_id) VALUES ('r653b-admin','r653b-role','r653b-unit');").await.expect("seed admin role");
    c.batch_execute("INSERT INTO x_ai_conversation (id,title,user_id,create_time) VALUES ('r653b-conv-bob','r653b-bob-private-title','r653b-bob','2026-01-01 00:00:00'),('r653b-conv-alice','r653b-alice-own-title','r653b-alice','2026-01-02 00:00:00') ON CONFLICT (id) DO NOTHING;").await.expect("seed conversations");
}

async fn call(app: &Router, who: Option<&str>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method("GET")
        .uri("/api/ai/core/entity/conversation/list")
        .body(Body::empty())
        .unwrap();
    let resp = match who {
        Some(p) => {
            app.clone()
                .layer(Extension(shared::testing::test_session(p)))
                .oneshot(req)
                .await
        }
        None => app.clone().oneshot(req).await,
    }
    .expect("oneshot");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("body");
    let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn has_title(v: &Value, needle: &str) -> bool {
    let s = v.to_string();
    s.contains(needle)
}

#[tokio::test]
async fn conversation_list_owner_gate_e2e() {
    let (_pool, db) = fresh_scratch("oa_r653b_conv_gate").await;
    seed(&_pool).await;
    let app = ai_core_entity_router(db);

    // ① 跨人: alice 不得读到 bob 私有标题 (真父泄露)
    let (s1, v1) = call(&app, Some("r653b-alice")).await;
    assert_eq!(s1, StatusCode::OK, "alice 本人列表应200");
    assert!(
        !has_title(&v1, "r653b-bob-private-title"),
        "跨人标题必须被过滤, v={v1}"
    );
    assert!(has_title(&v1, "r653b-alice-own-title"), "本人标题应可见");
    println!(
        "R653B_ARM1_CROSS_PERSON_FILTERED=1 leaked_bob={}",
        has_title(&v1, "r653b-bob-private-title")
    );

    // ② 本人: bob 可读自己
    let (s2, v2) = call(&app, Some("r653b-bob")).await;
    assert_eq!(s2, StatusCode::OK);
    assert!(
        has_title(&v2, "r653b-bob-private-title"),
        "bob 本人标题应可见"
    );
    assert!(
        !has_title(&v2, "r653b-alice-own-title"),
        "bob 不应见 alice 标题"
    );
    println!("R653B_ARM2_OWNER_READ_OK=1");

    // ③ admin: 全表可读
    let (s3, v3) = call(&app, Some("r653b-admin")).await;
    assert_eq!(s3, StatusCode::OK, "admin 应200");
    assert!(
        has_title(&v3, "r653b-bob-private-title") && has_title(&v3, "r653b-alice-own-title"),
        "admin 应见全表"
    );
    println!("R653B_ARM3_ADMIN_SEES_ALL=1");

    // ④ 匿名: 401
    let (s4, _) = call(&app, None).await;
    assert_eq!(s4, StatusCode::UNAUTHORIZED, "无会话必须401");
    println!("R653B_ARM4_ANON=401");

    // ⑤ 源码守卫: 门在 SQL 前 + user_id 过滤存在
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
        .expect("read lib.rs");
    assert!(
        src.contains("let sess = require_session(session)?;"),
        "require_session门必须在"
    );
    assert!(src.contains("query = query.filter(entities::ai_conversation::Column::UserId.eq(&sess.person_unique))"), "user_id过滤必须在");
    let gate_pos = src.find("let sess = require_session(session)?;").unwrap();
    let query_pos = src
        .find("let mut query = entities::ai_conversation::Entity::find();")
        .unwrap();
    assert!(gate_pos < query_pos, "会话门必须在DB查询之前");
    println!("R653B_ARM5_SOURCE_GUARD=has_session_gate=1 user_id_filter=1 gate_before_query=1");

    println!("R653B_ALL_ARMS_OK");
}
