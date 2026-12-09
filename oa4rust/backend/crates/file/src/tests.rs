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
        let result: Result<Json<ActionResult<Value>>, AppError> =
            folder_list_with_folder(Extension(pool), axum::extract::Path("test".to_string())).await;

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
}
