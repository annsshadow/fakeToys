// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t178：注册入口的跨列碰撞拒绝与注册开关。
//!
//! RED（修前）：
//! - `register_rejects_credential_equal_to_existing_person_id`：credential 等于既有
//!   auth_person.id 时旧实现照常插入（unique_id 唯一索引拦不住），制造跨列歧义。
//! - `register_rejects_credential_colliding_across_columns`：credential 同时是
//!   A.id 与 B.unique_id 时同样插入。
//! - `register_honors_registration_switch`：PERSON_REGISTER 关闭时 POST 仍注册。

use axum::extract::Extension;

use crate::regist::{self, RegisterRequest};
use crate::reset::ResetCodeStore;

fn request(credential: &str) -> RegisterRequest {
    RegisterRequest {
        credential: credential.to_string(),
        password: format!("TestPass{}", 12345),
        name: "t178".to_string(),
        mobile: None,
        email: None,
        code: String::new(),
    }
}

#[test]
fn parse_registration_switch_accepts_only_truthy() {
    for v in ["1", "true", "TRUE", "yes", "on", "On"] {
        assert!(regist::parse_registration_switch(Some(v)), "{v}");
    }
    for v in ["0", "false", "no", "off", "", "enable", "disable"] {
        assert!(!regist::parse_registration_switch(Some(v)), "{v}");
    }
    assert!(!regist::parse_registration_switch(None));
}

#[tokio::test]
async fn register_rejects_credential_equal_to_existing_person_id() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    for sql in [
        "DELETE FROM auth_person WHERE id LIKE 't178-reg1%'",
        "DELETE FROM auth_person WHERE unique_id LIKE 't178-reg1%'",
    ] {
        client.execute(sql, &[]).await.unwrap();
    }
    client
        .execute(
            "INSERT INTO auth_person (id, unique_id, name, password_hash) \
             VALUES ('t178-reg1-owner', 't178-reg1-owner-u', 'o', 'x')",
            &[],
        )
        .await
        .unwrap();

    let store = ResetCodeStore::new();
    let code = store.issue("t178-reg1-owner").await;
    let mut req = request("t178-reg1-owner");
    req.code = code;
    let out = regist::register_with_switch(Extension(pool.clone()), Extension(store), req, true)
        .await
        .unwrap();
    let j = serde_json::to_value(&out.0).unwrap();
    assert_eq!(j["type"], "error");
    assert_eq!(j["message"], "username already exists");

    // 未插入任何持有该 unique_id 的新行。
    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM auth_person WHERE unique_id = 't178-reg1-owner'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0, "collision must not insert a new person");

    for sql in [
        "DELETE FROM auth_person WHERE id LIKE 't178-reg1%'",
        "DELETE FROM auth_person WHERE unique_id LIKE 't178-reg1%'",
    ] {
        client.execute(sql, &[]).await.unwrap();
    }
}

#[tokio::test]
async fn register_rejects_credential_colliding_across_columns() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    for sql in [
        "DELETE FROM auth_person WHERE id LIKE 't178-reg2%'",
        "DELETE FROM auth_person WHERE unique_id LIKE 't178-reg2%'",
    ] {
        client.execute(sql, &[]).await.unwrap();
    }
    // A: id='t178-reg2-a'；B: unique_id='t178-reg2-a'（撞 A 的 id）。
    client
        .execute(
            "INSERT INTO auth_person (id, unique_id, name, password_hash) \
             VALUES ('t178-reg2-a', 't178-reg2-a-u', 'a', 'x')",
            &[],
        )
        .await
        .unwrap();
    client
        .execute(
            "INSERT INTO auth_person (id, unique_id, name, password_hash) \
             VALUES ('t178-reg2-b', 't178-reg2-a', 'b', 'x')",
            &[],
        )
        .await
        .unwrap();

    let store = ResetCodeStore::new();
    let code = store.issue("t178-reg2-a").await;
    let mut req = request("t178-reg2-a");
    req.code = code;
    let out = regist::register_with_switch(Extension(pool.clone()), Extension(store), req, true)
        .await
        .unwrap();
    let j = serde_json::to_value(&out.0).unwrap();
    assert_eq!(j["type"], "error");
    assert_eq!(j["message"], "username already exists");

    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM auth_person WHERE unique_id = 't178-reg2-a'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 1, "only the pre-existing collision row may remain");

    for sql in [
        "DELETE FROM auth_person WHERE id LIKE 't178-reg2%'",
        "DELETE FROM auth_person WHERE unique_id LIKE 't178-reg2%'",
    ] {
        client.execute(sql, &[]).await.unwrap();
    }
}

#[tokio::test]
async fn register_honors_registration_switch() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.unwrap();
    client
        .execute(
            "DELETE FROM auth_person WHERE unique_id LIKE 't178-reg3%'",
            &[],
        )
        .await
        .unwrap();

    let store = ResetCodeStore::new();
    let code = store.issue("t178-reg3-new").await;
    let mut req = request("t178-reg3-new");
    req.code = code;
    let out = regist::register_with_switch(Extension(pool.clone()), Extension(store), req, false)
        .await
        .unwrap();
    let j = serde_json::to_value(&out.0).unwrap();
    assert_eq!(j["type"], "error");
    assert_eq!(j["message"], "registration is disabled");

    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM auth_person WHERE unique_id = 't178-reg3-new'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0, "disabled switch must not register");

    client
        .execute(
            "DELETE FROM auth_person WHERE unique_id LIKE 't178-reg3%'",
            &[],
        )
        .await
        .unwrap();
}
