// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R645: message 两 consumed 端点身份盲写真修复回归契约。
//! 目标1 consume_type_type_mockputtopost: 原仅 require_session 丢弃身份，UPDATE x_message
//!        SET consumed=true WHERE id=ANY($1) 无属主谓词 → 任意登录者可凭 id 改他人已读态。
//! 目标2 instant_currentperson_consumed_mockputtopost: 同构缺陷于 x_message_instant。
//! 修复: 逐条取属主(sender / person) + require_owner 门 + UPDATE 带属主谓词防 TOCTOU。

use axum::{
    Router,
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use deadpool_postgres::{Manager, Pool};
use message_assemble_communicate::router;
use serde_json::{Value, json};
use tower::ServiceExt;

fn pg_pool_to(dbname: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
    let mut cfg: deadpool_postgres::tokio_postgres::Config = url.parse().expect("DATABASE_URL");
    cfg.dbname(dbname);
    let mgr = Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(4).build().unwrap()
}

async fn fresh_scratch(dbname: &str) -> Pool {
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
    pool
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("seed conn");
    c.batch_execute("INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('r645-alice','r645-alice','alice','x'),('r645-bob','r645-bob','bob','x'),('r645-admin','r645-admin','admin','x') ON CONFLICT (id) DO NOTHING;").await.expect("seed persons");
    c.batch_execute("INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('r645-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING;").await.expect("seed role");
    c.batch_execute("INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('r645-admin','r645-role','r645-unit') ON CONFLICT DO NOTHING;").await.expect("seed admin role");
    // x_message 行: bob 属主(cross) / alice 属主(self) / bob 属主(anon) / bob 属主(admin-dev)
    c.batch_execute("INSERT INTO x_message (id, sender, consumed) VALUES ('r645-msg-cross','r645-bob',false),('r645-msg-self','r645-alice',false),('r645-msg-anon','r645-bob',false),('r645-msg-admin','r645-bob',false);").await.expect("seed x_message");
    // x_message_instant 行: person 列属主
    c.batch_execute("INSERT INTO x_message_instant (id, person, consumed) VALUES ('r645-ins-cross','r645-bob',false),('r645-ins-self','r645-alice',false),('r645-ins-anon','r645-bob',false),('r645-ins-admin','r645-bob',false);").await.expect("seed x_message_instant");
}

// 两端点统一投递: who=Some 注入会话, None 匿名
async fn call(
    app: &Router,
    who: Option<&str>,
    uri: &str,
    method: &str,
    body: Value,
) -> (StatusCode, String) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("Content-Type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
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
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn consumed(pool: &Pool, table: &str, id: &str) -> Option<bool> {
    let c = pool.get().await.expect("conn");
    let q = format!("SELECT consumed FROM {table} WHERE id = $1");
    let r = c.query_opt(&q, &[&id]).await.expect("query");
    r.and_then(|row| row.get::<_, Option<bool>>(0))
}

fn is_error(body: &str) -> bool {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(|s| s == "error"))
        .unwrap_or(false)
}

#[tokio::test]
async fn r645_consumed_owner_gate() {
    let pool = fresh_scratch("r645_consumed_test").await;
    seed(&pool).await;
    let app = router(pool.clone());
    let msg_uri = "/message/assemble/communicate/consume/type/t1/mockputtopost";
    let ins_uri = "/message/assemble/communicate/instant/currentperson/consumed/mockputtopost";

    // 臂① 跨人: alice 凭 bob 消息 id 改 consumed → 403 且未改库
    let (s1, b1) = call(
        &app,
        Some("r645-alice"),
        msg_uri,
        "POST",
        json!({"idList":["r645-msg-cross"]}),
    )
    .await;
    assert_eq!(
        s1,
        StatusCode::FORBIDDEN,
        "cross-user x_message consumed must be 403, got {} body={}",
        s1,
        b1
    );
    assert_eq!(
        consumed(&pool, "x_message", "r645-msg-cross").await,
        Some(false),
        "cross-user x_message must not flip consumed"
    );

    // 臂② 跨人 instant: alice 凭 bob instant id → 403 且未改库
    let (s2, b2) = call(
        &app,
        Some("r645-alice"),
        ins_uri,
        "POST",
        json!({"idList":["r645-ins-cross"]}),
    )
    .await;
    assert_eq!(
        s2,
        StatusCode::FORBIDDEN,
        "cross-user x_message_instant consumed must be 403, got {} body={}",
        s2,
        b2
    );
    assert_eq!(
        consumed(&pool, "x_message_instant", "r645-ins-cross").await,
        Some(false),
        "cross-user instant must not flip consumed"
    );

    // 臂③ 本人: alice 改自己 → 200 且真落库
    let (s3, b3) = call(
        &app,
        Some("r645-alice"),
        msg_uri,
        "POST",
        json!({"idList":["r645-msg-self"]}),
    )
    .await;
    assert_eq!(
        s3,
        StatusCode::OK,
        "self x_message consumed must be 200, body={}",
        b3
    );
    assert_eq!(
        consumed(&pool, "x_message", "r645-msg-self").await,
        Some(true),
        "self x_message must persist consumed=true"
    );
    let (s3i, b3i) = call(
        &app,
        Some("r645-alice"),
        ins_uri,
        "POST",
        json!({"idList":["r645-ins-self"]}),
    )
    .await;
    assert_eq!(
        s3i,
        StatusCode::OK,
        "self instant consumed must be 200, body={}",
        b3i
    );
    assert_eq!(
        consumed(&pool, "x_message_instant", "r645-ins-self").await,
        Some(true),
        "self instant must persist consumed=true"
    );

    // 臂④ 匿名: 两端点无 session → 401 且未写库
    let (s4, b4) = call(
        &app,
        None,
        msg_uri,
        "POST",
        json!({"idList":["r645-msg-anon"]}),
    )
    .await;
    assert_eq!(
        s4,
        StatusCode::UNAUTHORIZED,
        "anon x_message consumed must be 401, body={}",
        b4
    );
    assert_eq!(
        consumed(&pool, "x_message", "r645-msg-anon").await,
        Some(false),
        "anon must not write x_message"
    );
    let (s4i, b4i) = call(
        &app,
        None,
        ins_uri,
        "POST",
        json!({"idList":["r645-ins-anon"]}),
    )
    .await;
    assert_eq!(
        s4i,
        StatusCode::UNAUTHORIZED,
        "anon instant consumed must be 401, body={}",
        b4i
    );
    assert_eq!(
        consumed(&pool, "x_message_instant", "r645-ins-anon").await,
        Some(false),
        "anon must not write instant"
    );

    // 臂⑤ admin 跨人: require_owner 语义 admin 放行 → 200 且落库
    let (s5, b5) = call(
        &app,
        Some("r645-admin"),
        msg_uri,
        "POST",
        json!({"idList":["r645-msg-admin"]}),
    )
    .await;
    assert_eq!(
        s5,
        StatusCode::OK,
        "admin cross x_message must be 200, body={}",
        b5
    );
    assert_eq!(
        consumed(&pool, "x_message", "r645-msg-admin").await,
        Some(true),
        "admin cross must persist consumed"
    );
    let (s5i, b5i) = call(
        &app,
        Some("r645-admin"),
        ins_uri,
        "POST",
        json!({"idList":["r645-ins-admin"]}),
    )
    .await;
    assert_eq!(
        s5i,
        StatusCode::OK,
        "admin cross instant must be 200, body={}",
        b5i
    );
    assert_eq!(
        consumed(&pool, "x_message_instant", "r645-ins-admin").await,
        Some(true),
        "admin cross instant must persist consumed"
    );

    // 臂⑥ 源码守卫: 两 handler 均保留会话、取属主、require_owner、UPDATE 带归属谓词
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
        .expect("read src");
    let h1 = src
        .split("pub async fn consume_type_type_mockputtopost(")
        .nth(1)
        .expect("h1")
        .split("pub async fn consume_id_type_type(")
        .next()
        .expect("h1 end");
    let h2 = src
        .split("pub async fn instant_currentperson_consumed_mockputtopost(")
        .nth(1)
        .expect("h2")
        .split("pub async fn instant_list_currentperson_consumed_count_count_asc(")
        .next()
        .expect("h2 end");
    for (name, h) in [("consume", h1), ("instant", h2)] {
        assert!(
            h.contains("let Some(sess) = session.as_deref()"),
            "{} must keep session",
            name
        );
        assert!(
            h.contains("require_owner(&pool, sess, &owner)"),
            "{} must gate owner",
            name
        );
        assert!(
            h.contains("UPDATE x_message") && h.contains("owner"),
            "{} UPDATE must carry owner predicate",
            name
        );
    }
    assert!(
        h1.contains("FROM x_message WHERE id = $1"),
        "consume must select sender owner"
    );
    assert!(
        h2.contains("FROM x_message_instant WHERE id = $1"),
        "instant must select person owner"
    );

    let _ = is_error; // 保留辅助供后续扩展, 当前臂全用状态码判定
    println!(
        "R645 two consumed endpoints owner gate OK: cross 403, self 200, anon 401, admin 200, source guards passed"
    );
}
