// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{extract::Extension, Json};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

#[axum::debug_handler]
pub async fn sync_to_knowledge(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query("SELECT COUNT(*) as cnt FROM x_ai_completion", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let count: i64 = rows[0].get("cnt");

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("synced".to_string(), Value::Bool(count > 0)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(count)),
            ),
            (
                "message".to_string(),
                Value::String("sync completed".to_string()),
            ),
        ]),
    ))))
}

#[axum::debug_handler]
pub async fn app_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, description, status FROM x_ai_app ORDER BY create_time DESC LIMIT 20",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let description: Option<Value> = row
                .get::<_, Option<String>>("description")
                .map(Value::String);
            Value::Object(serde_json::Map::from_iter(
                [
                    ("id".to_string(), Value::String(row.get("id"))),
                    ("name".to_string(), Value::String(row.get("name"))),
                    ("status".to_string(), Value::String(row.get("status"))),
                ]
                .into_iter()
                .chain(
                    description
                        .into_iter()
                        .map(|v| ("description".to_string(), v)),
                ),
            ))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
pub async fn model_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, provider, enabled FROM x_ai_model ORDER BY name LIMIT 20",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("provider".to_string(), Value::String(row.get("provider"))),
                ("enabled".to_string(), Value::Bool(row.get("enabled"))),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[axum::debug_handler]
pub async fn conversation_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R653a：身份盲读真修复。此前无 session 提取、SQL 全表返回含他人 title/user_id，
    // 任一登录者可轮询读取全表对话元数据。无会话一律 401（fail-closed）；
    // 非 admin 仅读本人 user_id 行，admin 保留全表运维视图。
    let Some(sess) = session.as_deref() else {
        return Err(AppError::Unauthorized);
    };
    let is_admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;
    let client = shared::db::acquire(&pool).await?;
    let rows = if is_admin {
        client
            .query(
                "SELECT id, title, user_id, create_time::text AS create_time FROM x_ai_conversation ORDER BY create_time DESC LIMIT 20",
                &[],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                "SELECT id, title, user_id, create_time::text AS create_time FROM x_ai_conversation WHERE user_id = $1 ORDER BY create_time DESC LIMIT 20",
                &[&sess.person_unique],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("title".to_string(), Value::String(row.get("title"))),
                ("userId".to_string(), Value::String(row.get("user_id"))),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}
