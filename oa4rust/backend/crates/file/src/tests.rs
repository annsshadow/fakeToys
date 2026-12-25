// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::{
        complex_top, file_download, folder_create, folder_list_top, folder_list_with_folder,
        router as file_router, upload_file_record,
    };
    use axum::extract::{Extension, Json};
    use serde_json::Value;
    use shared::testing::test_pool;
    use shared::{error::AppError, response::ActionResult};

    #[test]
    fn test_action_result_success_serialization() {
        let result: ActionResult<serde_json::Value> =
            ActionResult::success(serde_json::json!({"count": 2, "data": []}));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert!(json["data"].is_object());
    }

    #[test]
    fn test_file_router_builds() {
        let pool = test_pool();
        let _ = file_router(pool);
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_folder_list_top_with_db() {
        let pool = test_pool();
        let result: Result<Json<ActionResult<Value>>, AppError> =
            folder_list_top(Extension(pool)).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_complex_top_with_db() {
        let pool = test_pool();
        let result: Result<Json<ActionResult<Value>>, AppError> =
            complex_top(Extension(pool)).await;

        assert!(result.is_ok());
    }

    // 优化二轮 52：complex_top「最新/置顶」展示原漏 `deleted_at IS NULL`，软删的
    // 文件/文件夹会出现在 top 展示里。修复后须排除软删行。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_complex_top_excludes_soft_deleted_rows() {
        let pool = test_pool();
        let c = pool.get().await.unwrap();
        // 清理 + 播种：软删行（极早 name 确保会进 top10）与未删行
        for stmt in [
            "DELETE FROM FILE_FILE WHERE id IN ('u2-cx-live','u2-cx-dead')",
            "DELETE FROM FILE_FOLDER WHERE id IN ('u2-cx-flive','u2-cx-fdead')",
        ] {
            c.execute(stmt, &[]).await.unwrap();
        }
        c.execute(
            "INSERT INTO FILE_FILE (id, name, person, reference_type, extension, length, deleted_at) \
             VALUES ('u2-cx-live','00zx-live','u2p','file','png',10,NULL), \
                    ('u2-cx-dead','00zx-dead','u2p','file','png',10,NOW())",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO FILE_FOLDER (id, name, person, superior, deleted_at) \
             VALUES ('u2-cx-flive','00zf-live','u2p',NULL,NULL), \
                    ('u2-cx-fdead','00zf-dead','u2p',NULL,NOW())",
            &[],
        )
        .await
        .unwrap();

        let result = complex_top(Extension(pool.clone())).await;
        assert!(result.is_ok());
        let j = serde_json::to_value(&result.unwrap().0).unwrap();
        let files: Vec<&str> = j["data"]["attachmentList"]
            .as_array()
            .map(|a| a.iter().filter_map(|e| e["id"].as_str()).collect())
            .unwrap_or_default();
        let folders: Vec<&str> = j["data"]["folderList"]
            .as_array()
            .map(|a| a.iter().filter_map(|e| e["id"].as_str()).collect())
            .unwrap_or_default();

        assert!(files.contains(&"u2-cx-live"), "未删文件应出现在 top 展示");
        assert!(
            !files.contains(&"u2-cx-dead"),
            "软删文件不得出现在 top 展示（修复前会泄漏）"
        );
        assert!(
            folders.contains(&"u2-cx-flive"),
            "未删文件夹应出现在 top 展示"
        );
        assert!(
            !folders.contains(&"u2-cx-fdead"),
            "软删文件夹不得出现在 top 展示（修复前会泄漏）"
        );

        // 清理
        c.execute(
            "DELETE FROM FILE_FILE WHERE id IN ('u2-cx-live','u2-cx-dead')",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "DELETE FROM FILE_FOLDER WHERE id IN ('u2-cx-flive','u2-cx-fdead')",
            &[],
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_folder_create_empty_name_returns_error() {
        let pool = Extension(test_pool());
        let body = serde_json::json!({"name": "", "superior": null});
        let result = folder_create(
            pool,
            Some(axum::extract::Extension(shared::testing::test_session(
                "folder-create-empty",
            ))),
            axum::extract::Json(body),
        )
        .await;

        assert!(result.is_err());
        match result {
            Err(AppError::BadRequest(_)) => {}
            _ => panic!("expected BadRequest error"),
        }
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_file_upload_oversized_returns_error() {
        let pool = Extension(test_pool());
        let large_data = vec![0u8; (5 * 1024 * 1024 + 1) as usize];
        let mime = "application/pdf".to_string();
        let result = upload_file_record(pool, large_data, mime, None, None, None, None, None).await;

        assert!(result.is_err());
        match result {
            Err(AppError::BadRequest(_)) => {}
            _ => panic!("expected BadRequest error"),
        }
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_file_upload_disallowed_mime_returns_error() {
        let pool = Extension(test_pool());
        let data = vec![0u8; 100];
        let result = upload_file_record(
            pool,
            data,
            "application/zip".to_string(),
            None,
            None,
            None,
            None,
            None,
        )
        .await;

        assert!(result.is_err());
        match result {
            Err(AppError::BadRequest(_)) => {}
            _ => panic!("expected BadRequest error"),
        }
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_folder_list_with_folder_with_db() {
        let pool = test_pool();
        let result: Result<Json<ActionResult<Value>>, AppError> = folder_list_with_folder(
            Extension(pool),
            Some(Extension(shared::testing::test_session("test"))),
            axum::extract::Path("test".to_string()),
        )
        .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn test_file_download_with_db() {
        let pool = test_pool();
        // O9：file_download 新增归属闸（Extension<Session>）
        let session = Extension(shared::testing::test_session("file-download-owner"));
        let result: Result<Json<ActionResult<Value>>, AppError> = file_download(
            Extension(pool),
            session,
            axum::extract::Path("test".to_string()),
        )
        .await;

        assert!(result.is_ok());
    }

    /// t16：FILE_PERMISSION 的写端（admin）与读端真库往返，以及归属门。
    ///
    /// 不标 #[ignore]：本 crate 老用例是 ignore 风格，但读端验收要求
    /// set→get 往返真的跑起来；无库时用 is_db_available 守卫跳过。
    #[tokio::test]
    async fn permission_set_get_roundtrip_and_scope_guard_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        use axum::extract::Query;
        use std::collections::HashMap;

        async fn get(
            pool: deadpool_postgres::Pool,
            person: &str,
            target_type: &str,
            target_id: &str,
        ) -> Result<Json<ActionResult<Value>>, AppError> {
            let mut params = HashMap::new();
            params.insert("targetType".to_string(), target_type.to_string());
            params.insert("targetId".to_string(), target_id.to_string());
            crate::permission_get(
                Extension(pool),
                Some(Extension(shared::testing::test_session(person))),
                Query(params),
            )
            .await
        }

        const ADMIN: &str = "t16-admin";
        const OWNER: &str = "t16-owner";
        const STRANGER: &str = "t16-stranger";
        const FOLDER: &str = "t16-folder-1";
        const FILE: &str = "t16-file-1";

        let pool = test_pool();
        let c = pool.get().await.unwrap();
        let cleanup: [&str; 6] = [
            "DELETE FROM FILE_PERMISSION WHERE target_id IN ('t16-folder-1','t16-file-1')",
            "DELETE FROM FILE_FOLDER WHERE id = 't16-folder-1'",
            "DELETE FROM FILE_FILE WHERE id = 't16-file-1'",
            "DELETE FROM auth_person_role WHERE person_id IN ('t16-admin','t16-owner','t16-stranger')",
            "DELETE FROM auth_person WHERE id IN ('t16-admin','t16-owner','t16-stranger')",
            "DELETE FROM auth_role WHERE id = 't16-role-admin'",
        ];
        for stmt in cleanup {
            c.execute(stmt, &[]).await.unwrap();
        }

        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t16-role-admin','admin',false)",
            &[],
        )
        .await
        .unwrap();
        for (pid, name) in [
            (ADMIN, "t16 admin"),
            (OWNER, "t16 owner"),
            (STRANGER, "t16 stranger"),
        ] {
            shared::testing::upsert_fixture_person(&c, pid, pid, name).await;
        }
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1,'t16-role-admin','t16-unit')",
            &[&ADMIN],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO FILE_FOLDER (id, name, person, superior) VALUES ($1,'t16-folder','t16-owner',NULL)",
            &[&FOLDER],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO FILE_FILE (id, name, person, reference_type, extension, length) VALUES ($1,'t16-file','t16-owner','file','txt',3)",
            &[&FILE],
        )
        .await
        .unwrap();

        // 写端仍收 admin 档；写进去的就是读端能拿到的。
        let written = serde_json::json!({"read": ["t16-owner"], "download": false});
        let set = crate::permission_set(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ADMIN))),
            Json(serde_json::json!({
                "targetType": "folder",
                "targetId": FOLDER,
                "permissions": written.clone(),
            })),
        )
        .await
        .expect("admin 权限写必须成功");
        let set_json = serde_json::to_value(&set.0).unwrap();
        assert_eq!(set_json["type"], "success");

        // admin 可读任意目标；目标归属人可读；无关人 403。
        for person in [ADMIN, OWNER] {
            let got = get(pool.clone(), person, "folder", FOLDER)
                .await
                .unwrap_or_else(|e| panic!("{person} 应可读：{e:?}"));
            let json = serde_json::to_value(&got.0).unwrap();
            assert_eq!(json["type"], "success");
            assert_eq!(json["data"]["permissions"], written);
            assert_eq!(json["data"]["targetType"], "folder");
            assert_eq!(json["data"]["targetId"], FOLDER);
            assert!(json["data"]["id"].is_string());
            assert!(json["data"]["updateTime"].is_string());
        }
        assert!(
            matches!(
                get(pool.clone(), STRANGER, "folder", FOLDER).await,
                Err(AppError::Forbidden)
            ),
            "非归属人非 admin 读权限必须 403"
        );

        // 未设置权限：回空结构而不是 500 / 404。
        let empty = get(pool.clone(), OWNER, "file", FILE)
            .await
            .expect("未设置权限应成功");
        let empty_json = serde_json::to_value(&empty.0).unwrap();
        assert_eq!(empty_json["type"], "success");
        assert_eq!(empty_json["data"]["permissions"], serde_json::json!({}));
        assert!(empty_json["data"]["id"].is_null());

        // 目标不存在且无归属证据：普通会话 403。
        assert!(matches!(
            get(pool.clone(), STRANGER, "folder", "t16-missing").await,
            Err(AppError::Forbidden)
        ));

        // 缺 permissions 的写不再 500：落空对象，读回也是空对象。
        let _ = crate::permission_set(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ADMIN))),
            Json(serde_json::json!({"targetType": "folder", "targetId": FOLDER})),
        )
        .await
        .expect("缺 permissions 的写必须成功");
        let after = get(pool.clone(), ADMIN, "folder", FOLDER).await.unwrap();
        let after_json = serde_json::to_value(&after.0).unwrap();
        assert_eq!(after_json["data"]["permissions"], serde_json::json!({}));

        for stmt in cleanup {
            c.execute(stmt, &[]).await.unwrap();
        }
    }

    /// t92：FILE_PERMISSION 真正生效——readers 授权读面、fail closed、ACL 读不放宽。
    #[tokio::test]
    async fn file_read_allowed_honors_readers_and_fails_closed_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        use axum::extract::Query;
        use std::collections::HashMap;

        const ADMIN: &str = "t92-admin";
        const OWNER: &str = "t92-owner";
        const READER: &str = "t92-reader";
        const STRANGER: &str = "t92-stranger";
        const FOLDER_READER: &str = "t92-folder-reader";
        const FILE: &str = "t92-file-1";
        const FILE2: &str = "t92-file-2";
        const DELETED: &str = "t92-file-deleted";
        const FOLDER: &str = "t92-folder-1";
        const FOLDER2: &str = "t92-folder-2";

        async fn set(
            pool: deadpool_postgres::Pool,
            target_type: &str,
            target_id: &str,
            permissions: serde_json::Value,
        ) {
            let r = crate::permission_set(
                Extension(pool),
                Some(Extension(shared::testing::test_session("t92-admin"))),
                Json(serde_json::json!({
                    "targetType": target_type,
                    "targetId": target_id,
                    "permissions": permissions,
                })),
            )
            .await;
            assert!(r.is_ok(), "admin 权限写必须成功: {:?}", r.err());
        }

        async fn allowed(
            pool: deadpool_postgres::Pool,
            person: &str,
            file_id: &str,
            owner: &str,
            superior: &str,
        ) -> bool {
            let session = shared::testing::test_session(person);
            crate::file_read_allowed(&pool, &session, file_id, owner, superior)
                .await
                .expect("授权判定不应报错")
        }

        let pool = test_pool();
        let c = pool.get().await.unwrap();
        let cleanup: [&str; 6] = [
            "DELETE FROM FILE_PERMISSION WHERE target_id LIKE 't92-%'",
            "DELETE FROM FILE_FOLDER WHERE id LIKE 't92-%'",
            "DELETE FROM FILE_FILE WHERE id LIKE 't92-%'",
            "DELETE FROM auth_person_role WHERE person_id LIKE 't92-%'",
            "DELETE FROM auth_person WHERE id LIKE 't92-%'",
            "DELETE FROM auth_role WHERE id = 't92-role-admin'",
        ];
        for stmt in cleanup {
            c.execute(stmt, &[]).await.unwrap();
        }
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t92-role-admin','admin',false)",
            &[],
        )
        .await
        .unwrap();
        for pid in [ADMIN, OWNER, READER, STRANGER, FOLDER_READER] {
            shared::testing::upsert_fixture_person(&c, pid, pid, pid).await;
        }
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) VALUES ($1,'t92-role-admin','t92-unit')",
            &[&ADMIN],
        )
        .await
        .unwrap();
        for (fid, sup) in [(FOLDER, None::<&str>), (FOLDER2, None)] {
            c.execute(
                "INSERT INTO FILE_FOLDER (id, name, person, superior) VALUES ($1,$2,$3,$4)",
                &[&fid, &format!("t92 folder {fid}"), &OWNER, &sup],
            )
            .await
            .unwrap();
        }
        for (file_id, sup, deleted) in [
            (FILE, FOLDER, false),
            (FILE2, FOLDER2, false),
            (DELETED, FOLDER, true),
        ] {
            c.execute(
                "INSERT INTO FILE_FILE (id, name, person, reference_type, extension, length, superior, deleted_at) VALUES ($1,$2,$3,'file','txt',3,$4, CASE WHEN $5 THEN NOW() ELSE NULL END)",
                &[&file_id, &format!("t92 {file_id}"), &OWNER, &sup, &deleted],
            )
            .await
            .unwrap();
        }

        // A：文件级 readers 放行；未授权的他人仍不可读；owner/admin 照旧。
        set(
            pool.clone(),
            "file",
            FILE,
            serde_json::json!({"readers": [READER]}),
        )
        .await;
        assert!(allowed(pool.clone(), READER, FILE, OWNER, FOLDER).await);
        assert!(!allowed(pool.clone(), STRANGER, FILE, OWNER, FOLDER).await);
        assert!(allowed(pool.clone(), ADMIN, FILE, OWNER, FOLDER).await);
        assert!(allowed(pool.clone(), OWNER, FILE, OWNER, FOLDER).await);

        // B：目录级 readers（folder target = file.superior）放行；目录不匹配不放行。
        set(
            pool.clone(),
            "folder",
            FOLDER,
            serde_json::json!({"readers": [FOLDER_READER]}),
        )
        .await;
        set(
            pool.clone(),
            "folder",
            FOLDER2,
            serde_json::json!({"readers": ["t92-folder2-reader"]}),
        )
        .await;
        assert!(allowed(pool.clone(), FOLDER_READER, FILE, OWNER, FOLDER).await);
        assert!(!allowed(pool.clone(), FOLDER_READER, FILE2, OWNER, FOLDER2).await);
        assert!(!allowed(pool.clone(), FOLDER_READER, FILE, OWNER, FOLDER2).await);

        // C：{}、空数组、非数组、非法 JSON 文本一律 fail closed，且 owner 不受影响。
        for perms in [
            serde_json::json!({}),
            serde_json::json!({"readers": []}),
            serde_json::json!({"readers": READER}),
            serde_json::json!({"readers": "t92-reader"}),
        ] {
            set(pool.clone(), "file", FILE, perms).await;
            assert!(!allowed(pool.clone(), READER, FILE, OWNER, FOLDER).await);
            assert!(allowed(pool.clone(), OWNER, FILE, OWNER, FOLDER).await);
        }
        c.execute(
            r#"UPDATE FILE_PERMISSION SET permissions = '"not-json"'::jsonb WHERE target_type = 'file' AND target_id = $1"#,
            &[&FILE],
        )
        .await
        .unwrap();
        assert!(!allowed(pool.clone(), READER, FILE, OWNER, FOLDER).await);

        // E：ACL 读不放宽给读者（readers 只获得读文件本身的能力）。
        set(
            pool.clone(),
            "file",
            FILE,
            serde_json::json!({"readers": [READER]}),
        )
        .await;
        let mut params = HashMap::new();
        params.insert("targetType".to_string(), "file".to_string());
        params.insert("targetId".to_string(), FILE.to_string());
        let acl = crate::permission_get(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(READER))),
            Query(params),
        )
        .await;
        assert!(
            matches!(acl, Err(AppError::Forbidden)),
            "读者不得读 ACL: {:?}",
            acl.err()
        );

        // D：软删文件不因授权复活（读面仍走 not found 信封）。
        set(
            pool.clone(),
            "file",
            DELETED,
            serde_json::json!({"readers": [READER]}),
        )
        .await;
        let deleted = file_download(
            Extension(pool.clone()),
            Extension(shared::testing::test_session(READER)),
            axum::extract::Path(DELETED.to_string()),
        )
        .await
        .expect("软删文件走 not found 信封");
        let deleted_json = serde_json::to_value(&deleted.0).unwrap();
        assert_eq!(deleted_json["type"], "error", "{deleted_json}");

        // 读面端到端：授权 reader 可下载；未授权者 403；owner/admin 照旧。
        let ok = file_download(
            Extension(pool.clone()),
            Extension(shared::testing::test_session(READER)),
            axum::extract::Path(FILE.to_string()),
        )
        .await
        .expect("授权 reader 应可读");
        assert_eq!(serde_json::to_value(&ok.0).unwrap()["type"], "success");
        assert!(matches!(
            file_download(
                Extension(pool.clone()),
                Extension(shared::testing::test_session(STRANGER)),
                axum::extract::Path(FILE.to_string()),
            )
            .await,
            Err(AppError::Forbidden)
        ));
        for person in [OWNER, ADMIN] {
            let r = file_download(
                Extension(pool.clone()),
                Extension(shared::testing::test_session(person)),
                axum::extract::Path(FILE.to_string()),
            )
            .await;
            assert!(r.is_ok(), "{person} 应可读");
        }

        for stmt in cleanup {
            c.execute(stmt, &[]).await.unwrap();
        }
    }

    // t219：新建文件夹的归属人必须来自会话身份，body 的 person 不再影响落库值。
    #[tokio::test]
    async fn t219_folder_create_owner_from_session_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        const ALICE: &str = "t219-alice";
        const BOB: &str = "t219-bob";
        let pool = test_pool();
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM FILE_FOLDER WHERE name LIKE 't219-%'", &[])
            .await
            .unwrap();

        // ① 会话 alice 建目录 → 库 person = alice。
        let created = folder_create(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ALICE))),
            Json(serde_json::json!({"name": "t219-alice-folder"})),
        )
        .await
        .expect("alice 建目录成功");
        let created_json = serde_json::to_value(&created.0).unwrap();
        let id = created_json["data"]["id"].as_str().unwrap().to_string();
        let person: String = c
            .query_one("SELECT person FROM FILE_FOLDER WHERE id = $1", &[&id])
            .await
            .unwrap()
            .get("person");
        assert_eq!(person, ALICE, "新建目录归属人必须是会话身份");

        // ② 会话 alice 但 body 带 person=bob → 不报错，仍落 alice。
        let spoof = folder_create(
            Extension(pool.clone()),
            Some(Extension(shared::testing::test_session(ALICE))),
            Json(serde_json::json!({"name": "t219-spoof-folder", "person": BOB})),
        )
        .await
        .expect("带 person 的建目录请求不得报错");
        let spoof_json = serde_json::to_value(&spoof.0).unwrap();
        let spoof_id = spoof_json["data"]["id"].as_str().unwrap().to_string();
        let spoof_person: String = c
            .query_one("SELECT person FROM FILE_FOLDER WHERE id = $1", &[&spoof_id])
            .await
            .unwrap()
            .get("person");
        assert_eq!(spoof_person, ALICE, "body 的 person 不得影响落库值");

        // ③ 匿名 → 401，且不得落库。
        let anon = folder_create(
            Extension(pool.clone()),
            None,
            Json(serde_json::json!({"name": "t219-anon-folder"})),
        )
        .await;
        assert!(
            matches!(anon, Err(AppError::Unauthorized)),
            "匿名建目录必须 401: {:?}",
            anon.err()
        );
        let anon_rows: i64 = c
            .query_one(
                "SELECT COUNT(*) AS n FROM FILE_FOLDER WHERE name = 't219-anon-folder'",
                &[],
            )
            .await
            .unwrap()
            .get("n");
        assert_eq!(anon_rows, 0, "匿名请求不得落库");

        c.execute("DELETE FROM FILE_FOLDER WHERE name LIKE 't219-%'", &[])
            .await
            .unwrap();
    }

    // t219：/file/folder/list/top 同名路由的生效方证据。
    // file crate 的 routes.rs 并未注册 folder_list_top；单file router 内该路径由动态段
    // /file/folder/list/{id} 命中（folder_list_with_folder，id=top）。合并进 create_app 后，
    // file_assemble_control 的静态路由与参数段并存，axum/matchit 静态段优先，
    // 因此生产生效的是 assemble 侧（带会话门 + 非 admin 只回本人），folder_list_top 是死代码。
    #[tokio::test]
    async fn t219_list_top_route_resolution_evidence() {
        if !shared::testing::is_db_available().await {
            return;
        }
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;

        // ① file::router 单独：/file/folder/list/top 命中动态段（superior = "top"）。
        let pool = test_pool();
        let c = pool.get().await.unwrap();
        c.execute(
            "DELETE FROM FILE_FOLDER WHERE id IN ('t219-list-top-static','t219-list-top-param')",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO FILE_FOLDER (id, name, person, superior) \
             VALUES ('t219-list-top-static','t219top-static','t219-alice',NULL), \
                    ('t219-list-top-param','t219top-param','t219-alice','top')",
            &[],
        )
        .await
        .unwrap();
        let app = file_router(pool.clone());
        let mut req = Request::builder()
            .uri("/file/folder/list/top")
            .body(Body::empty())
            .unwrap();
        req.extensions_mut()
            .insert(shared::testing::test_session("t219-alice"));
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        let names: Vec<String> = json["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap_or_default().to_string())
            .collect();
        assert!(
            names.iter().any(|n| n == "t219top-param"),
            "file::router 内该路径必须由 /file/folder/list/{{id}} 动态段命中: {json}"
        );
        assert!(
            !names.iter().any(|n| n == "t219top-static"),
            "file::router 内没有静态 folder_list_top 路由: {json}"
        );

        // ② axum 合并静态段与参数段：静态段优先（生产里 assemble 的静态路由生效）。
        async fn dynamic() -> &'static str {
            "dynamic"
        }
        async fn stat() -> &'static str {
            "static"
        }
        let merged = axum::Router::new()
            .route("/probe/list/{id}", axum::routing::get(dynamic))
            .merge(axum::Router::new().route("/probe/list/top", axum::routing::get(stat)));
        let resp = merged
            .oneshot(
                Request::builder()
                    .uri("/probe/list/top")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(&bytes[..], b"static", "合并后静态段必须优先于参数段");

        c.execute(
            "DELETE FROM FILE_FOLDER WHERE id IN ('t219-list-top-static','t219-list-top-param')",
            &[],
        )
        .await
        .unwrap();
    }

    // t663：/file/folder/list/{id} 旧 handler 无 Session、无 owner 过滤，绕过
    // file_assemble_control::folder_list_id 的 t116 门枚举他人子目录。
    #[tokio::test]
    async fn t663_folder_list_with_folder_session_owner_gate_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;

        const ROOT: &str = "t663-root";
        const OWNER: &str = "t663-owner@u2@P";
        const OTHER: &str = "t663-other@u2@P";
        const ADMIN: &str = "t663-admin@u2@P";
        const CANARY: &str = "t663-canary-private-folder";
        const CANARY_ID: &str = "t663-fd-owner";

        async fn call(app: &axum::Router, uri: &str, actor: Option<&str>) -> (StatusCode, String) {
            let mut req = Request::builder().uri(uri).body(Body::empty()).unwrap();
            if let Some(actor) = actor {
                req.extensions_mut()
                    .insert(shared::testing::test_session(actor));
            }
            let resp = app.clone().oneshot(req).await.unwrap();
            let status = resp.status();
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            (status, String::from_utf8_lossy(&bytes).to_string())
        }

        let pool = test_pool();
        let c = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM FILE_FOLDER WHERE id LIKE 't663-%'",
            "DELETE FROM auth_person_role WHERE person_id = 't663-admin-person'",
            "DELETE FROM auth_person WHERE id = 't663-admin-person'",
            "DELETE FROM auth_role WHERE id = 't663-role'",
        ] {
            let _ = c.execute(sql, &[]).await;
        }
        let _ = c
            .execute("DELETE FROM auth_person WHERE unique_id = $1", &[&ADMIN])
            .await;
        c.execute(
            "INSERT INTO FILE_FOLDER (id, name, person, superior) VALUES \
             ('t663-fd-root','t663-root','t663-owner@u2@P',NULL), \
             ($1,$2,$3,$4), \
             ('t663-fd-other','t663-other-folder','t663-other@u2@P','t663-root')",
            &[&CANARY_ID, &CANARY, &OWNER, &ROOT],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO auth_role (id, name, disable) VALUES ('t663-role','admin',false) \
             ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
            &[],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO auth_person (id, unique_id, name, password_hash) \
             VALUES ('t663-admin-person',$1,'t663 admin','x')",
            &[&ADMIN],
        )
        .await
        .unwrap();
        c.execute(
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
             VALUES ('t663-admin-person','t663-role','t663-unit')",
            &[],
        )
        .await
        .unwrap();

        let app = file_router(pool.clone());
        let uri = "/file/folder/list/t663-root";
        let (anon_status, anon_body) = call(&app, uri, None).await;
        assert_eq!(
            anon_status,
            StatusCode::UNAUTHORIZED,
            "匿名不得枚举子目录: {anon_body}"
        );
        assert!(
            !anon_body.contains(CANARY),
            "匿名不得读到 canary: {anon_body}"
        );

        let (b_status, b_body) = call(&app, uri, Some(OTHER)).await;
        assert_eq!(b_status, StatusCode::OK, "B 应 200 但被过滤: {b_body}");
        assert!(
            !b_body.contains(CANARY),
            "B 不得读到 A 的私有目录: {b_body}"
        );
        assert!(
            b_body.contains("t663-other-folder"),
            "B 应看到自己的目录: {b_body}"
        );

        for actor in [OWNER, ADMIN] {
            let (status, body) = call(&app, uri, Some(actor)).await;
            assert_eq!(status, StatusCode::OK, "{actor} 应 200: {body}");
            assert!(body.contains(CANARY), "{actor} 应看到 A 的目录: {body}");
        }

        for sql in [
            "DELETE FROM FILE_FOLDER WHERE id LIKE 't663-%'",
            "DELETE FROM auth_person_role WHERE person_id = 't663-admin-person'",
            "DELETE FROM auth_person WHERE id = 't663-admin-person'",
            "DELETE FROM auth_role WHERE id = 't663-role'",
        ] {
            let _ = c.execute(sql, &[]).await;
        }
        let _ = c
            .execute("DELETE FROM auth_person WHERE unique_id = $1", &[&ADMIN])
            .await;
    }
}
