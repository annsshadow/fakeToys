// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R644: jpush device_unbind 跨人解绑真修复回归契约。
//! 目标端点 DELETE /jpush_assemble_control/device/unbind/{deviceName}/{deviceType}
//! 原 handler 仅 require_session(session)? 丢弃身份，UPDATE ... WHERE title/content 无属主谓词，
//! 任意登录者可凭设备名软删他人绑定。修复: 对齐三参数兄弟端点，先取 creator，require_owner 门，
//! UPDATE 保留 deleted_at IS NULL 防 TOCTOU。

use axum::{
    Router,
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use deadpool_postgres::{Manager, Pool};
use jpush_assemble_control::jpush_assemble_control_router;
use serde_json::Value;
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
    c.batch_execute("INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('r644-alice','r644-alice','alice','x'),('r644-bob','r644-bob','bob','x'),('r644-admin','r644-admin','admin','x') ON CONFLICT (id) DO NOTHING;").await.expect("seed persons");
    c.batch_execute("INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('r644-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING;").await.expect("seed role");
    c.batch_execute("INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('r644-admin','r644-role','r644-unit') ON CONFLICT DO NOTHING;").await.expect("seed admin role");
    c.batch_execute("INSERT INTO x_jpush (id,title,content,target,creator,create_time,deleted_at) VALUES ('r644-id-cross','r644-cross','ios','','r644-bob','2026-01-01 00:00:00',NULL),('r644-id-self','r644-self','ios','','r644-alice','2026-01-01 00:00:00',NULL),('r644-id-anon','r644-anon','ios','','r644-bob','2026-01-01 00:00:00',NULL),('r644-id-admin','r644-admin-dev','ios','','r644-bob','2026-01-01 00:00:00',NULL);").await.expect("seed jpush");
}

async fn unbind(app: &Router, who: Option<&str>, device: &str) -> (StatusCode, String) {
    let uri = format!("/jpush_assemble_control/device/unbind/{}/ios", device);
    let req = Request::builder()
        .method("DELETE")
        .uri(&uri)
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
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn deleted_at(pool: &Pool, title: &str) -> Option<String> {
    let c = pool.get().await.expect("conn");
    let r = c
        .query_opt(
            "SELECT deleted_at::text FROM x_jpush WHERE title = $1",
            &[&title],
        )
        .await
        .expect("query");
    r.and_then(|row| row.get::<_, Option<String>>(0))
}

fn is_error(body: &str) -> bool {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(|s| s == "error"))
        .unwrap_or(false)
}

#[tokio::test]
async fn r644_device_unbind_owner_gate() {
    let pool = fresh_scratch("r644_unbind_test").await;
    seed(&pool).await;
    let app = jpush_assemble_control_router(pool.clone());

    // 臂① 跨人解绑：alice 凭 bob 设备名删应 403，且未软删
    let (s1, b1) = unbind(&app, Some("r644-alice"), "r644-cross").await;
    assert_eq!(
        s1,
        StatusCode::FORBIDDEN,
        "cross-user unbind must be 403, got {} body={}",
        s1,
        b1
    );
    assert!(
        deleted_at(&pool, "r644-cross").await.is_none(),
        "cross-user unbind must not soft-delete bob row"
    );

    // 臂② 本人解绑：alice 删自己 → 200 且真落库
    let (s2, b2) = unbind(&app, Some("r644-alice"), "r644-self").await;
    assert_eq!(s2, StatusCode::OK, "self unbind must be 200, body={}", b2);
    assert!(
        deleted_at(&pool, "r644-self").await.is_some(),
        "self unbind must persist deleted_at"
    );

    // 臂③ 匿名：401 且未写库
    let (s3, b3) = unbind(&app, None, "r644-anon").await;
    assert_eq!(
        s3,
        StatusCode::UNAUTHORIZED,
        "anonymous must be 401, got {} body={}",
        s3,
        b3
    );
    assert!(
        deleted_at(&pool, "r644-anon").await.is_none(),
        "anonymous must not soft-delete"
    );

    // 臂④ 不存在设备：not found（error 信封）
    let (s4, b4) = unbind(&app, Some("r644-alice"), "r644-nonexist").await;
    assert_eq!(
        s4,
        StatusCode::OK,
        "not-found returns error envelope 200, body={}",
        b4
    );
    assert!(
        is_error(&b4),
        "not-found must be error envelope, body={}",
        b4
    );

    // 臂⑤ admin 可跨人解绑
    let (s5, b5) = unbind(&app, Some("r644-admin"), "r644-admin-dev").await;
    assert_eq!(
        s5,
        StatusCode::OK,
        "admin cross unbind must be 200, body={}",
        b5
    );
    assert!(
        deleted_at(&pool, "r644-admin-dev").await.is_some(),
        "admin unbind must persist deleted_at"
    );

    // 源码守卫：目标函数体必须含 owner 门，且 SELECT 在 UPDATE 之前
    let src =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs")).expect("src");
    let start = src
        .find("pub async fn device_unbind_deviceName_deviceType")
        .expect("target fn");
    let end = src[start..]
        .find("pub async fn message_test_send")
        .map(|i| start + i)
        .unwrap_or(src.len());
    let body = &src[start..end];
    assert!(
        body.contains("let Some(Extension(sess)) = session else"),
        "must extract session"
    );
    assert!(body.contains("require_owner"), "must call require_owner");
    assert!(
        body.contains("SELECT creator FROM x_jpush"),
        "must select owner before write"
    );
    let sel = body.find("SELECT creator FROM x_jpush").expect("select");
    let upd = body.find("UPDATE x_jpush").expect("update");
    assert!(sel < upd, "owner SELECT must precede UPDATE");
    assert!(
        body.contains("deleted_at IS NULL"),
        "UPDATE must keep deleted_at IS NULL guard"
    );

    println!(
        "R644 five arms OK: cross 403, self 200, anon 401, not-found error, admin 200, source guard passed"
    );
}
