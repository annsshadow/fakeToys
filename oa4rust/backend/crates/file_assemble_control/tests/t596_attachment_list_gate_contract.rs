// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t596 真库 RED→GREEN 契约：file 附件/目录列表 7 个读口 × 2 组路由别名
//! 均须 require_session + 非 admin 按 person 归属过滤（admin 放行），
//! 防止任意登录用户按 top/folder/filter_name/complex 枚举他人文件名与属主。
//!
//! 变异可区分：B 的 200 响应不能含 A 的 canary（防只加 Session 不加归属过滤）。

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const ALICE: &str = "t596f-alice";
const BOB: &str = "t596f-bob";
const ADMIN: &str = "t596f-admin";
const CANARY_A: &str = "t596f-canary-alice";
const CANARY_B: &str = "t596f-canary-bob";
const FOLDER_A: &str = "t596f-folder-alice";
const FOLDER_B: &str = "t596f-folder-bob";
const FILE_A: &str = "t596f-file-alice";
const FILE_B: &str = "t596f-file-bob";

fn routes() -> Vec<(&'static str, &'static str)> {
    vec![
        ("GET", "/attachment/list/top"),
        ("GET", "/file/attachment/list/top"),
        ("GET", "/attachment/list/folder/t596f-folder-alice"),
        ("GET", "/file/attachment/list/folder/t596f-folder-alice"),
        ("GET", "/attachment2/list/filter/t596f-canary"),
        ("GET", "/file/attachment2/list/filter/t596f-canary"),
        ("GET", "/attachment2/list/folder/t596f-folder-alice"),
        ("GET", "/file/attachment2/list/folder/t596f-folder-alice"),
        ("GET", "/attachment2/list/top"),
        ("GET", "/file/attachment2/list/top"),
        ("GET", "/complex/folder/t596f-folder-alice"),
        ("GET", "/file/complex/folder/t596f-folder-alice"),
        ("GET", "/complex/top"),
        ("GET", "/file/complex/top"),
    ]
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("seed conn");
    for stmt in [
        "DELETE FROM FILE_FILE WHERE id IN ('t596f-file-alice','t596f-file-bob')",
        "DELETE FROM FILE_FOLDER WHERE id IN ('t596f-folder-alice','t596f-folder-bob')",
        "DELETE FROM auth_person_role WHERE person_id = 't596f-person'",
        "DELETE FROM auth_person WHERE id = 't596f-person'",
        "DELETE FROM auth_role WHERE id = 't596f-role'",
    ] {
        c.execute(stmt, &[]).await.expect("cleanup");
    }
    c.execute(
        "INSERT INTO auth_role (id, name, disable) VALUES ('t596f-role','admin',false) \
         ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
        &[],
    )
    .await
    .expect("seed role");
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) \
         VALUES ('t596f-person', $1, 't596f admin', 'u2-test-noop')",
        &[&ADMIN],
    )
    .await
    .expect("seed admin person");
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
         VALUES ('t596f-person','t596f-role','t596f-unit')",
        &[],
    )
    .await
    .expect("seed admin role");
    c.execute(
        "INSERT INTO FILE_FOLDER (id, name, person, superior, deleted_at) VALUES \
         ($1, $2, $3, NULL, NULL), ($4, $5, $6, NULL, NULL)",
        &[
            &FOLDER_A,
            &CANARY_A,
            &ALICE,
            &FOLDER_B,
            &CANARY_B,
            &BOB,
        ],
    )
    .await
    .expect("seed folders");
    c.execute(
        "INSERT INTO FILE_FILE (id, name, person, superior, reference_type, extension, length, deleted_at) VALUES \
         ($1, $2, $3, $4, 'file', 'txt', 7, NULL), \
         ($5, $6, $7, $8, 'file', 'txt', 7, NULL)",
        &[
            &FILE_A, &CANARY_A, &ALICE, &FOLDER_A, &FILE_B, &CANARY_B, &BOB, &FOLDER_B,
        ],
    )
    .await
    .expect("seed files");
}

async fn call(pool: &Pool, method: &str, uri: &str, person: Option<&str>) -> (StatusCode, String) {
    let app = file_assemble_control::router(pool.clone());
    let mut req = Request::builder()
        .uri(uri)
        .method(Method::from_bytes(method.as_bytes()).unwrap())
        .body(Body::empty())
        .unwrap();
    if let Some(person) = person {
        req.extensions_mut()
            .insert(shared::testing::test_session(person));
    }
    let resp = app.oneshot(req).await.expect("oneshot");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn t596_attachment_list_readouts_require_session_and_owner_scope() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    seed(&pool).await;

    for (method, uri) in routes() {
        let (anon_status, _) = call(&pool, method, uri, None).await;
        assert_eq!(
            anon_status,
            StatusCode::UNAUTHORIZED,
            "匿名不得读取 {method} {uri}"
        );

        let (bob_status, bob_body) = call(&pool, method, uri, Some(BOB)).await;
        assert_eq!(bob_status, StatusCode::OK, "B 自身请求 {method} {uri}");
        assert!(
            !bob_body.contains(CANARY_A),
            "B 不得在 {method} {uri} 读到 A 的 canary：{bob_body}"
        );
        assert!(
            !bob_body.contains(ALICE),
            "B 不得在 {method} {uri} 读到 A 的属主：{bob_body}"
        );
        assert!(
            !bob_body.contains(FILE_A) && !bob_body.contains(FOLDER_A),
            "B 不得在 {method} {uri} 读到 A 的 id：{bob_body}"
        );
        let bob_own_uri = uri.replace(FOLDER_A, FOLDER_B);
        let (bob_own_status, bob_own_body) = call(&pool, method, &bob_own_uri, Some(BOB)).await;
        assert_eq!(bob_own_status, StatusCode::OK, "B 自身请求 {method} {bob_own_uri}");
        assert!(
            bob_own_body.contains(CANARY_B),
            "B 应读到自己的 canary：{method} {bob_own_uri}"
        );

        let (alice_status, alice_body) = call(&pool, method, uri, Some(ALICE)).await;
        assert_eq!(alice_status, StatusCode::OK, "A 自身请求 {method} {uri}");
        assert!(
            alice_body.contains(CANARY_A),
            "A 应读到自己的 canary：{method} {uri}"
        );

        let (admin_status, admin_body) = call(&pool, method, uri, Some(ADMIN)).await;
        assert_eq!(admin_status, StatusCode::OK, "admin 请求 {method} {uri}");
        assert!(
            admin_body.contains(CANARY_A),
            "admin 应读到全部 canary：{method} {uri}"
        );
    }
}
