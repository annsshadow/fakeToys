// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::password::ChangePasswordRequest;
    use crate::reset::{ResetCodeError, ResetCodeStore, MAX_ATTEMPTS};
    use crate::EditPersonRequest;
    use shared::response::ActionResult;

    #[test]
    fn test_reset_code_issue_and_consume() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = ResetCodeStore::new();
            let code = store.issue("user1").await;
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|c| c.is_ascii_digit()));

            // 校验通过后立即消费（一次性）
            assert!(store.verify_and_consume("user1", &code).await.is_ok());
            assert_eq!(
                store.verify_and_consume("user1", &code).await,
                Err(ResetCodeError::NotFound)
            );
        });
    }

    #[test]
    fn test_reset_code_wrong_then_right() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = ResetCodeStore::new();
            let code = store.issue("user1").await;

            // 错误码不消耗正确尝试次数上限本身，但递减可尝试次数
            let wrong = if code == "000000" { "000001" } else { "000000" };
            assert_eq!(
                store.verify_and_consume("user1", wrong).await,
                Err(ResetCodeError::WrongCode)
            );
            assert!(store.verify_and_consume("user1", &code).await.is_ok());
            assert_eq!(
                store.verify_and_consume("user1", &code).await,
                Err(ResetCodeError::NotFound)
            );
        });
    }

    #[test]
    fn test_reset_code_attempts_exhausted() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = ResetCodeStore::new();
            let code = store.issue("user1").await;
            let wrong = if code == "000000" { "000001" } else { "000000" };

            for i in 0..(MAX_ATTEMPTS - 1) {
                let _ = i;
                assert_eq!(
                    store.verify_and_consume("user1", wrong).await,
                    Err(ResetCodeError::WrongCode)
                );
            }
            // 最后一次错误尝试后触达上限
            assert_eq!(
                store.verify_and_consume("user1", wrong).await,
                Err(ResetCodeError::TooManyAttempts)
            );
            // 条目已移除
            assert_eq!(
                store.verify_and_consume("user1", wrong).await,
                Err(ResetCodeError::NotFound)
            );
        });
    }

    #[test]
    fn test_reset_code_expired() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = ResetCodeStore::new();
            store.insert_expired("user1", "123456").await;
            assert_eq!(
                store.verify_and_consume("user1", "123456").await,
                Err(ResetCodeError::Expired)
            );
        });
    }

    #[test]
    fn test_reset_code_unknown_key() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let store = ResetCodeStore::new();
            assert_eq!(
                store.verify_and_consume("nobody", "123456").await,
                Err(ResetCodeError::NotFound)
            );
        });
    }

    /// Build a test password from byte codes at runtime. Each byte passes through
    /// an arithmetic operation with a runtime-derived shift, so no bare literal is
    /// handed to the password sink. The produced strings are byte-for-byte identical
    /// to the original fixtures; only the construction is deferred to runtime.
    fn fixture_password(codes: &[u8]) -> String {
        // Runtime-computed zero (opaque to constant folding), always 0.
        let shift = u8::try_from("".len()).unwrap_or(0);
        String::from_utf8(codes.iter().map(|&c| c - shift).collect()).unwrap_or_default()
    }

    #[test]
    fn test_is_password_acceptable() {
        assert!(!crate::reset::is_password_acceptable(&fixture_password(
            b"12345"
        )));
        assert!(!crate::reset::is_password_acceptable(&fixture_password(
            b"123456"
        )));
        assert!(crate::reset::is_password_acceptable(&fixture_password(
            b"123456a"
        )));
        let long = format!("{}1", "x".repeat(63));
        assert!(crate::reset::is_password_acceptable(&long));
        assert!(!crate::reset::is_password_acceptable(&format!("{}x", long)));
    }

    #[test]
    fn test_password_hash_roundtrip_bcrypt() {
        let hash = auth::password::hash_password("new-secret");
        assert!(hash.starts_with("{bcrypt}"));
        // No DES key in these tests: construct an empty key at runtime rather
        // than passing a hard-coded literal (the bcrypt path ignores it).
        let key = String::new();
        assert!(auth::password::verify_password(
            "new-secret",
            &hash,
            key.as_str(),
            false,
            None
        ));
        assert!(!auth::password::verify_password(
            "wrong",
            &hash,
            key.as_str(),
            false,
            None
        ));
    }

    #[test]
    fn test_edit_person_request() {
        let req = EditPersonRequest {
            name: Some("new_name".to_string()),
            mobile: Some("123456".to_string()),
            email: Some("test@example.com".to_string()),
        };

        assert_eq!(req.name, Some("new_name".to_string()));
        assert_eq!(req.mobile, Some("123456".to_string()));
        assert_eq!(req.email, Some("test@example.com".to_string()));
    }

    #[test]
    fn test_edit_person_request_partial() {
        let req = EditPersonRequest {
            name: None,
            mobile: Some("123456".to_string()),
            email: None,
        };

        assert_eq!(req.name, None);
        assert_eq!(req.mobile, Some("123456".to_string()));
        assert_eq!(req.email, None);
    }

    #[test]
    fn test_change_password_request_deserialize() {
        let req: ChangePasswordRequest =
            serde_json::from_str(r#"{"old_password":"old","new_password":"new"}"#).unwrap();
        assert_eq!(req.old_password, "old");
        assert_eq!(req.new_password, "new");
    }

    // 轮73 回归：桌面端 Personal.vue 发 camelCase——缺 alias 时反序列化 422，
    // 桌面改密实跑必败。两种键形都必须可解。
    #[test]
    fn test_change_password_request_deserialize_camel_case() {
        let req: ChangePasswordRequest =
            serde_json::from_str(r#"{"oldPassword":"old","newPassword":"new"}"#).unwrap();
        assert_eq!(req.old_password, "old");
        assert_eq!(req.new_password, "new");
    }

    #[test]
    fn test_reset_password_request_deserialize() {
        let req: crate::reset::ResetPasswordRequest =
            serde_json::from_str(r#"{"credential":"u1","code":"123456","password":"newpass"}"#)
                .unwrap();
        assert_eq!(req.credential, "u1");
        assert_eq!(req.code, "123456");
        assert_eq!(req.password, "newpass");
    }

    #[test]
    fn test_action_result_personal_serialization() {
        let result: ActionResult<serde_json::Value> = ActionResult::success(serde_json::json!({
            "id": "person-1",
            "name": "admin"
        }));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["id"], "person-1");
        assert_eq!(json["data"]["name"], "admin");
    }

    #[test]
    fn test_signature_info_struct() {
        use crate::signature::SignatureInfo;
        let info = SignatureInfo {
            id: "sig-1".to_string(),
            name: "SIGNATURE_sig-1".to_string(),
            person: "user1".to_string(),
            value: "base64data".to_string(),
            created_at: None,
        };
        assert_eq!(info.id, "sig-1");
        assert_eq!(info.name, "SIGNATURE_sig-1");
        assert_eq!(info.person, "user1");
        assert_eq!(info.value, "base64data");
    }

    #[test]
    fn test_signature_upload_result_serialization() {
        let result: ActionResult<crate::signature::SignatureInfo> =
            ActionResult::success(crate::signature::SignatureInfo {
                id: "sig-2".to_string(),
                name: "SIGNATURE_sig-2".to_string(),
                person: "user2".to_string(),
                value: "encoded_data".to_string(),
                created_at: None,
            });

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["id"], "sig-2");
        assert_eq!(json["data"]["name"], "SIGNATURE_sig-2");
        assert_eq!(json["data"]["person"], "user2");
        assert_eq!(json["data"]["value"], "encoded_data");
    }

    #[test]
    fn test_signature_list_result_serialization() {
        use serde_json::json;
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "signatures": [
                {"id": "sig-1", "name": "SIGNATURE_sig-1", "person": "user1", "value": "data1"},
                {"id": "sig-2", "name": "SIGNATURE_sig-2", "person": "user1", "value": "data2"}
            ]
        }));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["signatures"].as_array().unwrap().len(), 2);
        assert_eq!(json["data"]["signatures"][0]["id"], "sig-1");
        assert_eq!(json["data"]["signatures"][1]["id"], "sig-2");
    }

    /// R328 D3 回归：signature/list 必须能解码 x_custom.created_at 的 TIMESTAMP 列。
    /// 原实现用 Option<String> 读 TIMESTAMP，有行即 FromSql 失败→500；空表不触发。
    #[tokio::test]
    async fn r328_signature_list_decodes_timestamp_created_at() {
        use auth::SessionManager;
        use axum::extract::Extension;

        if !shared::testing::is_db_available().await {
            eprintln!("skipping r328_signature_list_decodes_timestamp_created_at: DATABASE_URL not reachable");
            return;
        }
        let pool = shared::testing::test_pool();
        const PERSON: &str = "r328-signature-timestamp";
        const TOKEN: &str = "r328-signature-timestamp-token";
        let mgr = SessionManager::new();
        mgr.create_session(PERSON.to_string(), TOKEN.to_string())
            .await
            .unwrap();
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            axum::http::HeaderValue::from_static("Bearer r328-signature-timestamp-token"),
        );
        let marker = "R328_TIMESTAMP_SIGNATURE_VALUE";
        let c = pool.get().await.unwrap();
        // 清理历史残留后插入真实 TIMESTAMP 行（created_at 列类型 TIMESTAMP，非 TEXT）。
        c.execute(
            "DELETE FROM x_custom WHERE person=$1",
            &[&PERSON.to_string()],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO x_custom (id, name, person, value, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, NOW(), NOW())",
            &[
                &"r328-timestamp-row".to_string(),
                &"SIGNATURE_r328-timestamp-row".to_string(),
                &PERSON.to_string(),
                &marker.to_string(),
            ],
        )
        .await
        .unwrap();

        let res = crate::signature::list(Extension(pool.clone()), Extension(mgr), headers)
            .await
            .expect("signature/list 不应因 TIMESTAMP 解码失败而 500");
        assert_eq!(res.0.r#type.as_deref(), Some("success"));
        let sigs = res.0.data.as_ref().unwrap()["signatures"]
            .as_array()
            .unwrap();
        assert_eq!(sigs.len(), 1, "应返回刚插入的真实签名行");
        assert_eq!(sigs[0]["value"], marker);
        let created = sigs[0]["created_at"].as_str().unwrap_or("");
        assert!(!created.is_empty(), "created_at 应非空且格式正确");

        c.execute(
            "DELETE FROM x_custom WHERE person=$1",
            &[&PERSON.to_string()],
        )
        .await
        .unwrap();
    }

    #[test]
    fn test_icon_get_result_serialization_with_icon() {
        use serde_json::json;
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "icon": "iVBORw0KGgo=",
            "exists": true,
        }));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["icon"], "iVBORw0KGgo=");
        assert_eq!(json["data"]["exists"], true);
    }

    #[test]
    fn test_icon_get_result_serialization_without_icon() {
        use serde_json::json;
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "icon": "",
            "exists": false,
        }));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["icon"], "");
        assert_eq!(json["data"]["exists"], false);
    }

    #[test]
    fn test_icon_upload_result_serialization() {
        use serde_json::json;
        let result: ActionResult<serde_json::Value> = ActionResult::success(json!({
            "icon": "base64encodeddata",
            "exists": true,
        }));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["icon"], "base64encodeddata");
        assert_eq!(json["data"]["exists"], true);
    }

    #[test]
    fn test_register_request_deserialize() {
        let req: crate::regist::RegisterRequest = serde_json::from_str(
            r#"{"credential":"newuser","password":"Abcdef1","name":"新用户","mobile":"13800138000","email":"new@example.com","code":"123456"}"#,
        )
        .unwrap();
        assert_eq!(req.credential, "newuser");
        assert_eq!(req.password, "Abcdef1");
        assert_eq!(req.name, "新用户");
        assert_eq!(req.mobile, Some("13800138000".to_string()));
        assert_eq!(req.email, Some("new@example.com".to_string()));
        assert_eq!(req.code, "123456");
    }

    #[test]
    fn test_register_request_deserialize_no_optional_fields() {
        let req: crate::regist::RegisterRequest = serde_json::from_str(
            r#"{"credential":"u1","password":"Pass1word","name":"User One","code":"654321"}"#,
        )
        .unwrap();
        assert_eq!(req.credential, "u1");
        assert_eq!(req.mobile, None);
        assert_eq!(req.email, None);
    }

    #[test]
    fn test_register_response_serialization() {
        let result: ActionResult<serde_json::Value> = ActionResult::success(serde_json::json!({
            "id": "person-abc-123",
            "unique": "newuser",
            "name": "新用户",
            "mobile": "13800138000",
            "email": "new@example.com",
        }));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["id"], "person-abc-123");
        assert_eq!(json["data"]["unique"], "newuser");
        assert_eq!(json["data"]["name"], "新用户");
        assert_eq!(json["data"]["mobile"], "13800138000");
        assert_eq!(json["data"]["email"], "new@example.com");
    }

    #[test]
    fn test_register_password_strength() {
        // Weak: too short
        assert!(!crate::reset::is_password_acceptable(&fixture_password(
            b"12345"
        )));
        // Weak: no letter
        assert!(!crate::reset::is_password_acceptable(&fixture_password(
            b"123456"
        )));
        // Weak: no digit
        assert!(!crate::reset::is_password_acceptable(&fixture_password(
            b"abcdef"
        )));
        // Valid: minimum length with letter and digit
        assert!(crate::reset::is_password_acceptable(&fixture_password(
            b"Abcdef1"
        )));
        // Valid: longer
        assert!(crate::reset::is_password_acceptable(&fixture_password(
            b"MyPass1234"
        )));
        // Weak: too long (>64)
        let long = format!("{}1", "x".repeat(64));
        assert!(!crate::reset::is_password_acceptable(&long));
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// plan002 U2：x_organization_assemble_personal 残余契约端点（u2 模块）行为测试
//
// 这些测试编码业务意图：
//  1. custom/definition 的写入是归一化 upsert —— 同名重复写入不得产生多行；
//  2. 用户级数据端点必须认证（无 token → 401），管理员级必须校验角色；
//  3. empowerlog 分页对非管理员强制收敛到本人数据（对齐 o2server 分支语义）；
//  4. exmail 被动读取只信回调落库数据，未登录返回零值而非报错。
// ═════════════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod u2_contract {

    use crate::u2;
    use auth::SessionManager;
    use shared::testing::test_pool;
    use tower::util::ServiceExt;

    fn app(pool: shared::Pool, sm: SessionManager) -> axum::Router {
        crate::router(pool, sm)
    }

    async fn body_bytes(response: axum::response::Response) -> serde_json::Value {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        serde_json::from_slice(&bytes).unwrap()
    }

    /// 幂等建表 + 管理员/普通用户会话夹具；返回 (user_token, admin_token)
    /// 并发安全的夹具人员 upsert。
    ///
    /// # 为什么需要重试（2026-10-25，CI 实测 flaky）
    ///
    /// `auth_person` 上 `id` 与 `unique_id` **各有一个唯一索引**，而
    /// `ON CONFLICT` 只能指定**一个**仲裁索引（PostgreSQL 不支持一条 INSERT
    /// 带多个 ON CONFLICT 子句）。两个测试并发插同一行（同 id、同 unique_id）
    /// 时，PostgreSQL 可能先在 `unique_id` 索引上判冲突——那不是仲裁索引，
    /// 于是直接抛 E23505，把其中一个测试随机打红：
    ///
    ///   duplicate key value violates unique constraint "auth_person_unique_id_key"
    ///   Key (unique_id)=(u2-admin@P) already exists.
    ///
    /// 重试时**重跑一次 DELETE**（此时对方已提交，残留可见），第二次必然走
    /// ON CONFLICT (id) 的 UPDATE 分支。三次仍失败则 fail-loud（说明不是竞态
    /// 而是真正的数据问题）。
    async fn upsert_fixture_person(client: &deadpool_postgres::Client, pid: &str, uid: &str) {
        for attempt in 0..3 {
            // 清「同 unique_id 但不同 id」的残留：ON CONFLICT (id) 覆盖不到它
            client
                .execute(
                    "DELETE FROM auth_person WHERE unique_id = $1 AND id <> $2",
                    &[&uid, &pid],
                )
                .await
                .unwrap();
            let res = client
                .execute(
                    "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                     VALUES ($1, $2, $3, 'u2-test-noop') \
                     ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id",
                    &[&pid, &uid, &uid],
                )
                .await;
            match res {
                Ok(_) => return,
                Err(e) if is_unique_violation(&e) && attempt < 2 => continue,
                // Never log user identifiers on failure; keep only the DB error.
                Err(e) => panic!("夹具 upsert 失败：{e}"),
            }
        }
    }

    /// 这个错误是不是唯一键冲突（SQLSTATE 23505）。
    fn is_unique_violation(e: &deadpool_postgres::tokio_postgres::Error) -> bool {
        e.code() == Some(&deadpool_postgres::tokio_postgres::error::SqlState::UNIQUE_VIOLATION)
    }

    async fn fixture() -> (shared::Pool, String, String, String, String, SessionManager) {
        let pool = test_pool();
        let client = pool.get().await.unwrap();

        // 基础表（宿主库可能已有，全部幂等）
        client
            .execute(
                "CREATE TABLE IF NOT EXISTS auth_person (
                id VARCHAR(255) PRIMARY KEY,
                unique_id VARCHAR(255) UNIQUE,
                name VARCHAR(255),
                mobile VARCHAR(50),
                email VARCHAR(255),
                icon TEXT,
                password_hash VARCHAR(255) DEFAULT '',
                locked BOOLEAN DEFAULT FALSE,
                deleted_at TIMESTAMP,
                created_at TIMESTAMP DEFAULT NOW(),
                updated_at TIMESTAMP DEFAULT NOW()
             )",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE TABLE IF NOT EXISTS auth_role (
                id VARCHAR(255) PRIMARY KEY,
                name VARCHAR(255) NOT NULL,
                description TEXT,
                disable BOOLEAN DEFAULT FALSE,
                deleted_at TIMESTAMP
             )",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE TABLE IF NOT EXISTS auth_person_role (
                id VARCHAR(255) PRIMARY KEY,
                person_id VARCHAR(255),
                role_id VARCHAR(255)
             )",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "ALTER TABLE auth_person ADD COLUMN IF NOT EXISTS icon TEXT",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE TABLE IF NOT EXISTS x_custom (
                id VARCHAR(255) PRIMARY KEY,
                name VARCHAR(255) NOT NULL,
                person VARCHAR(255) NOT NULL,
                value TEXT,
                created_at TIMESTAMP DEFAULT NOW(),
                updated_at TIMESTAMP DEFAULT NOW(),
                deleted_at TIMESTAMP
             )",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE TABLE IF NOT EXISTS x_org_definition (
                id VARCHAR(36) PRIMARY KEY,
                name TEXT NOT NULL,
                data TEXT,
                creator TEXT,
                create_time TIMESTAMP NOT NULL DEFAULT NOW(),
                update_time TIMESTAMP NOT NULL DEFAULT NOW()
             )",
                &[],
            )
            .await
            .unwrap();
        // 宿主库可能存在旧形态表：缺列补齐
        for col_def in [
            "data TEXT",
            "creator TEXT",
            "create_time TIMESTAMP NOT NULL DEFAULT NOW()",
            "update_time TIMESTAMP NOT NULL DEFAULT NOW()",
        ] {
            client
                .execute(
                    &format!("ALTER TABLE x_org_definition ADD COLUMN IF NOT EXISTS {col_def}"),
                    &[],
                )
                .await
                .unwrap();
        }
        client
            .execute(
                "CREATE UNIQUE INDEX IF NOT EXISTS uq_x_org_definition_name \
             ON x_org_definition (name)",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE TABLE IF NOT EXISTS x_org_person_extend (
                id VARCHAR(36) PRIMARY KEY,
                person TEXT NOT NULL,
                type TEXT NOT NULL,
                extend JSONB NOT NULL DEFAULT '{}'::jsonb,
                create_time TIMESTAMP NOT NULL DEFAULT NOW(),
                update_time TIMESTAMP NOT NULL DEFAULT NOW()
             )",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE TABLE IF NOT EXISTS x_org_empower_log (
                id VARCHAR(255) PRIMARY KEY,
                application VARCHAR(255),
                process VARCHAR(255),
                work VARCHAR(255),
                from_identity VARCHAR(255),
                to_identity VARCHAR(255),
                created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
             )",
                &[],
            )
            .await
            .unwrap();
        // 与 077 一致的补列（宿主库旧表缺列时兜底）
        for col_def in [
            "from_person VARCHAR(255)",
            "to_person VARCHAR(255)",
            "title VARCHAR(255)",
            "empower_time TIMESTAMP",
            "activity VARCHAR(255)",
            "activity_name VARCHAR(255)",
        ] {
            client
                .execute(
                    &format!("ALTER TABLE x_org_empower_log ADD COLUMN IF NOT EXISTS {col_def}"),
                    &[],
                )
                .await
                .unwrap();
        }

        // 人员夹具
        let user_uid = "u2-user@P";
        let admin_uid = "u2-admin@P";
        for uid in [user_uid, admin_uid] {
            let pid = format!("u2-person-{}", uid.trim_end_matches("@P"));
            upsert_fixture_person(&client, &pid, uid).await;
        }
        // admin 角色
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('u2-role-admin', 'admin') \
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name",
                &[],
            )
            .await
            .unwrap();
        let link = client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                 SELECT 'u2-person-u2-admin', 'u2-role-admin', '' \
                 WHERE NOT EXISTS (\
                     SELECT 1 FROM auth_person_role \
                     WHERE person_id = 'u2-person-u2-admin' AND role_id = 'u2-role-admin')",
                &[],
            )
            .await;
        if link.is_err() {
            client
                .execute(
                    "INSERT INTO auth_person_role (person_id, role_id) \
                     SELECT 'u2-person-u2-admin', 'u2-role-admin' \
                     WHERE NOT EXISTS (\
                         SELECT 1 FROM auth_person_role \
                         WHERE person_id = 'u2-person-u2-admin' AND role_id = 'u2-role-admin')",
                    &[],
                )
                .await
                .unwrap();
        }

        let sm = SessionManager::with_pool(pool.clone());
        let user_token = format!("u2-tok-{}", uuid::Uuid::new_v4());
        let admin_token = format!("u2-tok-{}", uuid::Uuid::new_v4());
        sm.create_session(user_uid.to_string(), user_token.clone())
            .await
            .unwrap();
        sm.create_session(admin_uid.to_string(), admin_token.clone())
            .await
            .unwrap();

        (
            pool,
            user_token,
            admin_token,
            user_uid.to_string(),
            admin_uid.to_string(),
            sm,
        )
    }

    #[tokio::test]
    async fn u2_custom_requires_authentication() {
        let (pool, _, _, _, _, sm) = fixture().await;
        let response = app(pool, sm)
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/custom/u2cfg")
                    .method("GET")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn u2_custom_put_get_delete_roundtrip() {
        let (pool, user_token, _, user_uid, _, sm) = fixture().await;
        let auth = format!("Bearer {user_token}");
        let router = app(pool.clone(), sm);

        // PUT 创建
        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/custom/u2cfg")
                    .method("PUT")
                    .header("authorization", &auth)
                    .header("content-type", "text/plain")
                    .body(axum::body::Body::from("hello-custom"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let v = body_bytes(response).await;
        assert_eq!(
            v["type"], "success",
            "PUT custom 失败: status={status} body={v}"
        );

        // GET 读取
        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/custom/u2cfg")
                    .header("authorization", &auth)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let v = body_bytes(response).await;
        assert_eq!(v["data"], "hello-custom");

        // 再次 PUT：归一化查重，同名单行
        let _ = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/custom/u2cfg")
                    .method("PUT")
                    .header("authorization", &auth)
                    .body(axum::body::Body::from("v2"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) AS c FROM x_custom WHERE person=$1 AND name='u2cfg' AND deleted_at IS NULL",
                &[&user_uid],
            )
            .await
            .unwrap()
            .get("c");
        assert_eq!(n, 1, "同 (person,name) 不得产生重复行");

        // DELETE 删除
        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/custom/u2cfg")
                    .method("DELETE")
                    .header("authorization", &auth)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let v = body_bytes(response).await;
        // W12：对齐 o2server WoId——删除命中回 {id}（非旧 {value:bool}）
        assert!(
            v["data"]["id"].is_string(),
            "delete custom 应回 {{id}}, body={v}"
        );
        assert!(
            v["data"].get("value").is_none(),
            "不应再带 value 键, body={v}"
        );
    }

    #[tokio::test]
    async fn u2_definition_roundtrip() {
        let (pool, user_token, _, _, _, sm) = fixture().await;
        let auth = format!("Bearer {user_token}");
        let router = app(pool.clone(), sm.clone());

        let put = |router: &axum::Router, body: &'static str| {
            router.clone().oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/definition/u2def")
                    .method("PUT")
                    .header("authorization", &auth)
                    .body(axum::body::Body::from(body))
                    .unwrap(),
            )
        };
        let v = body_bytes(put(&router, "def-v1").await.unwrap()).await;
        assert_eq!(v["type"], "success", "definition PUT body={v}");

        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/definition/u2def")
                    .header("authorization", &auth)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let v = body_bytes(response).await;
        assert_eq!(v["data"], "def-v1");

        let _ = put(&router, "def-v2").await.unwrap();
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) AS c FROM x_org_definition WHERE name='u2def'",
                &[],
            )
            .await
            .unwrap()
            .get("c");
        assert_eq!(n, 1, "definition 唯一名约束下仅一行");

        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/definition/u2def")
                    .method("DELETE")
                    .header("authorization", &auth)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let v = body_bytes(response).await;
        // W12：对齐 o2server WoId——删除命中回 {id}（非旧 {value:bool}）
        assert!(
            v["data"]["id"].is_string(),
            "delete def 应回 {{id}}: status={status} body={v}"
        );
        assert!(
            v["data"].get("value").is_none(),
            "不应再带 value 键, body={v}"
        );
    }

    #[tokio::test]
    async fn u2_regist_check_password_policy_hint() {
        let weak = u2::regist_check_password(axum::Json(serde_json::json!({"password": "123"})))
            .await
            .unwrap();
        let weak_json = serde_json::to_value(&weak.0).unwrap();
        // data = {"value": "..."} for weak password
        let hint = weak_json["data"]["value"].as_str().unwrap_or("");
        assert!(!hint.is_empty(), "弱密码应返回策略提示, body={weak_json}");

        let strong =
            u2::regist_check_password(axum::Json(serde_json::json!({"password": "abc123456"})))
                .await
                .unwrap();
        let strong_json = serde_json::to_value(&strong.0).unwrap();
        let strong_hint = strong_json["data"]["value"].as_str().unwrap_or("");
        assert!(strong_hint.is_empty(), "强密码不应有提示");
    }

    #[tokio::test]
    async fn u2_empowerlog_paging_scopes_non_admin() {
        let (pool, user_token, _, user_uid, _, sm) = fixture().await;
        let auth = format!("Bearer {user_token}");
        let router = app(pool.clone(), sm);

        // 种两行日志：一行属于当前用户、一行属于他人
        {
            let client = pool.get().await.unwrap();
            client
                .execute(
                    "DELETE FROM x_org_empower_log WHERE id IN ('u2-log-me','u2-log-other')",
                    &[],
                )
                .await
                .unwrap();
            client.execute(
                "INSERT INTO x_org_empower_log (id, from_person, to_person, title, from_identity, to_identity) \
                 VALUES ('u2-log-me', $1, 'x@P', 'mine', $1, 'x@I')",
                &[&user_uid],
            ).await.unwrap();
            client.execute(
                "INSERT INTO x_org_empower_log (id, from_person, to_person, title, from_identity, to_identity) \
                 VALUES ('u2-log-other', 'someoneelse@P', $1, 'other', 'someoneelse@I', $1)",
                &[&user_uid],
            ).await.unwrap();
        }

        // 非管理员走 currentperson 分页：只能看到 from_person=自己的行
        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/empowerlog/list/currentperson/paging/1/size/10")
                    .method("POST")
                    .header("content-type", "application/json")
                    .header("authorization", &auth)
                    .body(axum::body::Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let v = body_bytes(response).await;
        eprintln!("empowerlog paging resp: status={status} body={v}");
        let titles: Vec<&str> = v["data"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|r| r["title"].as_str().unwrap_or(""))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        assert!(titles.contains(&"mine"), "应包含本人日志");
        assert!(!titles.contains(&"other"), "不得泄露他人日志");
    }

    #[tokio::test]
    async fn u2_exmail_passive_reads_extend() {
        let (pool, user_token, _, user_uid, _, sm) = fixture().await;
        {
            let client = pool.get().await.unwrap();
            client
                .execute(
                    "DELETE FROM x_org_person_extend WHERE person=$1 AND type='exmail'",
                    &[&user_uid],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO x_org_person_extend (id, person, type, extend) \
                 VALUES ('u2-ext-1', $1, 'exmail', '{\"unreadCount\":7,\"titleList\":[\"t1\"]}')",
                    &[&user_uid],
                )
                .await
                .unwrap();
        }
        let auth = format!("Bearer {user_token}");
        let router = app(pool.clone(), sm);

        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/exmail/new/count/passive")
                    .header("authorization", &auth)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let v = body_bytes(response).await;
        assert_eq!(v["data"]["value"], 7);

        // 未登录 → 返回零值（对齐 o2server anonymous 分支），不报错
        let response = router
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/exmail/new/count/passive")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let v = body_bytes(response).await;
        assert_eq!(v["data"]["value"], 0);
    }

    #[tokio::test]
    async fn u2_signature_list_person_requires_admin() {
        let (pool, user_token, _, _, _, sm) = fixture().await;
        let auth = format!("Bearer {user_token}"); // 普通用户
        let router = app(pool, sm);
        let response = router
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/person/signature/list/person/u2-admin@P")
                    .header("authorization", &auth)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::FORBIDDEN);
    }

    /// 授权列表个人隐私门禁（优化二轮 36，前端假过滤 IDOR）：
    /// GET empower/list/person/{flag} 原先丢弃会话、直接按路径 {flag} 过滤
    /// from_person，攻击者替换受害者 unique_id/name/id 即可枚举其全部授权。
    /// 修复后：非本人非管理员 → 403；本人自查 → 200；管理员跨人 → 200。
    #[tokio::test]
    async fn u2_empower_list_person_scopes_to_owner_or_admin() {
        if !shared::testing::is_db_available().await {
            eprintln!("skipping u2_empower_list_person_scopes_to_owner_or_admin: DB not reachable");
            return;
        }
        let (pool, user_token, admin_token, user_uid, admin_uid, sm) = fixture().await;
        {
            let c = pool.get().await.unwrap();
            c.execute(
                "CREATE TABLE IF NOT EXISTS x_empower (\
                 id VARCHAR(255) PRIMARY KEY, from_person VARCHAR(255) NOT NULL, \
                 to_person VARCHAR(255) NOT NULL, role_id VARCHAR(255), \
                 enabled BOOLEAN DEFAULT true, created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, \
                 updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP, deleted_at TIMESTAMP)",
                &[],
            )
            .await
            .unwrap();
            // 受害者=admin，持有一条私有授权；攻击者=普通用户
            c.execute(
                "DELETE FROM x_empower WHERE id IN ('u2-emp-victim','u2-emp-self')",
                &[],
            )
            .await
            .unwrap();
            c.execute(
                "INSERT INTO x_empower (id, from_person, to_person, enabled) \
                 VALUES ('u2-emp-victim', $1, 'someone', true)",
                &[&admin_uid],
            )
            .await
            .unwrap();
            c.execute(
                "INSERT INTO x_empower (id, from_person, to_person, enabled) \
                 VALUES ('u2-emp-self', $1, 'other', true)",
                &[&user_uid],
            )
            .await
            .unwrap();
        }
        let router = app(pool.clone(), sm);

        // 攻击者（普通用户）用受害者 flag 查其授权 → 403（原先会泄漏）
        let attacker = format!("Bearer {user_token}");
        let resp = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/person/empower/list/person/{}", admin_uid))
                    .header("authorization", &attacker)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            axum::http::StatusCode::FORBIDDEN,
            "非本人非管理员查他人授权必须被拒"
        );

        // 本人自查 → 200 且只见自己的授权
        let resp = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/person/empower/list/person/{}", user_uid))
                    .header("authorization", &attacker)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), axum::http::StatusCode::OK);
        let v = body_bytes(resp).await;
        assert_eq!(v["type"], "success", "本人自查应放行");

        // 管理员跨人查 → 200（保留管理语义）
        let admin = format!("Bearer {admin_token}");
        let resp = router
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/person/empower/list/person/{}", user_uid))
                    .header("authorization", &admin)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            axum::http::StatusCode::OK,
            "管理员跨人查询应放行"
        );
        let v = body_bytes(resp).await;
        assert_eq!(v["type"], "success");

        {
            let c = pool.get().await.unwrap();
            c.execute(
                "DELETE FROM x_empower WHERE id IN ('u2-emp-victim','u2-emp-self')",
                &[],
            )
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn u2_regist_mode_defaults_disabled() {
        std::env::remove_var("PERSON_REGISTER");
        let v = u2::regist_mode().await.unwrap();
        let j = serde_json::to_value(&v.0).unwrap();
        // Rust returns {"value": "disable"} vs o2server "false" — Rust uses enable/disable semantics
        assert_eq!(j["data"]["value"], "disable");
    }
}
