// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t617 真库 RED→GREEN 契约：t612 三条剩余越权读口
//! 1) share_list_att_share_shareId_folder_folderId（含 folder 委托别名）须校验 shareId 与目录归属；
//! 2) folder_id / folder2_id 须 require_session + require_owner；
//! 3) editor_list 须 require_session + 非 admin 仅返回本人 person。
//!
//! 变异可区分：B 的 200/403 响应不得含 A 的 canary；有效分享 token 仍可访问属主目录。

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use deadpool_postgres::Pool;
use tower::ServiceExt;

const ALICE: &str = "t617-alice";
const BOB: &str = "t617-bob";
const ADMIN: &str = "t617-admin";
const CANARY_A: &str = "t617-canary-alice";
const CANARY_B: &str = "t617-canary-bob";
const FOLDER_A: &str = "t617-folder-alice";
const FOLDER_B: &str = "t617-folder-bob";
const FILE_A: &str = "t617-file-alice";
const FILE_B: &str = "t617-file-bob";
const SHARE_A: &str = "t617-share-alice";
const SHARE_B: &str = "t617-share-bob";
const SHARE_EXPIRED: &str = "t617-share-expired";
const ADMIN_ROLE: &str = "t617-admin-role";
const ADMIN_PERSON: &str = "t617-admin-person";

fn share_routes(folder: &str) -> Vec<String> {
    vec![
        format!("/file/share/list/att/share/{SHARE_B}/folder/{folder}"),
        format!("/share/list/att/share/{SHARE_B}/folder/{folder}"),
        format!("/file/share/list/folder/share/{SHARE_B}/folder/{folder}"),
        format!("/share/list/folder/share/{SHARE_B}/folder/{folder}"),
    ]
}

fn folder_routes(id: &str) -> Vec<String> {
    vec![
        format!("/file/folder/{id}"),
        format!("/file/folder2/{id}"),
        format!("/folder/{id}"),
        format!("/folder2/{id}"),
    ]
}

async fn seed(pool: &Pool) {
    let c = pool.get().await.expect("seed conn");
    for stmt in [
        "DELETE FROM FILE_SHARE WHERE id IN ('t617-share-alice','t617-share-bob','t617-share-expired')",
        "DELETE FROM FILE_FILE WHERE id IN ('t617-file-alice','t617-file-bob')",
        "DELETE FROM FILE_FOLDER WHERE id IN ('t617-folder-alice','t617-folder-bob')",
        "DELETE FROM auth_person_role WHERE person_id = 't617-admin-person'",
        "DELETE FROM auth_person WHERE id = 't617-admin-person'",
        "DELETE FROM auth_role WHERE id = 't617-admin-role'",
    ] {
        c.execute(stmt, &[]).await.expect("cleanup");
    }
    c.execute(
        "INSERT INTO auth_role (id, name, disable) VALUES ($1, 'admin', false)",
        &[&ADMIN_ROLE],
    )
    .await
    .expect("seed role");
    c.execute(
        "INSERT INTO auth_person (id, unique_id, name, password_hash) \
         VALUES ($1, $2, 't617 admin', 'u2-test-noop')",
        &[&ADMIN_PERSON, &ADMIN],
    )
    .await
    .expect("seed admin person");
    c.execute(
        "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1, $2, 't617-unit')",
        &[&ADMIN_PERSON, &ADMIN_ROLE],
    )
    .await
    .expect("seed admin role");
    c.execute(
        "INSERT INTO FILE_FOLDER (id, name, person, superior, deleted_at) VALUES \
         ($1, $2, $3, NULL, NULL), ($4, $5, $6, NULL, NULL)",
        &[&FOLDER_A, &CANARY_A, &ALICE, &FOLDER_B, &CANARY_B, &BOB],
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
    c.execute(
        "INSERT INTO FILE_SHARE (id, person, name, file_id, file_type, extension, length, share_type, valid_time) VALUES \
         ($1, $2, $3, $4, 'file', 'txt', 7, 'password', NULL), \
         ($5, $6, $7, $8, 'file', 'txt', 7, 'password', NULL), \
         ($9, $2, $3, $4, 'file', 'txt', 7, 'password', '1970-01-01 00:00:00'::TIMESTAMP)",
        &[
            &SHARE_A, &ALICE, &CANARY_A, &FILE_A, &SHARE_B, &BOB, &CANARY_B, &FILE_B, &SHARE_EXPIRED,
        ],
    )
    .await
    .expect("seed shares");
}

async fn call(pool: &Pool, uri: &str, person: Option<&str>) -> (StatusCode, String) {
    let app = file_assemble_control::router(pool.clone());
    let mut req = Request::builder()
        .uri(uri)
        .method(Method::GET)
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
async fn t617_share_list_folder_metadata_and_editor_list_require_owned_gates() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    seed(&pool).await;

    // 1) 分享目录列表：必须校验 shareId 有效性与目录归属，禁止借他人 shareId 枚举任意目录。
    for uri in share_routes(FOLDER_A) {
        let (anon_status, _) = call(&pool, &uri, None).await;
        assert_eq!(anon_status, StatusCode::UNAUTHORIZED, "匿名不得读取 {uri}");

        let (bob_status, bob_body) = call(&pool, &uri, Some(BOB)).await;
        assert_eq!(bob_status, StatusCode::FORBIDDEN, "B 越权访问 {uri}");
        assert!(!bob_body.contains(CANARY_A), "B 不得读 A canary: {uri}");

        let (expired_status, expired_body) =
            call(&pool, &uri.replace(SHARE_B, SHARE_EXPIRED), Some(BOB)).await;
        assert_eq!(
            expired_status,
            StatusCode::FORBIDDEN,
            "失效分享不得读 {uri}"
        );
        assert!(
            !expired_body.contains(CANARY_A),
            "失效分享不得泄露 A canary: {uri}"
        );

        let (alice_status, alice_body) =
            call(&pool, &uri.replace(SHARE_B, SHARE_A), Some(ALICE)).await;
        assert_eq!(alice_status, StatusCode::OK, "属主 A 可读 {uri}");
        assert!(
            alice_body.contains(CANARY_A),
            "属主 A 应见自身 canary: {uri}"
        );

        let (admin_status, admin_body) =
            call(&pool, &uri.replace(SHARE_B, SHARE_A), Some(ADMIN)).await;
        assert_eq!(admin_status, StatusCode::OK, "admin 可读 {uri}");
        assert!(admin_body.contains(CANARY_A), "admin 应见 A canary: {uri}");

        // 有效分享 token 按公开通道保留：持 A 的有效分享读 A 目录成功。
        let (shared_status, shared_body) =
            call(&pool, &uri.replace(SHARE_B, SHARE_A), Some(BOB)).await;
        assert_eq!(shared_status, StatusCode::OK, "有效分享 token 应保留 {uri}");
        assert!(
            shared_body.contains(CANARY_A),
            "有效分享 token 应见 A canary: {uri}"
        );
    }

    // 2) 目录详情：必须 require_session + require_owner。
    for uri in folder_routes(FOLDER_A) {
        let (anon_status, _) = call(&pool, &uri, None).await;
        assert_eq!(anon_status, StatusCode::UNAUTHORIZED, "匿名不得读取 {uri}");

        let (bob_status, bob_body) = call(&pool, &uri, Some(BOB)).await;
        assert_eq!(bob_status, StatusCode::FORBIDDEN, "B 不得读 A 目录 {uri}");
        assert!(!bob_body.contains(CANARY_A), "B 不得读 A 目录名: {uri}");

        let (alice_status, alice_body) = call(&pool, &uri, Some(ALICE)).await;
        assert_eq!(alice_status, StatusCode::OK, "A 可读自身目录 {uri}");
        assert!(alice_body.contains(CANARY_A), "A 应见自身目录名: {uri}");

        let (admin_status, admin_body) = call(&pool, &uri, Some(ADMIN)).await;
        assert_eq!(admin_status, StatusCode::OK, "admin 可读 {uri}");
        assert!(admin_body.contains(CANARY_A), "admin 应见 A 目录名: {uri}");
    }

    // 3) editor_list：非 admin 仅返回自身 person，admin 可见全站。
    for uri in ["/editor/list", "/file/editor/list"] {
        let (anon_status, _) = call(&pool, uri, None).await;
        assert_eq!(anon_status, StatusCode::UNAUTHORIZED, "匿名不得读取 {uri}");

        let (bob_status, bob_body) = call(&pool, uri, Some(BOB)).await;
        assert_eq!(bob_status, StatusCode::OK, "B 可读 {uri}");
        assert!(!bob_body.contains(ALICE), "B 不得枚举 A person: {uri}");
        assert!(bob_body.contains(BOB), "B 应见自身 person: {uri}");

        let (alice_status, alice_body) = call(&pool, uri, Some(ALICE)).await;
        assert_eq!(alice_status, StatusCode::OK, "A 可读 {uri}");
        assert!(alice_body.contains(ALICE), "A 应见自身 person: {uri}");
        assert!(!alice_body.contains(BOB), "A 不得枚举 B person: {uri}");

        let (admin_status, admin_body) = call(&pool, uri, Some(ADMIN)).await;
        assert_eq!(admin_status, StatusCode::OK, "admin 可读 {uri}");
        assert!(admin_body.contains(ALICE), "admin 应见 A: {uri}");
        assert!(admin_body.contains(BOB), "admin 应见 B: {uri}");
    }
}
