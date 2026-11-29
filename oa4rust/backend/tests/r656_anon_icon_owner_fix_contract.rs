// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! R656 P1 真修复契约：匿名头像盲读 icon::get 会话身份门 + 双锁收敛。
//! RED：写真父（无身份门 + 双锁 Public）→ 匿名两路径 200 泄露 canary、跨人 200 → 失败。
//! GREEN：修复版匿名 401、跨人 403、本人/admin 200、三键枚举跨人 403 → 全绿。
//! 连接串由 DATABASE_URL 注入（<TEST_HOST>/<PORT>/<USER>/<PASS> 占位，0 真值入库）。

use axum::http::{Method, StatusCode};
use axum::Router;
use deadpool_postgres::tokio_postgres::{Config, NoTls};
use deadpool_postgres::{Manager, Pool};
use serde_json::Value;

const ALICE: &str = "r656-alice";
const BOB: &str = "r656-bob";
const BOB_NAME: &str = "R656-Bob-Canary";
const BOB_ID: &str = "r656-bob-id";
const BOB_ICON: &str = "R656_BOB_ICON_CANARY_BASE64";
const ALICE_ICON: &str = "R656_ALICE_ICON_CANARY_BASE64";
const ADMIN: &str = "r656-admin";
const TOK_ALICE: &str = "r656-tok-alice";
const TOK_ADMIN: &str = "r656-tok-admin";
const DB_SCRATCH: &str = "r656_icon_owner_gate";

fn pool_to(db: &str) -> Pool {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be injected");
    let mut cfg: Config = url.parse().expect("DATABASE_URL parseable");
    cfg.dbname(db);
    Pool::builder(Manager::new(cfg, NoTls))
        .max_size(8)
        .build()
        .expect("pool build")
}

async fn scratch() -> Pool {
    let admin = pool_to("postgres");
    let c = admin.get().await.expect("admin conn");
    c.batch_execute(&format!(
        "DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)",
        DB_SCRATCH
    ))
    .await
    .expect("drop scratch");
    c.batch_execute(&format!("CREATE DATABASE \"{}\"", DB_SCRATCH))
        .await
        .expect("create scratch");
    drop(c);
    let p = pool_to(DB_SCRATCH);
    shared::migrate::run_migrations(&p)
        .await
        .expect("run_migrations");
    p
}

async fn seed(p: &Pool) {
    let c = p.get().await.expect("conn");
    c.batch_execute(&format!(
        "INSERT INTO auth_person (id, unique_id, name, password_hash, icon) VALUES           ('r656-alice-id', '{a}', 'R656-Alice-Canary', 'x', '{ai}'),           ('{bid}', '{b}', '{bn}', 'x', '{bi}'),           ('r656-admin-id', '{adm}', 'R656-Admin-Canary', 'x', '');          INSERT INTO auth_role (id, name) VALUES ('r656-role-admin', 'admin');          INSERT INTO auth_person_role (person_id, role_id, unit_id)            VALUES ('r656-admin-id', 'r656-role-admin', 'r656-unit');",
        a = ALICE,
        ai = ALICE_ICON,
        bid = BOB_ID,
        b = BOB,
        bn = BOB_NAME,
        bi = BOB_ICON,
        adm = ADMIN
    ))
    .await
    .expect("seed auth_person/admin");
}

async fn app(p: &Pool, sm: shared::SessionManager) -> Router {
    oa4rust::create_app(p.clone(), sm, shared::rate_limit::RateLimiter::new())
        .await
        .expect("create_app")
}

async fn send(app: &Router, uri: &str, token: Option<&str>) -> (StatusCode, Value) {
    shared::testing::send_request(app, Method::GET, uri, None, token, None).await
}

#[tokio::test]
async fn r656_anon_icon_owner_gate() {
    let p = scratch().await;
    seed(&p).await;
    let sm = shared::SessionManager::with_pool(p.clone());
    sm.create_session(ALICE.to_string(), TOK_ALICE.to_string())
        .await
        .expect("alice session");
    sm.create_session(ADMIN.to_string(), TOK_ADMIN.to_string())
        .await
        .expect("admin session");
    let app = app(&p, sm).await;

    // ARM1 匿名旧径 /api/person/icon/{bob} → 401，不回显 canary
    let (s, b) = send(&app, &format!("/api/person/icon/{}", BOB), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "ARM1 匿名旧径须401 body={}", b);
    assert!(
        !b.to_string().contains(BOB_ICON),
        "ARM1 匿名不得回显 canary"
    );

    // ARM2 匿名别名路径 → 401，不回显 canary
    let (s, b) = send(
        &app,
        &format!("/api/organization/assemble/personal/icon/{}", BOB),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "ARM2 匿名别名须401 body={}", b);
    assert!(
        !b.to_string().contains(BOB_ICON),
        "ARM2 匿名不得回显 canary"
    );

    // ARM3 跨人 alice 读 bob（三键枚举）→ 403 且无 canary
    for key in [BOB, BOB_NAME, BOB_ID] {
        let (s, b) = send(&app, &format!("/api/person/icon/{}", key), Some(TOK_ALICE)).await;
        assert_eq!(
            s,
            StatusCode::FORBIDDEN,
            "ARM3 跨人读 {} 须403 body={}",
            key,
            b
        );
        assert!(
            !b.to_string().contains(BOB_ICON),
            "ARM3 跨人不得回显 canary"
        );
    }

    // ARM4 本人读自己 unique → 200 回显本人头像
    let (s, b) = send(
        &app,
        &format!("/api/person/icon/{}", ALICE),
        Some(TOK_ALICE),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "ARM4 本人读自己须200 body={}", b);
    assert!(
        b.to_string().contains(ALICE_ICON),
        "ARM4 本人须回显本人头像"
    );

    // ARM5 admin 读 bob → 200 回显 canary
    let (s, b) = send(&app, &format!("/api/person/icon/{}", BOB), Some(TOK_ADMIN)).await;
    assert_eq!(s, StatusCode::OK, "ARM5 admin读bob须200 body={}", b);
    assert!(b.to_string().contains(BOB_ICON), "ARM5 admin须回显bob头像");

    // ARM6 别名路径跨人 → 403
    let (s, b) = send(
        &app,
        &format!("/api/organization/assemble/personal/icon/{}", BOB),
        Some(TOK_ALICE),
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN, "ARM6 别名跨人须403 body={}", b);

    // ARM7 源码守卫：handler 身份门 + 双锁收敛 + 写路由保持
    let icon = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/crates/personal/src/icon.rs"
    ))
    .expect("read icon.rs");
    assert!(
        icon.contains("Extension<SessionManager>"),
        "handler 须注入 SessionManager"
    );
    assert!(
        icon.contains("extract_token_from_headers"),
        "handler 须验签"
    );
    assert!(icon.contains("is_admin"), "handler 须判 admin");
    assert!(icon.contains("Forbidden"), "handler 跨人须 Forbidden");

    let constants = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/crates/shared/src/middleware/constants.rs"
    ))
    .expect("read constants.rs");
    assert!(
        !constants.contains("\"/api/organization/assemble/personal/icon/{person}\""),
        "别名通配豁免须移除"
    );
    assert!(
        !constants.contains("\"/api/person/icon\""),
        "/api/person/icon 前缀豁免须移除"
    );
    assert!(
        constants.contains("\"/api/organization/assemble/personal/person/icon\""),
        "写路由别名豁免须保持（surgical）"
    );

    let rbac = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/crates/shared/src/middleware/rbac.rs"
    ))
    .expect("read rbac.rs");
    assert!(
        !rbac.contains("register_prefix(\"/api/person/icon\", PermissionLevel::Public)"),
        "icon Public 须收敛"
    );
    let rbac_lines: Vec<&str> = rbac.lines().collect();
    for (i, line) in rbac_lines.iter().enumerate() {
        if line.contains("\"/api/organization/assemble/personal/icon\"") {
            let window = rbac_lines[i..(i + 3).min(rbac_lines.len())].join(" ");
            assert!(
                !window.contains("PermissionLevel::Public"),
                "别名 icon 不得 Public"
            );
        }
    }
    assert!(
        rbac.contains("register_prefix(\"/api/organization/assemble/personal/icon\", PermissionLevel::Authenticated)")
            || rbac_lines.iter().any(|l| l.contains("\"/api/organization/assemble/personal/icon\""))
                && rbac_lines.windows(3).any(|w| w[0].contains("\"/api/organization/assemble/personal/icon\"")
                    && w.iter().any(|x| x.contains("PermissionLevel::Authenticated"))),
        "别名 icon 须 Authenticated"
    );
}
