// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// ════════════ plan002 U2：file 模块端点全量闭合回归测试 ════════════
// 覆盖：系统参数读/写真实现（读信封 + UPSERT 语义）、BlobStorage 上传 fail-loud（db 占位 → 501 非假成功）、
// blob key 规范化、输入校验先于 DB、各族路由可达性、既有路由回归保护。
#[cfg(test)]
mod u2_tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use shared::session::Session;
    use shared::storage::{DbBlobStorage, FsBlobStorage};
    use tower::ServiceExt;

    fn test_session() -> Session {
        Session {
            token: "u2-test-token".to_string(),
            person_unique: "tester@u2@P".to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
        }
    }

    async fn respond_inner(
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Body,
        auth: bool,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder().uri(uri).method(method);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        if auth {
            builder = builder.extension(test_session());
        }
        let response = crate::router(shared::testing::mock_pool())
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
        };
        (status, json)
    }

    async fn respond(
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> (StatusCode, serde_json::Value) {
        respond_inner(method, uri, headers, body, false).await
    }

    async fn respond_auth(
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> (StatusCode, serde_json::Value) {
        respond_inner(method, uri, headers, body, true).await
    }

    async fn respond_as(
        pool: deadpool_postgres::Pool,
        session: Option<Session>,
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Body,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder().uri(uri).method(method);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        if let Some(session) = session {
            builder = builder.extension(session);
        }
        let response = crate::router(pool)
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
        };
        (status, json)
    }

    fn session_of(person: &str) -> Session {
        Session {
            token: "t227-token".to_string(),
            person_unique: person.to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
        }
    }

    // upload/with/url 已从「把 URL 字符串当内容入库」的假实现改为真拉取
    // （shared::netguard SSRF 防护）。契约：缺 url 400；私网目标在发起请求前被拒 400。
    #[tokio::test]
    async fn u2_upload_with_url_requires_url() {
        let (status, _) = respond_auth(
            "POST",
            "/file/assemble/control/file/upload/with/url",
            JSON,
            Body::from("{}"),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn u2_upload_with_url_rejects_private_target() {
        let (status, _) = respond_auth(
            "POST",
            "/file/assemble/control/file/upload/with/url",
            JSON,
            Body::from(r#"{"url":"http://169.254.169.254/latest/meta-data"}"#),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    fn multipart_body(filename: &str) -> Body {
        Body::from(format!(
            "--xboundary\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n\
             Content-Type: text/plain\r\n\r\nhello\r\n--xboundary--\r\n"
        ))
    }

    const MP: &[(&str, &str)] = &[("content-type", "multipart/form-data; boundary=xboundary")];
    const JSON: &[(&str, &str)] = &[("content-type", "application/json")];

    // ── 1. 系统参数读/写真实现（x_system_config，094 建表）────────────────────
    // 原 fail-loud 501 契约随真实消费转向退役：桌面 Settings 页与 configApi.systemConfig
    // （/config/system）均指向本能力。读 = 未删行全量 legacy_success 信封；
    // 写 = POST /config {"configs":[…]} 按 name UPSERT，value 统一落 TEXT。

    #[tokio::test]
    async fn u2_system_config_read_returns_legacy_success_envelope() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute(
                "INSERT INTO x_system_config (id, name, value, category, create_time) VALUES ($1, $2, $3, $4, NOW())",
                &[&"u2-cfg-read-test", &"u2.read.key", &"v1", &"u2test"],
            )
            .await
            .unwrap();
        for path in ["/config/system/config", "/config/system"] {
            let response = crate::router(pool.clone())
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .method("GET")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                StatusCode::UNAUTHORIZED,
                "t397: 匿名读系统参数必须 401: {path}"
            );
            let response = crate::router(pool.clone())
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .method("GET")
                        .extension(shared::testing::test_session("person-admin"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                StatusCode::OK,
                "read must be real: {path}"
            );
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(json["type"], "success");
            let items = json["data"].as_array().expect("data is array");
            assert!(
                items.iter().any(|it| it["name"] == "u2.read.key"),
                "seeded row must be returned via {path}"
            );
        }
        client
            .execute(
                "DELETE FROM x_system_config WHERE id = $1",
                &[&"u2-cfg-read-test"],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn u2_system_config_save_upserts_by_name() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        // 第五十六批：/config 收 admin 门后，注入专用 admin 会话（不改共享 test_session，
        // 避免把 "tester@u2@P" 变成 admin 污染其他用例）。
        let admin = "b56-cfg-admin@u2@P";
        client
            .execute(
                "INSERT INTO auth_role (id, name, disable) VALUES ('b56-cfg-role','admin',false) \
                 ON CONFLICT (id) DO NOTHING",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM auth_person WHERE id = 'b56-cfg-person' OR unique_id = $1",
                &[&admin],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ('b56-cfg-person',$1,'b56 cfg admin','x')",
                &[&admin],
            )
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM auth_person_role WHERE person_id = 'b56-cfg-person'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                 VALUES ('b56-cfg-person','b56-cfg-role','b56-unit')",
                &[],
            )
            .await
            .unwrap();
        let admin_sess = Session {
            token: "b56-cfg-token".to_string(),
            person_unique: admin.to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
        };
        // 空/坏请求 fail-loud：缺 content-type 是客户端错误，绝不静默 success
        let (status, _) = respond("POST", "/config", &[], Body::empty()).await;
        assert!(
            (400..500).contains(&status.as_u16()),
            "empty body must be client-error, got {status}"
        );
        let response = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .uri("/config")
                    .method("POST")
                    .header("content-type", "application/json")
                    .extension(admin_sess.clone())
                    .body(Body::from(
                        r#"{"configs":[{"name":"u2.save.key","value":"a","category":"u2test"},{"name":"u2.save.num","value":8}]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "save must be real");
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["saved"], 2, "two rows saved");
        // UPSERT 语义：同名二写不新增行，值被覆盖；数字 value 统一落 TEXT
        let response = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .uri("/config")
                    .method("POST")
                    .header("content-type", "application/json")
                    .extension(admin_sess.clone())
                    .body(Body::from(
                        r#"{"configs":[{"name":"u2.save.key","value":"b","category":"u2test"}]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let row = client
            .query_one(
                "SELECT COUNT(*)::BIGINT, MAX(value) FROM x_system_config WHERE name = $1",
                &[&"u2.save.key"],
            )
            .await
            .unwrap();
        let (n, v): (i64, Option<String>) = (row.get(0), row.get(1));
        assert_eq!(n, 1, "same-name save must upsert, not duplicate");
        assert_eq!(v.as_deref(), Some("b"), "second save wins");
        let num = client
            .query_one(
                "SELECT value FROM x_system_config WHERE name = $1",
                &[&"u2.save.num"],
            )
            .await
            .unwrap();
        let nv: String = num.get(0);
        assert_eq!(nv, "8", "numeric value lands as TEXT");
    }

    // t41/F4：通用 /config 端点不得绕过带审计的 kill switch 专用端点。
    // 绕过写必须先被 admin 门通过、再由受保护键守卫拒绝（400），且 DB 值与审计都不变。
    #[tokio::test]
    async fn u2_system_config_save_rejects_automation_global_switch_bypass() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let admin = "t41-cfg-admin@u2@P";
        client
            .execute(
                "INSERT INTO auth_role (id, name, disable) VALUES ('t41-cfg-role','admin',false)                  ON CONFLICT (id) DO NOTHING",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM auth_person WHERE id = 't41cfg' OR unique_id = $1",
                &[&admin],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash)                  VALUES ('t41cfg',$1,'t41 cfg admin','x')",
                &[&admin],
            )
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM auth_person_role WHERE person_id = 't41cfg'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id)                  VALUES ('t41cfg','t41-cfg-role','t41-unit')",
                &[],
            )
            .await
            .unwrap();
        let admin_sess = Session {
            token: "t41-cfg-token".to_string(),
            person_unique: admin.to_string(),
            created_at: chrono::Utc::now().naive_utc(),
            expires_at: (chrono::Utc::now() + chrono::Duration::hours(1)).naive_utc(),
        };
        // 受保护键由自动化模块按需落库，干净库上并不预置；用例自备该行（值 true），
        // 否则 query_one 会因 0 行报 RowCount，测不到守卫本身。
        client
            .execute(
                "INSERT INTO x_system_config (id, name, value, category, creator, create_time, update_time)                  VALUES ('automation.global_enabled', 'automation.global_enabled', 'true', 'automation', 't41-test', NOW(), NOW())                  ON CONFLICT (id) DO UPDATE SET value = 'true', update_time = NOW(), deleted_at = NULL",
                &[],
            )
            .await
            .unwrap();
        // 记录翻转前的值（受保护键当前应为 true）
        let before: String = client
            .query_one(
                "SELECT value FROM x_system_config WHERE id = 'automation.global_enabled'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        let response = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .uri("/config")
                    .method("POST")
                    .header("content-type", "application/json")
                    .extension(admin_sess.clone())
                    .body(Body::from(
                        r#"{"configs":[{"name":"automation.global_enabled","value":"false","category":"automation"}]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::BAD_REQUEST,
            "通用配置端点必须拒绝改写受保护键"
        );
        let after: String = client
            .query_one(
                "SELECT value FROM x_system_config WHERE id = 'automation.global_enabled'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(after, before, "绕过写不得改变开关值");
        let audit: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_cms_log WHERE operation_type = 'automation.global_switch' AND person_id LIKE 't41-cfg%'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(audit, 0, "绕过写不得产生审计行");
        client
            .execute(
                "DELETE FROM auth_person WHERE id = 't41cfg' OR unique_id = $1",
                &[&admin],
            )
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM auth_person_role WHERE person_id = 't41cfg'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM auth_role WHERE id = 't41-cfg-role'", &[])
            .await
            .unwrap();
    }

    // zip 打包已真实现（承 folder2_batch_download / folder2_id_download）：
    // 批量版无会话时必须 fail loud 401；文件夹版对不存在的文件夹 404。
    #[tokio::test]
    async fn u2_zip_download_batch_requires_session() {
        let (status, _) = respond("GET", "/folder2/batch/download", &[], Body::empty()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn u2_zip_download_folder_missing_is_404() {
        if !shared::testing::is_db_available().await {
            // 需要 live DB 区分「handler 404 信封」与「mock_pool 500」。
            return;
        }
        let pool = shared::testing::test_pool();
        // t352：/folder2/{id}/download 收 Session+属主门；缺失目录在认证后仍须 404。
        let response = crate::router(pool)
            .layer(axum::extract::Extension(test_session()))
            .oneshot(
                axum::http::Request::builder()
                    .uri("/folder2/f-1/download")
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        assert_eq!(
            json["type"], "error",
            "handler 404 must carry error envelope"
        );
    }

    // ── zip 打包真实现：happy path 必须产出可解压的有效 zip ─────────────────

    #[tokio::test]
    async fn u2_zip_folder_download_packs_files_into_valid_zip() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let folder_id = format!("u2zipfolder-{}", uuid::Uuid::new_v4());
        let file_id = format!("u2zipfile-{}", uuid::Uuid::new_v4());
        let folder_name = "打包夹";
        let person = "tester@u2@P"; // t352：与 test_session().person_unique 一致
        let file_name = "hello.txt";
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD.encode(b"hello zip");
        client
            .execute(
                "INSERT INTO FILE_FOLDER (id, name, person) VALUES ($1, $2, $3)",
                &[&folder_id, &folder_name, &person],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, superior, content) VALUES ($1, $2, $3, $4, $5)",
                &[&file_id, &file_name, &person, &folder_id, &b64],
            )
            .await
            .unwrap();

        let response = crate::router(pool.clone())
            .layer(axum::extract::Extension(test_session()))
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/folder2/{folder_id}/download"))
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get("content-type").unwrap(),
            "application/zip"
        );
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
        assert_eq!(archive.len(), 1, "folder contains exactly one packed file");
        let mut entry = archive.by_name("hello.txt").unwrap();
        let mut unpacked = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut unpacked).unwrap();
        assert_eq!(unpacked, b"hello zip", "zip payload must round-trip");

        client
            .execute("DELETE FROM FILE_FILE WHERE id = $1", &[&file_id])
            .await
            .unwrap();
        client
            .execute("DELETE FROM FILE_FOLDER WHERE id = $1", &[&folder_id])
            .await
            .unwrap();
    }

    // ── 2. BlobStorage 接入点单元级行为 ──────────────────────────────────────

    #[test]
    fn u2_blob_key_sanitizes_and_rejects_bad_names() {
        assert_eq!(
            crate::u2_blob_key("a-1", "报告.docx").unwrap(),
            "attachment/a-1/报告.docx"
        );
        // 路径分隔符与控制字符被清洗
        assert_eq!(
            crate::u2_blob_key("a-1", "a/b\\c.txt").unwrap(),
            "attachment/a-1/a_b_c.txt"
        );
        assert_eq!(
            crate::u2_blob_key("a-1", "x\u{0007}y.bin").unwrap(),
            "attachment/a-1/xy.bin"
        );
        // 空 / 纯点 / 穿越形态必须拒绝（400），绝不生成逃逸 key
        assert!(crate::u2_blob_key("a-1", "").is_err());
        assert!(crate::u2_blob_key("a-1", "..").is_err());
        assert!(crate::u2_blob_key("a-1", ".hidden").is_ok()); // 前导点被剥离
    }

    #[test]
    fn u2_ext_of_parses_extension() {
        assert_eq!(crate::u2_ext_of("a.b.docx"), "docx");
        assert_eq!(crate::u2_ext_of("noext"), "noext");
    }

    /// 越权下载判定：只有「归属全集都是调用者」才放行。
    /// 同一 key 被多行引用时，任一行属于别人就拒绝（all 不是 any）。
    #[test]
    fn u2_blob_read_allowed_requires_every_owner_to_match() {
        let me = "p-me";
        let other = "p-other";
        assert!(crate::u2_blob_read_allowed(me, false, &[me.to_string()]));
        // 他人独占的 key：拒绝
        assert!(!crate::u2_blob_read_allowed(
            me,
            false,
            &[other.to_string()]
        ));
        // 混合归属（自己的复制行 + 他人原始行）：必须拒绝，any 语义会放行
        assert!(!crate::u2_blob_read_allowed(
            me,
            false,
            &[me.to_string(), other.to_string()]
        ));
        // 孤儿字节（无任何元数据行）：fail closed
        assert!(!crate::u2_blob_read_allowed(me, false, &[]));
        // admin 旁路（与 require_owner 同口径），但空归属仍拒绝
        assert!(crate::u2_blob_read_allowed(me, true, &[other.to_string()]));
        assert!(!crate::u2_blob_read_allowed(me, true, &[]));
    }

    /// 红线：STORAGE_BACKEND=db 占位后端下，put 是 no-op —— 上传必须显式失败，
    /// 绝不能返回"看起来成功但内容丢失"的假成功。
    #[tokio::test]
    async fn u2_persist_verified_db_placeholder_fails_loud() {
        let storage = DbBlobStorage;
        let result = crate::u2_persist_verified(&storage, "attachment/x/a.txt", b"hello").await;
        match result {
            Err(crate::AppError::NotImplemented) => {}
            other => {
                panic!("db placeholder upload must be AppError::NotImplemented, got {other:?}")
            }
        }
    }

    /// FS 后端：put + 回读校验真实落盘。
    #[tokio::test]
    async fn u2_persist_verified_fs_roundtrip_succeeds() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../tmp")
            .join(format!("oa4rust_u2_file_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let storage = FsBlobStorage::new(&dir);
        crate::u2_persist_verified(&storage, "attachment/x/a.txt", b"hello")
            .await
            .expect("fs backend must persist and verify");
        assert_eq!(
            std::fs::read(dir.join("attachment").join("x").join("a.txt")).unwrap(),
            b"hello"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// 红线：上传端点不得「假成功」。迁移到 PgBlobStorage 后，默认（db）后端走真实
    /// DB 落盘（x_blob_storage），fs 后端走磁盘落盘后再写 FILE_FILE 元数据行——两者
    /// 在无 PG 的单测环境中都到不了成功，表现为 500（fail loud），绝不返回内容必丢的假 200。
    /// （真实 PG 环境下：db 后端上传真实持久化并回读校验通过，返回 200。）
    #[tokio::test]
    async fn u2_upload_fails_loud_not_fake_success_without_pg() {
        let expected = StatusCode::INTERNAL_SERVER_ERROR;
        let base =
            "/file/assemble/control/file/upload/referencetype/taskReport/reference/w-9/scale/1";
        for (method, headers, body) in [
            ("POST", &[][..], Body::from(vec![1u8, 2, 3])),
            ("PUT", MP, multipart_body("a.txt")),
        ] {
            let (status, json) = respond_auth(method, base, headers, body).await;
            assert_eq!(
                status, expected,
                "upload must fail loud ({expected}) without PG, body={json}"
            );
            assert_eq!(json["type"], "error", "must not fake success: {json}");
        }
    }

    // ── 3. 输入校验先于 DB（确定性 400，不依赖 PG） ─────────────────────────

    #[tokio::test]
    async fn u2_share_create_validation_precedes_db() {
        // 缺 fileId / shareType / password 型分享缺密码 → 400，而非 DB 500
        for body in [
            "{}",
            r#"{"fileId":"f-1"}"#,
            r#"{"shareType":"password"}"#,
            r#"{"fileId":"f-1","shareType":"password"}"#,
        ] {
            let (status, _) = respond_auth("POST", "/share", JSON, Body::from(body)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "body={body}");
        }
    }

    // ── t227 F3：分享只能指向本人文件；公开下载必须校验 (shareId, fileId) 对 ──

    #[tokio::test]
    async fn t227_share_requires_own_file_and_download_requires_valid_share() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let owner = "t227-owner@u2@P";
        let other = "t227-other@u2@P";
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM FILE_SHARE WHERE id LIKE 't227-%' OR file_id LIKE 't227-%'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DELETE FROM FILE_FILE WHERE id LIKE 't227-%'", &[])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, content, mime_type) \
                 VALUES ('t227-file-a', 'a.txt', $1, 'dDIyNy1jb250ZW50', 'text/plain')",
                &[&owner],
            )
            .await
            .unwrap();
        drop(client);

        let create_body = r#"{"fileId":"t227-file-a","shareType":"public"}"#;
        let (status, _) = respond_as(
            pool.clone(),
            Some(session_of(other)),
            "POST",
            "/share",
            JSON,
            Body::from(create_body),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "他人不得为 A 的文件建分享");

        let (status, body) = respond_as(
            pool.clone(),
            Some(session_of(owner)),
            "POST",
            "/share",
            JSON,
            Body::from(create_body),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "本人建分享应成功: {body}");
        let share_id = body["data"]["id"].as_str().expect("share id").to_string();

        // 旧行为：忽略 shareId，按 fileId 直取任意文件内容。
        let (status, body) = respond_as(
            pool.clone(),
            None,
            "GET",
            "/share/download/share/no-such-share/file/t227-file-a",
            &[],
            Body::empty(),
        )
        .await;
        assert_ne!(status, StatusCode::OK, "无有效分享不得下载: {body}");

        let (status, _) = respond_as(
            pool.clone(),
            None,
            "GET",
            &format!("/share/download/share/{share_id}/file/t227-file-a"),
            &[],
            Body::empty(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "有效分享对仍应可下载");

        // t286 ⑥：旧/异常分享行的 person 与文件归属不一致时不得下载。
        let client = pool.get().await.unwrap();
        client
            .execute(
                "UPDATE FILE_SHARE SET person = $2 WHERE id = $1",
                &[&share_id, &other],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = respond_as(
            pool.clone(),
            None,
            "GET",
            &format!("/share/download/share/{share_id}/file/t227-file-a"),
            &[],
            Body::empty(),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "分享人不是文件属主时不得下载: {body}"
        );
        let client = pool.get().await.unwrap();
        client
            .execute(
                "UPDATE FILE_SHARE SET person = $2 WHERE id = $1",
                &[&share_id, &owner],
            )
            .await
            .unwrap();
        drop(client);

        let client = pool.get().await.unwrap();
        client
            .execute(
                "UPDATE FILE_SHARE SET valid_time = NOW() - INTERVAL '1 hour' WHERE id = $1",
                &[&share_id],
            )
            .await
            .unwrap();
        drop(client);
        let (status, _) = respond_as(
            pool.clone(),
            None,
            "GET",
            &format!("/share/download/share/{share_id}/file/t227-file-a"),
            &[],
            Body::empty(),
        )
        .await;
        assert_ne!(status, StatusCode::OK, "过期分享不得下载");
    }

    #[tokio::test]
    async fn u2_folder_create_validates_name_before_db() {
        let (status, _) =
            respond_auth("POST", "/folder", JSON, Body::from(r#"{"name":"  "}"#)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = respond_auth("POST", "/folder2", JSON, Body::from("{}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    // ── 4. 各族新路由可达性（!=404；无会话的门禁端点为 500） ────────────────

    #[tokio::test]
    async fn u2_attachment_family_routes_reachable() {
        let b = "/attachment";
        let cases: Vec<(&str, String)> = vec![
            ("GET", format!("{b}/list/top")),
            ("GET", format!("{b}/list/editor/o-1")),
            ("GET", format!("{b}/list/folder/f-1")),
            ("GET", format!("{b}/list/share/o-1")),
            ("GET", format!("{b}/a-1")),
            ("PUT", format!("{b}/a-1")),
            ("DELETE", format!("{b}/a-1")),
            ("GET", format!("{b}/a-1/binary/base64")),
            ("GET", format!("{b}/a-1/download")),
            ("POST", format!("{b}/a-1/download")),
            ("GET", format!("{b}/a-1/download/stream")),
            ("POST", format!("{b}/a-1/download/stream")),
            ("GET", format!("{b}/a-1/image/scale/s2/binary/base64")),
            (
                "GET",
                format!("{b}/a-1/image/width/w2/height/h2/binary/base64"),
            ),
            ("PUT", format!("{b}/a-1/update")),
            ("POST", format!("{b}/a-1/update/callback/cb-1")),
        ];
        for (method, path) in cases {
            let needs_body = matches!(method, "PUT" | "POST");
            let (headers, body): (&[(&str, &str)], Body) =
                if needs_body && path.ends_with("/update") || path.contains("/update/callback") {
                    (MP, multipart_body("a.txt"))
                } else if needs_body {
                    (JSON, Body::from("{}"))
                } else {
                    (&[], Body::empty())
                };
            let (status, _) = respond(method, &path, headers, body).await;
            assert_ne!(
                status,
                StatusCode::NOT_FOUND,
                "route missing: {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2_attachment2_family_routes_reachable() {
        let b = "/attachment2";
        let cases: Vec<(&str, String)> = vec![
            ("GET", format!("{b}/exist/file/md5-1")),
            ("GET", format!("{b}/list/top")),
            ("GET", format!("{b}/list/editor/o-1")),
            ("GET", format!("{b}/list/filter/name-x")),
            ("GET", format!("{b}/list/folder/f-1")),
            ("GET", format!("{b}/list/share/o-1")),
            ("POST", format!("{b}/list/type/1/size/20")),
            ("GET", format!("{b}/user/capacity")),
            ("GET", format!("{b}/a-1")),
            ("PUT", format!("{b}/a-1")),
            ("DELETE", format!("{b}/a-1")),
            ("GET", format!("{b}/a-1/binary/base64")),
            ("GET", format!("{b}/a-1/download")),
            ("POST", format!("{b}/a-1/download")),
            ("GET", format!("{b}/a-1/download/image/width/w2/height/h2")),
            ("GET", format!("{b}/a-1/download/stream")),
            ("POST", format!("{b}/a-1/download/stream")),
            ("GET", format!("{b}/a-1/image/scale/s2/binary/base64")),
            (
                "GET",
                format!("{b}/a-1/image/width/w2/height/h2/binary/base64"),
            ),
            ("GET", format!("{b}/a-1/office/preview/type/docx")),
        ];
        for (method, path) in cases {
            let needs_body = matches!(method, "PUT" | "POST");
            let (headers, body): (&[(&str, &str)], Body) = if needs_body {
                (JSON, Body::from("{}"))
            } else {
                (&[], Body::empty())
            };
            let (status, _) = respond(method, &path, headers, body).await;
            assert_ne!(
                status,
                StatusCode::NOT_FOUND,
                "route missing: {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2_file_family_prefixed_routes_reachable() {
        let b = "/file/assemble/control/file";
        let cases: Vec<(&str, String)> = vec![
            ("GET", format!("{b}/list/referencetype")),
            ("GET", format!("{b}/list/referencetype/cms/reference/r-1")),
            (
                "GET",
                format!("{b}/list/unused/referencetype/cmsdocument/manage"),
            ),
            ("GET", format!("{b}/list/id-1/next/20")),
            ("GET", format!("{b}/list/id-1/next/20/all")),
            ("GET", format!("{b}/list/id-1/next/20/referencetype/cms")),
            ("GET", format!("{b}/list/id-1/prev/20")),
            ("GET", format!("{b}/list/id-1/prev/20/all")),
            ("GET", format!("{b}/list/id-1/prev/20/referencetype/cms")),
            (
                "DELETE",
                format!("{b}/clean/unused/referencetype/cmsdocument/manage"),
            ),
            (
                "GET",
                format!("{b}/copy/attachment/a-1/referencetype/cms/reference/r-1/scale/1"),
            ),
            ("DELETE", format!("{b}/referencetype/cms/reference/r-1")),
            (
                "POST",
                format!("{b}/upload/referencetype/cms/reference/r-1/scale/1"),
            ),
            (
                "POST",
                format!("{b}/upload/referencetype/cms/reference/r-1/scale/1/callback/cb"),
            ),
            ("POST", format!("{b}/upload/with/url")),
            ("GET", format!("{b}/id-1/binary/base64")),
            ("GET", format!("{b}/id-1/download")),
            ("POST", format!("{b}/id-1/download")),
            ("POST", format!("{b}/id-1/download/stream")),
            ("DELETE", format!("{b}/id-1")),
        ];
        for (method, path) in cases {
            let needs_body = matches!(method, "PUT" | "POST");
            let (headers, body): (&[(&str, &str)], Body) = if needs_body {
                (JSON, Body::from("{}"))
            } else {
                (&[], Body::empty())
            };
            let (status, _) = respond(method, &path, headers, body).await;
            assert_ne!(
                status,
                StatusCode::NOT_FOUND,
                "route missing: {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2_folder_folder2_routes_reachable() {
        for (method, path) in [
            ("POST", "/folder"),
            ("GET", "/folder/list/top"),
            ("GET", "/folder/list/f-1"),
            ("GET", "/folder/f-1"),
            ("PUT", "/folder/f-1"),
            ("DELETE", "/folder/f-1"),
            ("POST", "/folder2"),
            ("GET", "/folder2/list/top"),
            ("GET", "/folder2/list/f-1"),
            ("GET", "/folder2/f-1"),
            ("PUT", "/folder2/f-1"),
            ("DELETE", "/folder2/f-1"),
        ] {
            let needs_body = matches!(method, "PUT" | "POST");
            let (headers, body): (&[(&str, &str)], Body) = if needs_body {
                (JSON, Body::from(r#"{"name":"n"}"#))
            } else {
                (&[], Body::empty())
            };
            let (status, _) = respond(method, path, headers, body).await;
            assert_ne!(
                status,
                StatusCode::NOT_FOUND,
                "route missing: {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2_recycle_share_routes_reachable() {
        for (method, path) in [
            ("DELETE", "/recycle/empty"),
            ("GET", "/recycle/list"),
            ("GET", "/recycle/r-1"),
            ("DELETE", "/recycle/r-1/delete"),
            ("POST", "/recycle/r-1/resume"),
            ("POST", "/share"),
            ("GET", "/share/download/share/s-1/file/f-1"),
            ("GET", "/share/list"),
            ("GET", "/share/list/my"),
            ("GET", "/share/list/to/me"),
            ("GET", "/share/list/att/share/s-1/folder/fd-1"),
            ("GET", "/share/list/folder/share/s-1/folder/fd-1"),
            ("POST", "/share/share/s-1/file/f-1/folder/fd-1"),
            ("GET", "/share/shield/s-1"),
            ("GET", "/share/s-1"),
            ("DELETE", "/share/s-1"),
            // SENSITIVE 重设计：取密码路由由 GET 路径参数改为 POST body（防日志/URL 泄露），
            // 旧 GET /share/{id}/password/{password} 已移除，现探 POST verify 契约。
            ("POST", "/file/share/password/verify"),
        ] {
            let needs_body = matches!(method, "PUT" | "POST");
            let (headers, body): (&[(&str, &str)], Body) = if needs_body {
                (JSON, Body::from("{}"))
            } else {
                (&[], Body::empty())
            };
            let (status, _) = respond(method, path, headers, body).await;
            assert_ne!(
                status,
                StatusCode::NOT_FOUND,
                "route missing: {method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn u2_complex_editor_anonymous_routes_reachable() {
        for (method, path) in [
            ("GET", "/complex/folder/c-1"),
            ("GET", "/complex/top"),
            ("GET", "/editor/list"),
            ("GET", "/config/is/file/manager"),
            ("GET", "/anonymous/file/an-1/download"),
            ("POST", "/anonymous/file/an-1/download"),
            ("POST", "/anonymous/file/an-1/download/stream"),
        ] {
            let (status, _) = respond(method, path, &[], Body::empty()).await;
            assert_ne!(
                status,
                StatusCode::NOT_FOUND,
                "route missing: {method} {path}"
            );
        }
    }

    // ── 5. 回归保护 ─────────────────────────────────────────────────────────

    /// 既有前缀 list 路由在占位名归一（{folderId}→{id}）后仍须匹配。
    #[tokio::test]
    async fn u2_legacy_prefixed_list_route_still_matches_after_param_rename() {
        let (status, _) = respond(
            "GET",
            "/file/assemble/control/file/list/test-id",
            &[],
            Body::empty(),
        )
        .await;
        assert_ne!(status, StatusCode::NOT_FOUND);

        // 同路径不同方法共存（GET 元数据 / DELETE 删除）
        let (del, _) = respond(
            "DELETE",
            "/file/assemble/control/file/test-id",
            &[],
            Body::empty(),
        )
        .await;
        assert_ne!(del, StatusCode::NOT_FOUND);
    }

    /// 同一路径的 GET 与 POST 必须都路由到下载 handler（download/postDownload 对）。
    #[tokio::test]
    async fn u2_same_path_multi_method_routing() {
        let path = "/attachment/a-1/download";
        for method in ["GET", "POST"] {
            let (status, _) = respond(method, path, &[], Body::empty()).await;
            assert_ne!(status, StatusCode::METHOD_NOT_ALLOWED, "{method} {path}");
            assert_ne!(status, StatusCode::NOT_FOUND, "{method} {path}");
        }
    }

    // ── t47：上传接受 multipart folderId 并落真实目录（x_file.folder_id）──────────

    fn multipart_upload_named(field: &str, folder_id: Option<&str>) -> Body {
        let mut body = String::from(
            "--xboundary\r\nContent-Disposition: form-data; name=\"file\"; filename=\"t47-upload.txt\"\r\nContent-Type: text/plain\r\n\r\nhello t47\r\n",
        );
        // folderId 故意放在文件字段之后：读取端必须遍历完整个 multipart。
        if let Some(fid) = folder_id {
            body.push_str(&format!(
                "--xboundary\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{fid}\r\n"
            ));
        }
        body.push_str("--xboundary--\r\n");
        Body::from(body)
    }

    async fn upload_call_named(
        pool: deadpool_postgres::Pool,
        field: &str,
        folder_id: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        let response = crate::router(pool)
            .oneshot(
                Request::builder()
                    .uri("/file/assemble/control/file/upload")
                    .method("POST")
                    .header("content-type", "multipart/form-data; boundary=xboundary")
                    .extension(test_session())
                    .body(multipart_upload_named(field, folder_id))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    async fn upload_call(
        pool: deadpool_postgres::Pool,
        folder_id: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        upload_call_named(pool, "folderId", folder_id).await
    }

    #[tokio::test]
    async fn u2_upload_honors_folder_id_with_owner_gate_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let owner = "tester@u2@P";
        let other = "t47-other@u2@P";
        for (id, person) in [("t47-folder-own", owner), ("t47-folder-other", other)] {
            client
                .execute(
                    "INSERT INTO FILE_FOLDER (id, name, person) VALUES ($1, $2, $3) \
                     ON CONFLICT (id) DO UPDATE SET person = EXCLUDED.person, deleted_at = NULL",
                    &[&id, &id, &person],
                )
                .await
                .unwrap();
        }

        // ① 不传 folderId → 仍落 root（向后兼容）。
        let (status, body) = upload_call(pool.clone(), None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["folderId"], "root");
        eprintln!(
            "① 不传 folderId: status={status} folderId={}",
            body["data"]["folderId"]
        );
        let root_file_id = body["data"]["id"].as_str().unwrap().to_string();

        // ② 传自己的自建目录 → 落该目录 id。
        let (status, body) = upload_call(pool.clone(), Some("t47-folder-own")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["folderId"], "t47-folder-own");
        eprintln!(
            "② 自建目录: status={status} folderId={}",
            body["data"]["folderId"]
        );
        let own_file_id = body["data"]["id"].as_str().unwrap().to_string();

        // ②' folder_id 同义字段名（FormData 两种写法都认）→ 同样落该目录。
        let (status, body) =
            upload_call_named(pool.clone(), "folder_id", Some("t47-folder-own")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["folderId"], "t47-folder-own");
        eprintln!(
            "②' folder_id 同义字段: status={status} folderId={}",
            body["data"]["folderId"]
        );
        let alias_file_id = body["data"]["id"].as_str().unwrap().to_string();

        // ②'' 该目录 list 能读到刚上传的文件（读端同一 x_file.folder_id 口径）。
        let response = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .uri("/file/assemble/control/file/list/t47-folder-own")
                    .method("GET")
                    .extension(test_session())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let list_status = response.status();
        let list_bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list: serde_json::Value =
            serde_json::from_slice(&list_bytes).unwrap_or(serde_json::Value::Null);
        let listed: Vec<String> = list["data"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| r["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(list_status, StatusCode::OK, "{list}");
        assert!(
            listed.contains(&own_file_id),
            "目录 list 必须能读到 folderId 上传的文件: {list}"
        );
        assert!(
            listed.contains(&alias_file_id),
            "目录 list 必须能读到 folder_id 上传的文件: {list}"
        );
        eprintln!("②'' 目录 list: status={list_status} ids={listed:?}");

        // ③ 传他人目录 → 403（复用 require_owner，不另写归属门）。
        let (status, body) = upload_call(pool.clone(), Some("t47-folder-other")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        eprintln!("③ 他人目录: status={status} body={body}");

        // ④ 传不存在的目录 → 404。
        let (status, body) = upload_call(pool.clone(), Some("t47-folder-missing")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        eprintln!("④ 不存在目录: status={status} body={body}");

        // 落库值核对：folder_id 是真实目录 id，不再常量。
        let row = client
            .query_one(
                "SELECT folder_id FROM x_file WHERE id = $1",
                &[&own_file_id],
            )
            .await
            .unwrap();
        assert_eq!(
            row.get::<_, Option<String>>("folder_id")
                .unwrap_or_default(),
            "t47-folder-own"
        );
        let row = client
            .query_one(
                "SELECT folder_id FROM x_file WHERE id = $1",
                &[&root_file_id],
            )
            .await
            .unwrap();
        assert_eq!(
            row.get::<_, Option<String>>("folder_id")
                .unwrap_or_default(),
            "root"
        );

        // 清理：上传行、blob 行与目录夹具。
        for id in [&root_file_id, &own_file_id, &alias_file_id] {
            let _ = client
                .execute(
                    "DELETE FROM x_blob_storage WHERE key LIKE $1",
                    &[&format!("attachment/{id}/%")],
                )
                .await;
            let _ = client
                .execute("DELETE FROM x_file WHERE id = $1", &[id])
                .await;
        }
        let _ = client
            .execute("DELETE FROM FILE_FOLDER WHERE id LIKE 't47-%'", &[])
            .await;
    }

    // ── t141：文件空间（x_file）删除与下载真的可用；FILE_FILE 附件域回退不回归 ──────

    /// 经真实 router 发一次请求，返回 (状态码, 响应头 Content-Type, body 字节)。
    async fn t141_call(
        pool: deadpool_postgres::Pool,
        person: Option<&str>,
        method: &str,
        uri: &str,
    ) -> (StatusCode, Option<String>, Vec<u8>) {
        let mut router = crate::router(pool);
        if let Some(person) = person {
            router = router.layer(axum::extract::Extension(shared::testing::test_session(
                person,
            )));
        }
        let response = router
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method(method)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        (status, content_type, bytes)
    }

    #[tokio::test]
    async fn t141_file_space_delete_and_download_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let me = "tester@u2@P"; // 与本文件 test_session() 一致
        let other = "t141-other@u2@P";
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM x_file WHERE id LIKE 't141-%'",
            "DELETE FROM x_blob_storage WHERE storage_key LIKE 'attachment/t141-%'",
            "DELETE FROM FILE_FILE WHERE id LIKE 't141-%'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
        // 文件空间域两行：本人 / 他人。
        for (id, creator) in [("t141-xfile-own", me), ("t141-xfile-other", other)] {
            client
                .execute(
                    "INSERT INTO x_file (id, name, size, creator, create_time) \
                     VALUES ($1, 't141.txt', 5, $2, NOW()::text)",
                    &[&id, &creator],
                )
                .await
                .unwrap();
        }
        // 同一个 id 同时在两表：走 x_file 分支时不得触碰 FILE_FILE 行。
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, content) \
                 VALUES ('t141-dual', 'dual.txt', $1, 'ZHVhbA==')",
                &[&me],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_file (id, name, size, creator, create_time) \
                 VALUES ('t141-dual', 'dual-x.txt', 4, $1, NOW()::text)",
                &[&me],
            )
            .await
            .unwrap();
        // 附件域一行：回退分支必须仍可删。
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, content) \
                 VALUES ('t141-legacy', 'legacy.txt', $1, 'bGVnYWN5')",
                &[&me],
            )
            .await
            .unwrap();
        drop(client);

        let del_uri = |id: &str| format!("/file/assemble/control/file/{id}");
        let dl_uri = |id: &str| format!("/file/assemble/control/file/{id}/download");

        // ⑤ 匿名：删除与下载都必须 401（会话门先于 DB，不是 500/404）。
        for (method, uri) in [
            ("DELETE", del_uri("t141-xfile-own")),
            ("GET", dl_uri("t141-xfile-own")),
        ] {
            let (status, _, _) = t141_call(pool.clone(), None, method, &uri).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "anonymous {method} {uri}");
        }

        // ① 文件空间行 DELETE 同路径真删（不再是 file not found）。
        let (status, _, body) =
            t141_call(pool.clone(), Some(me), "DELETE", &del_uri("t141-xfile-own")).await;
        assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["type"], "success");
        assert_eq!(json["data"]["deleted"], true);
        let client = pool.get().await.unwrap();
        let row = client
            .query_one(
                "SELECT deleted_at::text AS deleted_at FROM x_file WHERE id = 't141-xfile-own'",
                &[],
            )
            .await
            .unwrap();
        assert!(row.get::<_, Option<String>>("deleted_at").is_some());

        // ② 重复删除：200 信封 file not found，不 500。
        let (status, _, body) =
            t141_call(pool.clone(), Some(me), "DELETE", &del_uri("t141-xfile-own")).await;
        assert_eq!(status, StatusCode::OK);
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["type"], "error");
        assert_eq!(json["message"], "file not found");

        // 双表同 id：删 x_file 后 FILE_FILE 行必须原样（deleted_at 仍 NULL）。
        let (status, _, _) =
            t141_call(pool.clone(), Some(me), "DELETE", &del_uri("t141-dual")).await;
        assert_eq!(status, StatusCode::OK);
        let row = client
            .query_one(
                "SELECT (SELECT deleted_at::text FROM x_file WHERE id = 't141-dual') AS xdel, \
                        (SELECT deleted_at::text FROM FILE_FILE WHERE id = 't141-dual') AS fdel",
                &[],
            )
            .await
            .unwrap();
        assert!(
            row.get::<_, Option<String>>("xdel").is_some(),
            "x_file must be soft-deleted"
        );
        assert!(
            row.get::<_, Option<String>>("fdel").is_none(),
            "FILE_FILE row with the same id must stay untouched"
        );

        // ③ 附件域 FILE_FILE 行：同一 DELETE 路径回退分支仍可删。
        let (status, _, body) =
            t141_call(pool.clone(), Some(me), "DELETE", &del_uri("t141-legacy")).await;
        assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["type"], "success");
        let row = client
            .query_one(
                "SELECT deleted_at::text AS deleted_at FROM FILE_FILE WHERE id = 't141-legacy'",
                &[],
            )
            .await
            .unwrap();
        assert!(row.get::<_, Option<String>>("deleted_at").is_some());
        drop(client);

        // ⑥ 他人 x_file 行：下载与会话删除均 403。
        let (status, _, _) =
            t141_call(pool.clone(), Some(me), "GET", &dl_uri("t141-xfile-other")).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _, _) = t141_call(
            pool.clone(),
            Some(me),
            "DELETE",
            &del_uri("t141-xfile-other"),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // ④ 真上传 → 下载：字节与上传一致（x_file.path 经 BlobStorage 读）。
        let (status, body) = upload_call(pool.clone(), None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let uploaded_id = body["data"]["id"].as_str().unwrap().to_string();
        let (status, content_type, bytes) =
            t141_call(pool.clone(), Some(me), "GET", &dl_uri(&uploaded_id)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            bytes,
            b"hello t47".to_vec(),
            "downloaded bytes must equal uploaded bytes"
        );
        assert_eq!(content_type.as_deref(), Some("text/plain; charset=utf-8"));

        // 清理：上传行与 blob、夹具行与 blob。
        let client = pool.get().await.unwrap();
        let _ = client
            .execute(
                "DELETE FROM x_blob_storage WHERE storage_key LIKE $1",
                &[&format!("attachment/{uploaded_id}/%")],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_file WHERE id = $1", &[&uploaded_id])
            .await;
        for sql in [
            "DELETE FROM x_file WHERE id LIKE 't141-%'",
            "DELETE FROM x_blob_storage WHERE storage_key LIKE 'attachment/t141-%'",
            "DELETE FROM FILE_FILE WHERE id LIKE 't141-%'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
    }

    // ── t147：x_file 三处创建/上传 INSERT 必须写 update_time ─────────────────────

    /// t147：multipart 上传（文件名可控，便于按 t147- 前缀清理）。
    async fn t147_upload(pool: deadpool_postgres::Pool) -> (StatusCode, serde_json::Value) {
        let body = Body::from(
            "--xboundary\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"t147-upload.txt\"\r\n\
             Content-Type: text/plain\r\n\r\nhello t147\r\n--xboundary--\r\n",
        );
        let response = crate::router(pool)
            .oneshot(
                Request::builder()
                    .uri("/file/assemble/control/file/upload")
                    .method("POST")
                    .header("content-type", "multipart/form-data; boundary=xboundary")
                    .extension(test_session())
                    .body(body)
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    /// t147：经真实 router 发 JSON 请求（带会话）。
    async fn t147_call(
        pool: deadpool_postgres::Pool,
        uri: &str,
        body: &str,
    ) -> (StatusCode, serde_json::Value) {
        let response = crate::router(pool)
            .layer(axum::extract::Extension(test_session()))
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    #[tokio::test]
    async fn t147_x_file_create_sets_update_time_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        // 上次（红跑失败的）残留也一并清掉：按 name 前缀定位，再按元数据推出 blob key。
        for sql in [
            "DELETE FROM x_blob_storage WHERE storage_key IN \
             (SELECT 'attachment/' || id || '/t147-upload.txt' FROM x_file WHERE name = 't147-upload.txt')",
            "DELETE FROM x_file WHERE name LIKE 't147-%'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }

        // ① multipart 上传路径（lib.rs upload_file）。
        let (status, body) = t147_upload(pool.clone()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let upload_id = body["data"]["id"].as_str().unwrap().to_string();

        // ② file/create 路径（lib.rs create_file）。
        let (status, body) = t147_call(
            pool.clone(),
            "/file/assemble/control/file/create",
            r#"{"name":"t147-create.txt","path":"t147/create.txt","size":3,"folderId":"root"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let create_id = body["data"]["id"].as_str().unwrap().to_string();

        // ③ core entity create 路径（lib.rs create_file_entity）。
        let (status, body) = t147_call(
            pool.clone(),
            "/file/core/entity/file/create",
            r#"{"name":"t147-entity.txt","path":"t147/entity.txt","size":3,"folderId":"root"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let entity_id = body["data"]["id"].as_str().unwrap().to_string();

        for (label, id) in [
            ("upload", &upload_id),
            ("create", &create_id),
            ("entity", &entity_id),
        ] {
            let row = client
                .query_one(
                    "SELECT update_time::text AS ut, \
                            (update_time IS NOT NULL AND btrim(update_time) <> '') AS has_update, \
                            (update_time::timestamptz >= create_time::timestamptz) AS not_before \
                     FROM x_file WHERE id = $1",
                    &[id],
                )
                .await
                .unwrap();
            let ut: Option<String> = row.get("ut");
            assert!(
                row.get::<_, Option<bool>>("has_update").unwrap_or(false),
                "{label}: update_time must be non-empty, got {ut:?}"
            );
            assert!(
                row.get::<_, Option<bool>>("not_before").unwrap_or(false),
                "{label}: update_time must be >= create_time"
            );
        }

        // 清理：按 name 前缀删 blob 与元数据行。
        for sql in [
            "DELETE FROM x_blob_storage WHERE storage_key IN \
             (SELECT 'attachment/' || id || '/t147-upload.txt' FROM x_file WHERE name = 't147-upload.txt')",
            "DELETE FROM x_file WHERE name LIKE 't147-%'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
    }

    // ── t51：回收站覆盖文档域（x_cms_data_document）与双域恢复/清理──────────

    fn with_session(pool: deadpool_postgres::Pool, person: &str) -> axum::Router {
        crate::router(pool).layer(axum::extract::Extension(shared::testing::test_session(
            person,
        )))
    }

    async fn call_router(
        app: axum::Router,
        method: &str,
        uri: &str,
    ) -> (StatusCode, serde_json::Value) {
        let response = app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .method(method)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
        )
    }

    #[tokio::test]
    async fn u2_recycle_covers_document_domain_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let person = "tester@u2@P";
        let other = "t51-other@u2@P";
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM FILE_FILE WHERE id LIKE 't51-recycle-%'",
            "DELETE FROM x_cms_data_document WHERE id LIKE 't51-recycle-%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, reference_type, extension, length, mime_type, deleted_at) \
                 VALUES ('t51-recycle-file-1','f1.txt',$1,'file','txt',3,'text/plain',NOW())",
                &[&person],
            )
            .await
            .unwrap();
        for (id, title, creator) in [
            ("t51-recycle-doc-1", "t51 文档一", person),
            ("t51-recycle-doc-2", "", person),
            ("t51-recycle-doc-other", "他人文档", other),
        ] {
            client
                .execute(
                    "INSERT INTO x_cms_data_document (id, title, creator, deleted_at) VALUES ($1,$2,$3,NOW())",
                    &[&id, &title, &creator],
                )
                .await
                .unwrap();
        }
        drop(client);

        // ① 列表：文件域原样 + 文档域 referenceType=document；他人文档不可见。
        let (status, body) =
            call_router(with_session(pool.clone(), person), "GET", "/recycle/list").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let rows = body["data"].as_array().expect("data array");
        let file = rows
            .iter()
            .find(|r| r["id"] == "t51-recycle-file-1")
            .expect("file row");
        assert_eq!(file["referenceType"], "file");
        assert_eq!(file["extension"], "txt");
        assert_eq!(file["length"], 3);
        assert_eq!(file["mimeType"], "text/plain");
        let doc = rows
            .iter()
            .find(|r| r["id"] == "t51-recycle-doc-1")
            .expect("doc row");
        assert_eq!(doc["referenceType"], "document");
        assert_eq!(doc["name"], "t51 文档一");
        assert_eq!(doc["person"], person);
        assert_eq!(doc["extension"], "");
        assert_eq!(doc["length"], 0);
        assert_eq!(doc["mimeType"], "");
        assert!(doc["deletedAt"].as_str().unwrap_or_default().len() >= 19);
        let doc2 = rows
            .iter()
            .find(|r| r["id"] == "t51-recycle-doc-2")
            .expect("doc2 row");
        assert_eq!(doc2["name"], "t51-recycle-doc-2"); // title 空回退 id
        assert!(!rows.iter().any(|r| r["id"] == "t51-recycle-doc-other"));

        // ② 恢复文档：200，deleted_at 归 NULL，列表不再出现。
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "POST",
            "/recycle/t51-recycle-doc-1/resume",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["resumed"], true);
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_cms_data_document WHERE id = 't51-recycle-doc-1' AND deleted_at IS NULL",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 1);
        drop(client);
        let (_, body) =
            call_router(with_session(pool.clone(), person), "GET", "/recycle/list").await;
        assert!(
            !body["data"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == "t51-recycle-doc-1")
        );

        // ②b 文档域永久删除：自己软删的文档 → 200，行被物理删除。
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "DELETE",
            "/recycle/t51-recycle-doc-2/delete",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["deleted"], true);
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_cms_data_document WHERE id = 't51-recycle-doc-2'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0);
        drop(client);

        // ③ 他人软删文档：不可见、恢复/永久删除均 403。
        assert_eq!(
            call_router(
                with_session(pool.clone(), person),
                "POST",
                "/recycle/t51-recycle-doc-other/resume",
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            call_router(
                with_session(pool.clone(), person),
                "DELETE",
                "/recycle/t51-recycle-doc-other/delete",
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );

        // ④ 文件域既有语义不回归：恢复 → deleted_at NULL；再软删后永久删除 → 行消失。
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "POST",
            "/recycle/t51-recycle-file-1/resume",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["resumed"], true);
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM FILE_FILE WHERE id = 't51-recycle-file-1' AND deleted_at IS NULL",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 1);
        client
            .execute(
                "UPDATE FILE_FILE SET deleted_at = NOW() WHERE id = 't51-recycle-file-1'",
                &[],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "DELETE",
            "/recycle/t51-recycle-file-1/delete",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["deleted"], true);
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM FILE_FILE WHERE id = 't51-recycle-file-1'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0);

        // 空回收站同时清两域：各再种一行软删，DELETE /recycle/empty 后都消失。
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, deleted_at) VALUES ('t51-recycle-file-2','f2.txt',$1,NOW())",
                &[&person],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, creator, deleted_at) VALUES ('t51-recycle-doc-3','d3',$1,NOW())",
                &[&person],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "DELETE",
            "/recycle/empty",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["value"], true);
        let client = pool.get().await.unwrap();
        for (table, id) in [
            ("FILE_FILE", "t51-recycle-file-2"),
            ("x_cms_data_document", "t51-recycle-doc-3"),
        ] {
            let n: i64 = client
                .query_one(
                    &format!("SELECT COUNT(*) FROM {table} WHERE id = $1"),
                    &[&id],
                )
                .await
                .unwrap()
                .get(0);
            assert_eq!(n, 0, "{table} {id}");
        }
        // 清空只作用于本人：他人软删文档仍在（不越权清理他人数据）。
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_cms_data_document WHERE id = 't51-recycle-doc-other'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 1);
        // ⑤ 单条读 /recycle/{id} 与 delete/resume 同口径覆盖文档域：
        //    title 空回退 id；他人文档 403；文件域既有形状不变。
        //    注：④ 已清空回收站，这里重新种夹具。
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, creator, deleted_at) VALUES ('t51-recycle-doc-2','',$1,NOW())",
                &[&person],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, reference_type, extension, length, mime_type, deleted_at) \
                 VALUES ('t51-recycle-file-3','f3.txt',$1,'file','txt',5,'text/plain',NOW())",
                &[&person],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "GET",
            "/recycle/t51-recycle-doc-2",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["id"], "t51-recycle-doc-2");
        assert_eq!(body["data"]["name"], "t51-recycle-doc-2");
        assert_eq!(body["data"]["person"], person);
        assert_eq!(body["data"]["referenceType"], "document");
        assert_eq!(
            call_router(
                with_session(pool.clone(), person),
                "GET",
                "/recycle/t51-recycle-doc-other",
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
        // 文件域单条读形状不回归：仍是 id/name/person/deletedAt 四键（不含文档域新增键）。
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "GET",
            "/recycle/t51-recycle-file-3",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["id"], "t51-recycle-file-3");
        assert_eq!(body["data"]["name"], "f3.txt");
        assert_eq!(body["data"]["person"], person);
        assert!(body["data"]["deletedAt"].as_str().unwrap_or_default().len() >= 19);
        assert!(body["data"].get("referenceType").is_none());
        // 文档域永久删除：200 + deleted=true，行物理消失（与文件域同语义）。
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "DELETE",
            "/recycle/t51-recycle-doc-2/delete",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["deleted"], true);
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_cms_data_document WHERE id = 't51-recycle-doc-2'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0);
        drop(client);
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "GET",
            "/recycle/t51-recycle-missing",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["type"], "error");

        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM FILE_FILE WHERE id LIKE 't51-recycle-%'",
            "DELETE FROM x_cms_data_document WHERE id LIKE 't51-recycle-%'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
    }

    // ── t116：file 域根目录哨兵收敛 + 目录树会话门/归属 ──────────────────────
    //
    // 根因①：list_files 把路径值当字面量等值比较（folder_id = $1），而上传端恒落
    //   "root"、桌面端用 '0' 作根目录哨兵、H5 用 ''/"root" —— 同一个根目录有三种
    //   写法却只有 "root" 能命中，桌面根目录页因此永远空。
    // 根因②：folder / folder2 四个目录 handler 无会话门、无归属谓词，任意匿名或
    //   他人用户都能枚举全库目录树（IDOR）。
    // 本用例断言：三种写法归一后同批行；非根目录 id 行为不变；他人目录不可见；
    //   admin 全量；匿名 401。

    const T116_OWNER: &str = "t116-owner@u2@P";
    const T116_OTHER: &str = "t116-other@u2@P";
    const T116_ADMIN: &str = "t116-admin@u2@P";

    fn ids_of(body: &serde_json::Value) -> Vec<String> {
        body["data"]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| row["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    async fn cleanup_t116(pool: &deadpool_postgres::Pool) {
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM x_file WHERE id LIKE 't116-%'",
            "DELETE FROM FILE_FOLDER WHERE id LIKE 't116-fd-%'",
            "DELETE FROM auth_person_role WHERE person_id = 't116-person'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
        let _ = client
            .execute(
                "DELETE FROM auth_person WHERE id = 't116-person' OR unique_id = $1",
                &[&T116_ADMIN],
            )
            .await;
        let _ = client
            .execute("DELETE FROM auth_role WHERE id = 't116-role'", &[])
            .await;
    }

    async fn seed_t116(pool: &deadpool_postgres::Pool) {
        let client = pool.get().await.unwrap();
        // x_file：根目录三种真实落库形态（'root' / 空串 / NULL）+ 子目录 + 他人目录内的文件
        let rows: [(&str, &str, &str, Option<&str>, &str); 6] = [
            (
                "t116-f-root-1",
                "root-1.txt",
                T116_OWNER,
                Some("root"),
                "2026-05-01 00:00:01",
            ),
            (
                "t116-f-root-empty",
                "root-empty.txt",
                T116_OWNER,
                Some(""),
                "2026-05-01 00:00:02",
            ),
            (
                "t116-f-root-null",
                "root-null.txt",
                T116_OWNER,
                None,
                "2026-05-01 00:00:03",
            ),
            (
                "t116-f-sub-1",
                "sub-1.txt",
                T116_OWNER,
                Some("t116-sub-a"),
                "2026-05-01 00:00:04",
            ),
            (
                "t116-f-other-root",
                "other-root.txt",
                T116_OTHER,
                Some("root"),
                "2026-05-01 00:00:05",
            ),
            (
                "t116-f-other-sub",
                "other-sub.txt",
                T116_OTHER,
                Some("t116-sub-a"),
                "2026-05-01 00:00:06",
            ),
        ];
        for (id, name, creator, folder_id, create_time) in rows {
            client
                .execute(
                    "INSERT INTO x_file (id, name, size, creator, create_time, folder_id) \
                     VALUES ($1, $2, 1, $3, $4, $5)",
                    &[&id, &name, &creator, &create_time, &folder_id],
                )
                .await
                .unwrap();
        }
        // FILE_FOLDER：本人根目录 / 他人根目录 / 本人子目录 / 同一 superior 下的他人子目录
        let folders: [(&str, &str, Option<&str>); 5] = [
            ("t116-fd-own", T116_OWNER, None),
            ("t116-fd-other", T116_OTHER, None),
            ("t116-fd-own-child", T116_OWNER, Some("t116-fd-own")),
            ("t116-fd-other-child", T116_OTHER, Some("t116-fd-own")),
            (
                "t116-fd-other-root-child",
                T116_OTHER,
                Some("t116-fd-other"),
            ),
        ];
        for (id, person, superior) in folders {
            client
                .execute(
                    "INSERT INTO FILE_FOLDER (id, name, person, superior) VALUES ($1, $2, $3, $4)",
                    &[&id, &id, &person, &superior],
                )
                .await
                .unwrap();
        }
        // admin 夹具（口径同 b56-cfg 用例：专用 role/person，不动共享 test_session）
        client
            .execute(
                "INSERT INTO auth_role (id, name, disable) VALUES ('t116-role','admin',false) \
                 ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ('t116-person', $1, 't116 admin', 'x')",
                &[&T116_ADMIN],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                 VALUES ('t116-person','t116-role','t116-unit')",
                &[],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn t116_root_sentinel_and_folder_ownership_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        cleanup_t116(&pool).await;
        seed_t116(&pool).await;

        // ① 匿名：根目录列举与四个目录端点都必须 401（门位于首个 DB 访问之前）
        for uri in [
            "/file/assemble/control/file/list/0",
            "/file/assemble/control/file/list/root",
            "/folder/list/top",
            "/folder/list/t116-fd-own",
            "/folder2/list/top",
            "/folder2/list/t116-fd-own",
        ] {
            let (status, body) = call_router(crate::router(pool.clone()), "GET", uri).await;
            assert_eq!(
                status,
                StatusCode::UNAUTHORIZED,
                "无会话必须 401: {uri} -> {body}"
            );
        }

        // ② 根目录三种写法（'0' / 'root' / 空白）必须归一到同一批根目录行
        let mut root_sets: Vec<Vec<String>> = Vec::new();
        for uri in [
            "/file/assemble/control/file/list/0",
            "/file/assemble/control/file/list/root",
            "/file/assemble/control/file/list/%20",
        ] {
            let (status, body) =
                call_router(with_session(pool.clone(), T116_OWNER), "GET", uri).await;
            assert_eq!(status, StatusCode::OK, "{uri} -> {body}");
            let ids = ids_of(&body);
            for want in ["t116-f-root-1", "t116-f-root-empty", "t116-f-root-null"] {
                assert!(
                    ids.contains(&want.to_string()),
                    "{uri} 缺根目录行 {want}: {body}"
                );
            }
            assert!(
                !ids.contains(&"t116-f-other-root".to_string()),
                "{uri} 越权读到他人根目录文件: {body}"
            );
            assert!(
                !ids.contains(&"t116-f-sub-1".to_string()),
                "{uri} 不该混入子目录行: {body}"
            );
            assert_eq!(
                body["count"].as_i64(),
                Some(ids.len() as i64),
                "{uri} count 必须等于本批行数: {body}"
            );
            root_sets.push(ids);
        }
        assert_eq!(root_sets[0], root_sets[1], "'0' 与 'root' 必须同批行");
        assert_eq!(root_sets[1], root_sets[2], "'root' 与空白必须同批行");

        // ③ 非根目录 id：字面量等值 + 归属谓词 + deleted_at 过滤，行为不变
        let (status, body) = call_router(
            with_session(pool.clone(), T116_OWNER),
            "GET",
            "/file/assemble/control/file/list/t116-sub-a",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let sub_ids = ids_of(&body);
        assert_eq!(sub_ids, vec!["t116-f-sub-1".to_string()], "{body}");
        assert!(
            !sub_ids.contains(&"t116-f-other-sub".to_string()),
            "子目录列举越权读到他人文件: {body}"
        );

        // ④ admin 全量：根目录含他人文件
        let (status, body) = call_router(
            with_session(pool.clone(), T116_ADMIN),
            "GET",
            "/file/assemble/control/file/list/0",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let admin_ids = ids_of(&body);
        assert!(
            admin_ids.contains(&"t116-f-other-root".to_string()),
            "admin 应看到全部根目录文件: {body}"
        );

        // ⑤ 目录树：非 admin 只看自己的目录；admin 全量；匿名已在上方 401
        let (status, body) = call_router(
            with_session(pool.clone(), T116_OWNER),
            "GET",
            "/folder/list/top",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let top_ids = ids_of(&body);
        assert!(top_ids.contains(&"t116-fd-own".to_string()), "{body}");
        assert!(
            !top_ids.contains(&"t116-fd-other".to_string()),
            "他人目录泄漏: {body}"
        );

        // 同一 superior 下的他人子目录也必须被归属谓词挡住
        let (status, body) = call_router(
            with_session(pool.clone(), T116_OWNER),
            "GET",
            "/folder/list/t116-fd-own",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let child_ids = ids_of(&body);
        assert_eq!(child_ids, vec!["t116-fd-own-child".to_string()], "{body}");

        // folder2 是同一 FILE_FOLDER 表的另一入口，口径必须与 folder 一致
        let (status, body) = call_router(
            with_session(pool.clone(), T116_OWNER),
            "GET",
            "/folder2/list/top",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let top2_ids = ids_of(&body);
        assert!(top2_ids.contains(&"t116-fd-own".to_string()), "{body}");
        assert!(
            !top2_ids.contains(&"t116-fd-other".to_string()),
            "folder2 他人目录泄漏: {body}"
        );

        let (status, body) = call_router(
            with_session(pool.clone(), T116_OWNER),
            "GET",
            "/folder2/list/t116-fd-own",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            ids_of(&body),
            vec!["t116-fd-own-child".to_string()],
            "{body}"
        );

        // admin 全量（含他人根目录与同 superior 下的他人子目录）
        let (status, body) = call_router(
            with_session(pool.clone(), T116_ADMIN),
            "GET",
            "/folder/list/top",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let admin_top = ids_of(&body);
        assert!(admin_top.contains(&"t116-fd-other".to_string()), "{body}");

        let (status, body) = call_router(
            with_session(pool.clone(), T116_ADMIN),
            "GET",
            "/folder/list/t116-fd-own",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let admin_child = ids_of(&body);
        assert!(
            admin_child.contains(&"t116-fd-other-child".to_string()),
            "{body}"
        );

        cleanup_t116(&pool).await;
    }

    // ── t193：回收站覆盖文件空间域（x_file）──────────────────────────────

    #[tokio::test]
    async fn t193_recycle_covers_file_space_domain_real_db() {
        if !shared::testing::is_db_available().await {
            eprintln!("skip: PG unavailable");
            return;
        }
        let pool = shared::testing::test_pool();
        // t193 专用身份：本用例会调 /recycle/empty，不能与 t51 等并发用例共用 person。
        let person = "t193-owner@u2@P";
        let other = "t193-other@u2@P";
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM FILE_FILE WHERE id LIKE 't193-%'",
            "DELETE FROM x_cms_data_document WHERE id LIKE 't193-%'",
            "DELETE FROM x_file WHERE id LIKE 't193-%'",
        ] {
            client.execute(sql, &[]).await.unwrap();
        }
        for (id, name, creator, deleted) in [
            ("t193-file-1", "t193-file-1.txt", person, true),
            ("t193-file-other", "t193-file-other.txt", other, true),
            ("t193-file-live", "t193-file-live.txt", person, false),
        ] {
            client
                .execute(
                    "INSERT INTO x_file (id, name, creator, size, folder_id, create_time, update_time, deleted_at) \
                     VALUES ($1, $2, $3, 17, 'root', '2026-01-01 00:00:00', '2026-01-01 00:00:00', \
                             CASE WHEN $4 THEN NOW() ELSE NULL END)",
                    &[&id, &name, &creator, &deleted],
                )
                .await
                .unwrap();
        }
        drop(client);

        // ② 列表：x_file 软删行可见，referenceType=file，扩展名/大小投影；他人与未删除行不可见。
        let (status, body) =
            call_router(with_session(pool.clone(), person), "GET", "/recycle/list").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let rows = body["data"].as_array().expect("data array");
        let row = rows
            .iter()
            .find(|r| r["id"] == "t193-file-1")
            .expect("recycle/list must include the soft-deleted x_file row");
        assert_eq!(row["referenceType"], "file");
        assert_eq!(row["name"], "t193-file-1.txt");
        assert_eq!(row["person"], person);
        assert_eq!(row["extension"], "txt");
        assert_eq!(row["length"], 17);
        assert_eq!(row["mimeType"], "");
        assert!(row["deletedAt"].as_str().unwrap_or_default().len() >= 19);
        assert!(
            !rows.iter().any(|r| r["id"] == "t193-file-other"),
            "他人 x_file 泄漏: {body}"
        );
        assert!(
            !rows.iter().any(|r| r["id"] == "t193-file-live"),
            "未删除 x_file 不应在回收站: {body}"
        );

        // ③ 详情 → 恢复 → 列表消失 → 再软删 → 永久删除。
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "GET",
            "/recycle/t193-file-1",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["referenceType"], "file");
        assert_eq!(body["data"]["name"], "t193-file-1.txt");

        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "POST",
            "/recycle/t193-file-1/resume",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["resumed"], true);
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM x_file WHERE id = 't193-file-1' AND deleted_at IS NULL",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 1);
        drop(client);
        let (_, body) =
            call_router(with_session(pool.clone(), person), "GET", "/recycle/list").await;
        assert!(
            !body["data"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == "t193-file-1")
        );
        let client = pool.get().await.unwrap();
        client
            .execute(
                "UPDATE x_file SET deleted_at = NOW() WHERE id = 't193-file-1'",
                &[],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "DELETE",
            "/recycle/t193-file-1/delete",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["deleted"], true);
        let client = pool.get().await.unwrap();
        let n: i64 = client
            .query_one("SELECT COUNT(*) FROM x_file WHERE id = 't193-file-1'", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0);
        drop(client);

        // ④ 他人软删 x_file：恢复/永久删除均 403。
        for (method, uri) in [
            ("POST", "/recycle/t193-file-other/resume"),
            ("DELETE", "/recycle/t193-file-other/delete"),
        ] {
            let (status, body) = call_router(with_session(pool.clone(), person), method, uri).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{method} {uri}: {body}");
        }

        // ⑤ 命中顺序：同 id 同时在文档域与 x_file 时，文档域优先（既有顺序）。
        let client = pool.get().await.unwrap();
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, creator, deleted_at) VALUES ('t193-order-1','t193 顺序文档',$1,NOW())",
                &[&person],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_file (id, name, creator, size, folder_id, deleted_at) VALUES ('t193-order-1','t193-order-1.txt',$1,1,'root',NOW())",
                &[&person],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "GET",
            "/recycle/t193-order-1",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["referenceType"], "document", "{body}");

        // ⑥ 清空回收站：文件域、文档域、文件空间域三域同清，返回 value=true。
        let client = pool.get().await.unwrap();
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, content, deleted_at) VALUES ('t193-empty-ff','ff.txt',$1,'Zg==',NOW())",
                &[&person],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_cms_data_document (id, title, creator, deleted_at) VALUES ('t193-empty-doc','空文档',$1,NOW())",
                &[&person],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO x_file (id, name, creator, size, folder_id, deleted_at) VALUES ('t193-empty-file','t193-empty-file.txt',$1,1,'root',NOW())",
                &[&person],
            )
            .await
            .unwrap();
        drop(client);
        let (status, body) = call_router(
            with_session(pool.clone(), person),
            "DELETE",
            "/recycle/empty",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["value"], true);
        let client = pool.get().await.unwrap();
        for sql in [
            "SELECT COUNT(*) FROM FILE_FILE WHERE id = 't193-empty-ff'",
            "SELECT COUNT(*) FROM x_cms_data_document WHERE id LIKE 't193-%' AND deleted_at IS NOT NULL",
            "SELECT COUNT(*) FROM x_file WHERE id IN ('t193-empty-file', 't193-order-1') AND deleted_at IS NOT NULL",
        ] {
            let n: i64 = client.query_one(sql, &[]).await.unwrap().get(0);
            assert_eq!(n, 0, "{sql}");
        }
        drop(client);

        // ⑦ 匿名：回收站列表必须 401（会话门先于 DB，不能是 500）。
        let (status, body) = call_router(crate::router(pool.clone()), "GET", "/recycle/list").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "无会话必须 401: {body}");

        // 清理夹具。
        let client = pool.get().await.unwrap();
        for sql in [
            "DELETE FROM FILE_FILE WHERE id LIKE 't193-%'",
            "DELETE FROM x_cms_data_document WHERE id LIKE 't193-%'",
            "DELETE FROM x_file WHERE id LIKE 't193-%'",
        ] {
            let _ = client.execute(sql, &[]).await;
        }
    }

    // ── t218：「我的附件」排序 —— create_time 为 NULL 的历史空壳行必须排最后 ─────────
    // 缺陷：ORDER BY create_time::timestamp DESC 在 PostgreSQL 下默认 NULLS FIRST，真库
    // 17 条早期只写元数据（content 为 NULL、length 0）的空壳附件恒占首屏，新上传的真实
    // 附件被压到第 18 位。修法只给这一条 SQL 补 NULLS LAST，不删不回填历史行。
    const T218_PERSON: &str = "t218-owner@u2@P";
    const T218_DATED: &str = "t218-att-dated";
    const T218_SHELL: &str = "t218-att-shell";

    #[tokio::test]
    async fn t218_attachment_list_editor_orders_null_create_time_last_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        let _ = client
            .execute("DELETE FROM FILE_FILE WHERE id LIKE 't218-%'", &[])
            .await;
        // ① 历史空壳行：create_time 为 NULL、length 0（真库 17 条的形态，content 为空）。
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, reference_type, extension, length, mime_type, create_time)                  VALUES ($1,'t218-shell.txt',$2,'file','txt',0,'text/plain',NULL)",
                &[&T218_SHELL, &T218_PERSON],
            )
            .await
            .unwrap();
        // ② 真实新上传行：create_time 为现在、length 7。
        client
            .execute(
                "INSERT INTO FILE_FILE (id, name, person, reference_type, extension, length, mime_type, create_time)                  VALUES ($1,'t218-dated.txt',$2,'file','txt',7,'text/plain',NOW())",
                &[&T218_DATED, &T218_PERSON],
            )
            .await
            .unwrap();
        drop(client);

        // ③ 走真实路由：GET /attachment/list/editor/{owner}（会话人 = 夹具 owner）。
        let (status, body) = call_router(
            with_session(pool.clone(), T218_PERSON),
            "GET",
            "/attachment/list/editor/t218-owner",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let rows: Vec<serde_json::Value> =
            body["data"].as_array().expect("data 必须是数组").clone();
        let ids: Vec<String> = rows
            .iter()
            .map(|r| r["id"].as_str().unwrap_or_default().to_string())
            .collect();
        // ④ 不丢行：两行夹具都必须出现在列表里，count 与数组长度一致。
        assert_eq!(rows.len(), 2, "两行夹具都必须出现在列表里: {ids:?}");
        assert_eq!(body["count"].as_i64().unwrap_or(-1), 2, "{body}");
        // ⑤ 排序：有时间的真实附件在前，create_time 为 NULL 的空壳行必须在最后。
        assert_eq!(
            ids,
            vec![T218_DATED.to_string(), T218_SHELL.to_string()],
            "create_time 为 NULL 的空壳附件必须排在最后（NULLS LAST）: {ids:?}"
        );
        // ⑥ 投影八键原样：排序改动不得增减任何键。
        let mut keys: Vec<String> = rows[0].as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            vec![
                "createTime",
                "extension",
                "id",
                "length",
                "mimeType",
                "name",
                "person",
                "referenceType"
            ],
            "投影键必须仍是八键: {keys:?}"
        );
        // ⑦ 空壳行的 createTime 仍为空串、length 仍为 0（不改数据、不伪造时间）。
        let shell = rows.iter().find(|r| r["id"] == T218_SHELL).unwrap();
        assert_eq!(shell["createTime"].as_str().unwrap_or("<null>"), "");
        assert_eq!(shell["length"].as_i64().unwrap_or(-1), 0);

        // 清理夹具。
        let client = pool.get().await.unwrap();
        let _ = client
            .execute("DELETE FROM FILE_FILE WHERE id LIKE 't218-%'", &[])
            .await;
        let n: i64 = client
            .query_one("SELECT COUNT(*) FROM FILE_FILE WHERE id LIKE 't218-%'", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(n, 0);
    }
}
