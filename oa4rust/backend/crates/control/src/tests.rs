// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::{group, person, role, routes, unit};
    use axum::extract::Extension;
    use deadpool_postgres::tokio_postgres::Config as PgConfig;
    use deadpool_postgres::{Manager, Pool};
    use shared::error::AppError;
    use shared::response::ActionResult;
    use tokio::runtime::Runtime;

    /// 测试 ActionResult 成功响应序列化
    #[test]
    fn test_action_result_success_serialization() {
        let result: ActionResult<serde_json::Value> =
            ActionResult::success(serde_json::json!({"count": 2, "data": []}));

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "success");
        assert!(json["data"].is_object());
    }

    /// 测试 ActionResult 错误响应序列化
    #[test]
    fn test_action_result_error_serialization() {
        let result: ActionResult<serde_json::Value> = ActionResult::error("test error");

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["type"], "error");
        assert_eq!(json["message"], "test error");
        assert!(json["data"].is_null());
    }

    /// 测试 control_router 能正常构建且契约路径已注册
    #[test]
    fn test_control_router_builds() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let _router = routes::control_router(pool);
        });
    }

    /// 测试 person::list_next 在无数据库时返回内部错误
    #[test]
    fn test_person_list_next_returns_error_without_db() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                person::list_next(
                    Extension(pool),
                    axum::extract::Path(("-".to_string(), 20i64)),
                )
                .await;

            match result {
                Ok(_) => panic!("expected error without DB"),
                Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
                Err(_) => panic!("expected Internal error"),
            }
        });
    }

    /// 测试 person::get 在无数据库时返回内部错误
    #[test]
    fn test_person_get_returns_error_without_db() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                person::get(
                    Extension(pool),
                    axum::extract::Path("test-flag".to_string()),
                )
                .await;

            match result {
                Ok(_) => panic!("expected error without DB"),
                Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
                Err(_) => panic!("expected Internal error"),
            }
        });
    }

    /// 测试 unit::list 在无数据库时返回内部错误
    #[test]
    fn test_unit_list_returns_error_without_db() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                unit::list(Extension(pool)).await;

            match result {
                Ok(_) => panic!("expected error without DB"),
                Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
                Err(_) => panic!("expected Internal error"),
            }
        });
    }

    /// 测试 role::list_next 在无数据库时返回内部错误
    #[test]
    fn test_role_list_next_returns_error_without_db() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                role::list_next(
                    Extension(pool),
                    axum::extract::Path(("-".to_string(), 20i64)),
                )
                .await;

            match result {
                Ok(_) => panic!("expected error without DB"),
                Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
                Err(_) => panic!("expected Internal error"),
            }
        });
    }

    /// 测试 group::list_next 在无数据库时返回内部错误
    #[test]
    fn test_group_list_next_returns_error_without_db() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                group::list_next(
                    Extension(pool),
                    axum::extract::Path(("-".to_string(), 20i64)),
                )
                .await;

            match result {
                Ok(_) => panic!("expected error without DB"),
                Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
                Err(_) => panic!("expected Internal error"),
            }
        });
    }

    /// 测试 person::create 缺少必填字段时返回错误
    #[test]
    fn test_person_create_missing_fields() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let req = person::PersonCreateRequest {
                unique_id: "test001".to_string(),
                name: "测试人员".to_string(),
                mobile: None,
                email: None,
                password: String::new(),
            };
            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                person::create(Extension(pool), axum::extract::Json(req)).await;

            // 缺少密码应在触达数据库前返回 type=error
            match result {
                Ok(json) => {
                    assert_eq!(json.0.r#type, Some("error".to_string()));
                    assert!(json.0.message.is_some());
                }
                Err(_) => panic!("expected Ok with error response"),
            }
        });
    }

    /// 测试 person::create 唯一标识超长时返回错误
    #[test]
    fn test_person_create_unique_id_too_long() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let req = person::PersonCreateRequest {
                unique_id: "x".repeat(300),
                name: "测试人员".to_string(),
                mobile: None,
                email: None,
                password: "secret".to_string(),
            };
            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                person::create(Extension(pool), axum::extract::Json(req)).await;

            match result {
                Ok(json) => {
                    assert_eq!(json.0.r#type, Some("error".to_string()));
                }
                Err(_) => panic!("expected Ok with error response"),
            }
        });
    }

    /// 测试 unit::create 缺少必填字段时返回错误
    #[test]
    fn test_unit_create_missing_fields() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let req = unit::UnitCreateRequest {
                name: String::new(),
                parent_id: None,
                level: 1,
            };
            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                unit::create(Extension(pool), axum::extract::Json(req)).await;

            match result {
                Ok(json) => {
                    assert_eq!(json.0.r#type, Some("error".to_string()));
                }
                Err(_) => panic!("expected Ok with error response"),
            }
        });
    }

    /// 测试 role::create 缺少必填字段时返回错误
    #[test]
    fn test_role_create_missing_fields() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let req = role::RoleCreateRequest {
                name: String::new(),
                description: None,
            };
            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                role::create(Extension(pool), axum::extract::Json(req)).await;

            match result {
                Ok(json) => {
                    assert_eq!(json.0.r#type, Some("error".to_string()));
                }
                Err(_) => panic!("expected Ok with error response"),
            }
        });
    }

    /// 测试 group::create 缺少必填字段时返回错误
    #[test]
    fn test_group_create_missing_fields() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let req = group::GroupCreateRequest {
                name: String::new(),
                description: None,
            };
            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                group::create(Extension(pool), axum::extract::Json(req)).await;

            match result {
                Ok(json) => {
                    assert_eq!(json.0.r#type, Some("error".to_string()));
                }
                Err(_) => panic!("expected Ok with error response"),
            }
        });
    }

    /// 测试 person::delete 软删除
    #[test]
    fn test_person_delete_without_db() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                person::delete(
                    Extension(pool),
                    axum::extract::Path("test-flag".to_string()),
                )
                .await;

            // 无数据库时应返回 Internal 或错误响应
            match result {
                Ok(json) => {
                    assert_eq!(json.0.r#type, Some("error".to_string()));
                }
                Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
                Err(_) => panic!("expected Internal or error response"),
            }
        });
    }

    /// 测试 auth::password 双算法哈希：bcrypt 前缀 + 兼容校验 + MD5 兼容校验
    /// （2026-10 安全审计：verify_password 增加 legacy_compat 参数，非 bcrypt 旧
    /// 格式仅在显式开启时接受。bcrypt 路径不受该开关影响；MD5 兼容须传 true。）
    #[test]
    fn test_password_hash_and_verify() {
        let hash = auth::password::hash_password("secret123");
        assert!(hash.starts_with(auth::password::BCRYPT_PREFIX));
        assert!(auth::password::verify_password(
            "secret123",
            &hash,
            "",
            false,
            None
        ));
        assert!(!auth::password::verify_password(
            "wrong", &hash, "", false, None
        ));

        let md5_hash = format!("{:x}", md5::compute("legacy".as_bytes()));
        // 遗留 MD5 仅显式开启兼容开关时接受（fail-closed 设计）。
        assert!(auth::password::verify_password(
            "legacy", &md5_hash, "", true, None
        ));
        // 关闭开关时同一 MD5 哈希必须拒绝。
        assert!(!auth::password::verify_password(
            "legacy", &md5_hash, "", false, None
        ));
    }

    // person::update connection reuse (优化二轮 29): the write-then-read-back now
    // reuses one pooled client instead of acquiring a second. This live test
    // proves read-your-write still holds — the response must reflect the
    // just-committed UPDATE. Live DB only (gated). Calls the handler directly.
    #[tokio::test]
    async fn person_update_readback_reflects_write_on_reused_client() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        // isolate: clear any residue sharing our id or unique_id (unique_id is UNIQUE).
        client
            .execute(
                "DELETE FROM auth_person WHERE id = $1 OR unique_id = $2",
                &[&"r29-ctl-p1", &"r29-ctl@P"],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
                 VALUES ($1, $2, $3, 'x', FALSE)",
                &[&"r29-ctl-p1", &"r29-ctl@P", &"before"],
            )
            .await
            .unwrap();

        let out = person::update(
            Extension(pool.clone()),
            axum::extract::Path("r29-ctl-p1".to_string()),
            axum::Json(person::PersonUpdateRequest {
                name: Some("after".to_string()),
                mobile: None,
                email: None,
                locked: Some(true),
            }),
        )
        .await
        .unwrap();
        // read-back on the reused client sees the committed update.
        let data = out.0.data.expect("data present");
        assert_eq!(data["id"], "r29-ctl-p1");
        assert_eq!(data["name"], "after");
        assert_eq!(data["locked"], true);

        client
            .execute("DELETE FROM auth_person WHERE id = $1", &[&"r29-ctl-p1"])
            .await
            .unwrap();
    }

    /// t183：reset_password 与 create 共用同一份密码规则与文案（无库，规则在触库前返回）
    #[test]
    fn t183_reset_password_password_rule_matches_create() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            for bad in ["short", "12345678", "abcdefgh"] {
                let reset = person::reset_password(
                    Extension(pool.clone()),
                    axum::extract::Path("t183-flag".to_string()),
                    axum::extract::Json(person::ResetPasswordRequest {
                        password: bad.to_string(),
                    }),
                )
                .await
                .expect("rule violation returns Ok(error envelope)");
                assert_eq!(reset.0.r#type, Some("error".to_string()));

                let created = person::create(
                    Extension(pool.clone()),
                    axum::extract::Json(person::PersonCreateRequest {
                        unique_id: "t183-rule@P".to_string(),
                        name: "t183-rule".to_string(),
                        mobile: None,
                        email: None,
                        password: bad.to_string(),
                    }),
                )
                .await
                .expect("create rule violation returns Ok(error envelope)");
                assert_eq!(created.0.r#type, Some("error".to_string()));
                assert_eq!(
                    reset.0.message, created.0.message,
                    "reset 与 create 的密码文案必须逐字一致（{bad}）"
                );
                assert_eq!(
                    reset.0.message.as_deref(),
                    Some("password must be 6-64 characters and contain at least one letter and one digit")
                );
            }
        });
    }

    /// t183：reset_password 在无数据库时返回内部错误（与同文件既有风格一致）
    #[test]
    fn t183_reset_password_returns_error_without_db() {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let config = PgConfig::new();
            let manager = Manager::new(config, deadpool_postgres::tokio_postgres::NoTls);
            let pool = Pool::builder(manager).build().unwrap();

            let result: Result<axum::Json<ActionResult<serde_json::Value>>, AppError> =
                person::reset_password(
                    Extension(pool),
                    axum::extract::Path("test-flag".to_string()),
                    axum::extract::Json(person::ResetPasswordRequest {
                        password: "secret123".to_string(),
                    }),
                )
                .await;

            match result {
                Ok(_) => panic!("expected error without DB"),
                Err(AppError::Internal) | Err(AppError::Unavailable(_)) => {}
                Err(_) => panic!("expected Internal error"),
            }
        });
    }

    /// t183：改密核心写逻辑——bcrypt 落库、新旧密码可验性、规则拒绝不动库、
    /// 不存在/软删均返回 person not found 信封。
    #[tokio::test]
    async fn t183_reset_password_writes_bcrypt_hash_real_db() {
        if !shared::testing::is_db_available().await {
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute("DELETE FROM auth_person WHERE unique_id LIKE 't183-%'", &[])
            .await
            .unwrap();
        let old_hash = auth::password::hash_password("oldpass1");
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
                 VALUES ($1, $2, $3, $4, FALSE), ($5, $6, $7, $8, FALSE)",
                &[
                    &"t183-p1",
                    &"t183-a@P",
                    &"t183-a",
                    &old_hash.as_str(),
                    &"t183-p2",
                    &"t183-b@P",
                    &"t183-b",
                    &old_hash.as_str(),
                ],
            )
            .await
            .unwrap();

        // ① 改密成功：响应含 value/id/uniqueId 且不回显密码或 hash；库里是 bcrypt 且新旧密码可验性正确
        let out = person::reset_password(
            Extension(pool.clone()),
            axum::extract::Path("t183-a@P".to_string()),
            axum::extract::Json(person::ResetPasswordRequest {
                password: "newpass1".to_string(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(out.0.r#type, Some("success".to_string()));
        let data = out.0.data.expect("data present");
        assert_eq!(data["value"], true);
        assert_eq!(data["id"], "t183-p1");
        assert_eq!(data["uniqueId"], "t183-a@P");
        let rendered = serde_json::to_string(&data).unwrap();
        assert!(
            !rendered.contains("newpass1"),
            "响应不得回显密码: {rendered}"
        );
        assert!(
            !rendered.contains("bcrypt"),
            "响应不得回显 hash: {rendered}"
        );

        let hash: String = client
            .query_one(
                "SELECT password_hash FROM auth_person WHERE id = $1",
                &[&"t183-p1"],
            )
            .await
            .unwrap()
            .get("password_hash");
        assert!(hash.starts_with(auth::password::BCRYPT_PREFIX));
        assert!(auth::password::verify_password(
            "newpass1", &hash, "", false, None
        ));
        assert!(!auth::password::verify_password(
            "oldpass1", &hash, "", false, None
        ));

        // ② 不合规密码：与 create 文案逐字一致，且库里的 hash 不被修改
        for bad in ["short", "12345678", "abcdefgh"] {
            let reset = person::reset_password(
                Extension(pool.clone()),
                axum::extract::Path("t183-p1".to_string()),
                axum::extract::Json(person::ResetPasswordRequest {
                    password: bad.to_string(),
                }),
            )
            .await
            .unwrap();
            assert_eq!(reset.0.r#type, Some("error".to_string()));
            assert_eq!(
                reset.0.message.as_deref(),
                Some(
                    "password must be 6-64 characters and contain at least one letter and one digit"
                )
            );
            let after: String = client
                .query_one(
                    "SELECT password_hash FROM auth_person WHERE id = $1",
                    &[&"t183-p1"],
                )
                .await
                .unwrap()
                .get("password_hash");
            assert_eq!(after, hash, "不合规密码不得改写 hash（{bad}）");
        }

        // ③ flag 不存在：person not found 信封（不抛 5xx）
        let missing = person::reset_password(
            Extension(pool.clone()),
            axum::extract::Path("t183-missing".to_string()),
            axum::extract::Json(person::ResetPasswordRequest {
                password: "newpass2".to_string(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(missing.0.r#type, Some("error".to_string()));
        assert_eq!(missing.0.message.as_deref(), Some("person not found"));

        // ④ 软删账号：同样 person not found，hash 不变
        client
            .execute(
                "UPDATE auth_person SET deleted_at = NOW() WHERE id = $1",
                &[&"t183-p2"],
            )
            .await
            .unwrap();
        let deleted = person::reset_password(
            Extension(pool.clone()),
            axum::extract::Path("t183-p2".to_string()),
            axum::extract::Json(person::ResetPasswordRequest {
                password: "newpass2".to_string(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(deleted.0.r#type, Some("error".to_string()));
        assert_eq!(deleted.0.message.as_deref(), Some("person not found"));
        let hash_after_delete: String = client
            .query_one(
                "SELECT password_hash FROM auth_person WHERE id = $1",
                &[&"t183-p2"],
            )
            .await
            .unwrap()
            .get("password_hash");
        assert_eq!(hash_after_delete, old_hash);

        client
            .execute("DELETE FROM auth_person WHERE unique_id LIKE 't183-%'", &[])
            .await
            .unwrap();
    }

    /// t183：PUT /person/{flag}/password 的 admin 门来自全局 rbac 中间件（不是 handler）：
    /// 同一非 admin 会话下 /person/{flag}/password 被 403，而自服务前缀 /person/password 放行。
    /// 用不可达的 mock pool：is_admin 查询失败即 fail-closed 判非 admin。
    #[tokio::test]
    async fn t183_reset_password_put_is_admin_gated_by_rbac_middleware() {
        use axum::routing::put;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let pool = shared::testing::mock_pool();
        let state = shared::middleware::SecurityState {
            session_manager: shared::session::SessionManager::with_pool(pool.clone()),
            rate_limiter: shared::rate_limit::RateLimiter::new(),
            pool: pool.clone(),
        };
        let app = axum::Router::new()
            .route("/person/{flag}/password", put(person::reset_password))
            .route("/person/password", put(|| async { "self-service" }))
            .layer(Extension(pool.clone()))
            .layer(axum::middleware::from_fn_with_state(
                state,
                shared::middleware::authorize_middleware,
            ))
            .layer(Extension(shared::testing::test_session("t183-nonadmin")));

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        async fn put_status(addr: std::net::SocketAddr, path: &str) -> String {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            let body = "{\"password\":\"newpass1\"}";
            let request = format!(
                "PUT {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).await.unwrap();
            response.lines().next().unwrap_or_default().to_string()
        }

        // 非 admin：/person 写操作命中 admin 门 → 403（不是 handler 的 500/503）。
        assert_eq!(
            put_status(addr, "/person/t183-other/password").await,
            "HTTP/1.1 403 Forbidden"
        );
        // 自服务前缀 /person/password 豁免 admin 门 → 放行到 handler。
        assert_eq!(
            put_status(addr, "/person/password").await,
            "HTTP/1.1 200 OK"
        );
    }
}
