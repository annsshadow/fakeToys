// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{extract::Extension, routing::get, Json, Router};
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait, QueryFilter,
    QueryOrder, QuerySelect, Statement,
};
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub mod entities;
pub mod routes;

/// 会话门：无有效会话 → 401。置于首个 DB 访问之前。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 管理员判定：与 shared::middleware::is_admin 同 SQL（unique_id 或 id 命中 admin
/// 角色，角色未删且未停用）。本 crate 只有 SeaORM 连接无 deadpool Pool，就地实现；
/// 查询失败按非管理员处理（fail-closed）。
async fn is_admin_db(db: &DatabaseConnection, person_unique: &str) -> bool {
    let row = db
        .query_one(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT EXISTS(SELECT 1 FROM auth_person p \
               LEFT JOIN auth_person_role pr ON pr.person_id = p.id \
               LEFT JOIN auth_role r ON r.id = pr.role_id \
               WHERE (p.unique_id = $1 OR p.id = $1) \
                 AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false) AS is_admin",
            vec![person_unique.into()],
        ))
        .await;
    match row {
        Ok(Some(row)) => row.try_get::<bool>("", "is_admin").unwrap_or(false),
        _ => false,
    }
}

// AI 应用实体 - 存储 AI 应用的基本信息
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct AiApp {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub status: String,
}

// AI 模型实体 - 存储 AI 模型配置信息
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct AiModel {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub enabled: bool,
}

// AI 对话实体 - 存储对话记录
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct AiConversation {
    pub id: String,
    pub title: String,
    pub user_id: String,
    pub create_time: String,
}

/// 获取 AI 应用列表
/// 从数据库查询 x_ai_app 表，返回应用列表
pub async fn app_list(
    db: Extension<DatabaseConnection>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let models = entities::ai_app::Entity::find()
        .order_by_desc(entities::ai_app::Column::CreateTime)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            let mut map = serde_json::Map::from_iter([
                ("id".to_string(), Value::String(m.id.clone())),
                ("name".to_string(), Value::String(m.name.clone())),
                ("status".to_string(), Value::String(m.status.clone())),
            ]);
            if let Some(description) = &m.description {
                map.insert(
                    "description".to_string(),
                    Value::String(description.clone()),
                );
            }
            Value::Object(map)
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

/// 获取 AI 模型列表
/// 从数据库查询 x_ai_model 表，返回模型列表
pub async fn model_list(
    db: Extension<DatabaseConnection>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let models = entities::ai_model::Entity::find()
        .order_by_asc(entities::ai_model::Column::Name)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(m.id.clone())),
                ("name".to_string(), Value::String(m.name.clone())),
                ("provider".to_string(), Value::String(m.provider.clone())),
                ("enabled".to_string(), Value::Bool(m.enabled)),
            ]))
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

/// 获取 AI 对话列表
/// 从数据库查询 x_ai_conversation 表，返回对话列表
pub async fn conversation_list(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let admin = is_admin_db(&db.0, &sess.person_unique).await;
    let mut query = entities::ai_conversation::Entity::find();
    if !admin {
        query = query.filter(entities::ai_conversation::Column::UserId.eq(&sess.person_unique));
    }
    let models = query
        .order_by_desc(entities::ai_conversation::Column::CreateTime)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(m.id.clone())),
                ("title".to_string(), Value::String(m.title.clone())),
                ("userId".to_string(), Value::String(m.user_id.clone())),
                (
                    "createTime".to_string(),
                    Value::String(m.create_time.map(|dt| dt.to_string()).unwrap_or_default()),
                ),
            ]))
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

/// 创建 AI 核心实体路由
/// 注册以下路由：
/// - /api/ai/core/entity/app/list - 应用列表
/// - /api/ai/core/entity/model/list - 模型列表
/// - /api/ai/core/entity/conversation/list - 对话列表
pub fn ai_core_entity_router(db: DatabaseConnection) -> Router {
    Router::new()
        .route("/api/ai/core/entity/app/list", get(app_list))
        .route("/api/ai/core/entity/model/list", get(model_list))
        .route(
            "/api/ai/core/entity/conversation/list",
            get(conversation_list),
        )
        .layer(Extension(db))
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(db: DatabaseConnection) -> axum::Router {
    crate::ai_core_entity_router(db)
}
