// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! R649a: list_correlations 身份盲读真修复回归契约。
//! 目标端点 GET /correlation/service/processing/list/{personId}。
//! 原 handler 无 Session、SQL 只按路径 person_id 过滤，任意登录者换 personId 拉他人全部关联。
//! 修复：对齐 get_correlation，取会话 + CORRELATION_READ_OWNER_PREDICATE（本人/creator/admin）。

use axum::{
    Router,
    body::Body,
    extract::Extension,
    http::{Request, StatusCode},
};
use correlation_service_processing::router;
use deadpool_postgres::{Manager, Pool};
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
        &format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", dbname),
        &[],
    )
    .await
    .expect("drop scratch");
    c.execute(&format!("CREATE DATABASE {}", dbname), &[])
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
    c.batch_execute("INSERT INTO auth_person (id, unique_id, name, password_hash) VALUES ('r649a-alice','r649a-alice','alice','x'),('r649a-bob','r649a-bob','bob','x'),('r649a-admin','r649a-admin','admin','x') ON CONFLICT (id) DO NOTHING;").await.expect("seed persons");
    c.batch_execute("INSERT INTO auth_role (id, name, deleted_at, disable) VALUES ('r649a-role','admin',NULL,false) ON CONFLICT (id) DO NOTHING;").await.expect("seed role");
    c.batch_execute("INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ('r649a-admin','r649a-role','r649a-unit') ON CONFLICT DO NOTHING;").await.expect("seed admin role");
    c.batch_execute("INSERT INTO x_correlation (id, person_id, target_id, type, creator, create_time) VALUES ('r649a-c-bob','r649a-bob','TARGET_BOB_SECRET','x','system','2026-01-01 00:00:00'),('r649a-c-alice','r649a-alice','TARGET_ALICE','x','system','2026-01-01 00:00:00'),('r649a-c-bob-by-alice','r649a-bob','TARGET_BOB_CREATED_BY_ALICE','x','r649a-alice','2026-01-01 00:00:00');").await.expect("seed x_correlation");
}

async fn list(app: &Router, who: Option<&str>, person_id: &str) -> (StatusCode, String) {
    let uri = format!("/correlation/service/processing/list/{}", person_id);
    let req = Request::builder()
        .method("GET")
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

fn targets_of(body: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(body).expect("json body");
    v.get("data")
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|x| {
            x.get("targetId")
                .and_then(|t| t.as_str())
                .map(|s| s.to_string())
        })
        .collect()
}

#[tokio::test]
async fn r649a_list_correlations_owner_gate() {
    let pool = fresh_scratch("r649a_list_test").await;
    seed(&pool).await;
    let app = router(pool.clone());

    // 臂① alice 查 bob：不得泄露纯 bob 行；creator=alice 的 bob 行应可见（谓词 OR 分支）
    let (s1, b1) = list(&app, Some("r649a-alice"), "r649a-bob").await;
    assert_eq!(s1, StatusCode::OK, "owner query 200, body={}", b1);
    let t1 = targets_of(&b1);
    assert!(
        !t1.iter().any(|t| t == "TARGET_BOB_SECRET"),
        "cross-person must NOT leak bob-only row; body={}",
        b1
    );
    assert!(
        t1.iter().any(|t| t == "TARGET_BOB_CREATED_BY_ALICE"),
        "creator=alice bob row must be visible via OR predicate; body={}",
        b1
    );

    // 臂② alice 查自己：正常读到
    let (s2, b2) = list(&app, Some("r649a-alice"), "r649a-alice").await;
    assert_eq!(s2, StatusCode::OK, "self query 200, body={}", b2);
    assert!(
        targets_of(&b2).iter().any(|t| t == "TARGET_ALICE"),
        "self row visible; body={}",
        b2
    );

    // 臂③ admin 查他人：可读全部
    let (s3, b3) = list(&app, Some("r649a-admin"), "r649a-bob").await;
    assert_eq!(s3, StatusCode::OK, "admin query 200, body={}", b3);
    let t3 = targets_of(&b3);
    assert!(
        t3.iter().any(|t| t == "TARGET_BOB_SECRET"),
        "admin sees bob-only row; body={}",
        b3
    );
    assert!(
        t3.iter().any(|t| t == "TARGET_BOB_CREATED_BY_ALICE"),
        "admin sees all bob rows; body={}",
        b3
    );

    // 臂④ 匿名：401 先于读库
    let (s4, b4) = list(&app, None, "r649a-bob").await;
    assert_eq!(
        s4,
        StatusCode::UNAUTHORIZED,
        "anonymous must 401; body={}",
        b4
    );

    // 臂⑤ 源码守卫：session 门 + Unauthorized + SQL 谓词 + 绑定 sess.person_unique
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
        .expect("lib.rs");
    let list_fn: String = src
        .split("pub async fn list_correlations")
        .nth(1)
        .expect("list fn")
        .split("/// 读面归属谓词")
        .next()
        .unwrap_or("")
        .to_string();
    assert!(
        list_fn.contains("session: Option<Extension<shared::session::Session>>"),
        "list must take session"
    );
    assert!(
        list_fn.contains("return Err(AppError::Unauthorized)"),
        "list must 401 without session"
    );
    assert!(
        list_fn.contains("CORRELATION_READ_OWNER_PREDICATE"),
        "list SQL must embed owner predicate"
    );
    assert!(
        list_fn.contains("&sess.person_unique"),
        "list must bind session person_unique"
    );

    // 臂⑥ 兄弟谓词存在（fail-closed 语义对齐 get_correlation）
    assert!(
        src.contains("const CORRELATION_READ_OWNER_PREDICATE"),
        "sibling predicate must exist"
    );
    assert!(
        src.contains("NULLIF(BTRIM(creator), '') = $2"),
        "predicate creator branch must exist"
    );

    println!(
        "R649A six arms OK: cross-person leak blocked, OR-predicate, self/admin 200, anon 401, source guard"
    );
}
