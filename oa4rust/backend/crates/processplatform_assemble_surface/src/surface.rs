// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub async fn get_surface(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT id, name, category, content, version, creator, create_time, update_time \
             FROM x_process_surface WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|_| AppError::NotFound)?;
    require_actor_opt(
        &pool.0,
        &sess,
        row.get::<_, Option<String>>("creator").as_deref(),
    )
    .await?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "name".to_string(),
            Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
        ),
        (
            "category".to_string(),
            Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
        ),
        ("content".to_string(), {
            let content_str: Option<String> = row.get("content");
            content_str
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(Value::Null)
        }),
        (
            "version".to_string(),
            Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
        ),
        (
            "creator".to_string(),
            Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
        ),
        (
            "createTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("create_time")
                    .unwrap_or_default(),
            ),
        ),
        (
            "updateTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("update_time")
                    .unwrap_or_default(),
            ),
        ),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[allow(non_snake_case)]
pub async fn create_surface(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<CreateSurfaceRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A2-F11 + A3-N9：流程应用表面为设计元数据（原硬编码 `creator='system'` 冒名）
    // ⇒ 收 admin 门（无会话 401 / 非 admin 403），creator 改取会话登录人。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    require_admin_opt(&pool.0, Some(&sess)).await?;
    let client = shared::db::acquire(&pool).await?;
    let name = req.name.unwrap_or_default();
    if name.trim().is_empty() {
        return Ok(Json(ActionResult::error("name is required")));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let category = req
        .category
        .unwrap_or_else(|| "processplatform".to_string());
    let content = req
        .content
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    let version = "1.0".to_string();
    let creator = sess.person_unique.clone();

    let content_str = serde_json::to_string(&content)
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    client
        .execute(
            "INSERT INTO x_process_surface (id, name, category, content, version, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4::jsonb, $5, $6, NOW(), NOW())",
            &[&id, &name, &category, &content_str, &version, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(name)),
        ("category".to_string(), Value::String(category)),
        ("version".to_string(), Value::String(version)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[allow(non_snake_case)]
pub async fn list_surfaces(
    pool: Extension<Pool>,
    axum::extract::Path(category): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, category, version, creator, create_time, update_time \
             FROM x_process_surface WHERE category = $1 ORDER BY create_time DESC",
            &[&category],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("update_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn preview_surface(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, category, content, creator FROM x_process_surface WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if let Some(row) = row.as_ref() {
        require_actor_opt(
            &pool.0,
            &sess,
            row.get::<_, Option<String>>("creator").as_deref(),
        )
        .await?;
    }

    match row {
        Some(row) => {
            let content_str: Option<String> = row.get("content");
            let html = content_str
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .map(|v| {
                    v.get("html").cloned().unwrap_or(Value::String(
                        "<div>Process Platform Preview</div>".to_string(),
                    ))
                })
                .unwrap_or(Value::String(
                    "<div>Process Platform Preview</div>".to_string(),
                ));

            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(row.get("id"))),
                    (
                        "preview_url".to_string(),
                        Value::String(format!("/preview/{}", id)),
                    ),
                    ("html".to_string(), html),
                ]),
            ))))
        }
        None => Ok(Json(ActionResult::error("surface not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn publish_surface(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：表面发布按 id 改状态，收 admin 门。
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_process_surface SET version = $1, update_time = NOW() WHERE id = $2",
            &[&"published", &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("surface not found")));
    }

    let row = client
        .query_one(
            "SELECT id, name, category, content, version, creator, create_time, update_time \
             FROM x_process_surface WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "name".to_string(),
            Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
        ),
        (
            "category".to_string(),
            Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
        ),
        ("content".to_string(), {
            let content_str: Option<String> = row.get("content");
            content_str
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(Value::Null)
        }),
        (
            "version".to_string(),
            Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
        ),
        (
            "creator".to_string(),
            Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
        ),
        (
            "createTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("create_time")
                    .unwrap_or_default(),
            ),
        ),
        (
            "updateTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("update_time")
                    .unwrap_or_default(),
            ),
        ),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[allow(non_snake_case)]
pub async fn delete_surface(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：表面物理删按 id，收 admin 门。
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, category, version, creator, create_time, update_time FROM x_process_surface WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM x_process_surface WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("surface not found")));
    }

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "version".to_string(),
                    Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("update_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("surface not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn save_surface(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(content): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：表面内容按 id 覆写，收 admin 门（无会话 401 / 非 admin 403）。
    require_admin_opt(&pool.0, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let content_str = serde_json::to_string(&content)
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute(
            // O24-3 批次 2：`content` 真实类型是 TEXT（information_schema 现场确认）。
            // 旧 SQL 的 `$1::jsonb` 会把参数推断成 JSONB，而 Rust 侧绑定 String
            // → ToSql WrongType；写成 `$1::text` 即可原样存 JSON 文本。
            "UPDATE x_process_surface SET content = $1::text, update_time = NOW() WHERE id = $2",
            &[&content_str, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("surface not found")));
    }

    let row = client
        .query_one(
            "SELECT id, name, category, content, version, creator, create_time, update_time \
             FROM x_process_surface WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "name".to_string(),
            Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
        ),
        (
            "category".to_string(),
            Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
        ),
        ("content".to_string(), {
            let content_str: Option<String> = row.get("content");
            content_str
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(Value::Null)
        }),
        (
            "version".to_string(),
            Value::String(row.get::<_, Option<String>>("version").unwrap_or_default()),
        ),
        (
            "creator".to_string(),
            Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
        ),
        (
            "createTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("create_time")
                    .unwrap_or_default(),
            ),
        ),
        (
            "updateTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("update_time")
                    .unwrap_or_default(),
            ),
        ),
    ]));

    Ok(Json(ActionResult::success(result)))
}
#[derive(Debug, Deserialize)]
pub struct CreateSurfaceRequest {
    pub name: Option<String>,
    pub template: Option<String>,
    pub category: Option<String>,
    pub content: Option<Value>,
}
