// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::{Extension, Path},
    routing::get,
    Json, Router,
};
use sea_orm::{
    ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    QuerySelect,
};
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub mod entities;
pub mod routes;

use entities::message;

/// 会话门：无会话先 401，在任何查询之前。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 收件箱归属：`consume` 是 x_msg_message.consumer（收件人列），私人面不特赦 admin
/// （同 message_assemble_communicate 的 t106/t119 口径）。比较与
/// shared::middleware::require_owner 一致（trim + 小写），不一致即 403。
fn require_session_owner(
    session: Option<Extension<shared::session::Session>>,
    consume: &str,
) -> Result<shared::session::Session, AppError> {
    let sess = require_session(session)?;
    if sess.person_unique.trim().to_lowercase() != consume.trim().to_lowercase() {
        return Err(AppError::Forbidden);
    }
    Ok(sess)
}

/// 获取消息列表
pub async fn list(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let models = message::Entity::find()
        .filter(message::Column::Consumer.eq(&sess.person_unique))
        .order_by_desc(message::Column::CreateTime)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            let mut pairs = vec![
                ("id".to_string(), Value::String(m.id.clone())),
                ("title".to_string(), Value::String(m.title.clone())),
                ("type".to_string(), Value::String(m.r#type.clone())),
                ("consumer".to_string(), Value::String(m.consumer.clone())),
                ("isRead".to_string(), Value::Bool(m.is_read)),
            ];
            if let Some(ref body) = m.body {
                pairs.push(("body".to_string(), Value::String(body.clone())));
            }
            Value::Object(serde_json::Map::from_iter(pairs))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// 按消费类型查询消息
pub async fn list_by_consume(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Path(consume): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session_owner(session, &consume)?;
    let models = message::Entity::find()
        .filter(message::Column::Consumer.eq(&sess.person_unique))
        .order_by_desc(message::Column::CreateTime)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            let mut pairs = vec![
                ("id".to_string(), Value::String(m.id.clone())),
                ("title".to_string(), Value::String(m.title.clone())),
                ("type".to_string(), Value::String(m.r#type.clone())),
                ("consumer".to_string(), Value::String(m.consumer.clone())),
                ("isRead".to_string(), Value::Bool(m.is_read)),
            ];
            if let Some(ref body) = m.body {
                pairs.push(("body".to_string(), Value::String(body.clone())));
            }
            Value::Object(serde_json::Map::from_iter(pairs))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// 获取未读消息数量
pub async fn unread_count(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Path(consume): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session_owner(session, &consume)?;
    let count: u64 = message::Entity::find()
        .filter(message::Column::Consumer.eq(&sess.person_unique))
        .filter(message::Column::IsRead.eq(false))
        .count(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = Value::Object(serde_json::Map::from_iter([
        (
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        ),
        ("consumer".to_string(), Value::String(consume)),
    ]));

    Ok(Json(ActionResult::success(data)))
}

/// 创建消息核心实体路由
pub fn message_core_entity_router(db: DatabaseConnection) -> Router {
    Router::new()
        .route("/message/core/entity/list", get(list))
        .route(
            "/message/core/entity/list/by/{consume}",
            get(list_by_consume),
        )
        .route(
            "/message/core/entity/unread/count/{consume}",
            get(unread_count),
        )
        .layer(Extension(db))
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(db: DatabaseConnection) -> axum::Router {
    crate::message_core_entity_router(db)
}
