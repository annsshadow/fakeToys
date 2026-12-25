// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json, Router,
    extract::{Extension, Path},
    routing::{delete, get, post},
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbBackend,
    EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set, Statement,
};
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub mod dto;
pub mod entities;
pub mod routes;

use crate::dto::data_list_row::DataListRow;
use entities::hotpic;

/// 安全审计（round4-b72）：hotpic 2 把 sea_orm CRUD 真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （`ActiveModel::insert` / `Entity::find_by_id().one()`）之前，杜绝匿名写
/// `hotpic` 表。这些是 sea_orm ORM 写，审计尺子"含写"指标不可见
/// （ORM-blindness，§五 尺子缺陷 28），R7 降但含写不变属预期。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 归属谓词（`$2` = 会话身份）。`application`/`info_id` 两列皆空是部署级全局
/// 热点图（见 `visible_scope`），全局内容只允许管理员写，与 `create_hotpic` /
/// `save_hotpic` 的 admin-only 口径一致；具体键行则本人或管理员可写。
/// `creator` 为 NULL 时不命中（fail-closed）。谓词写进 SQL WHERE，不做先查后判。
fn hotpic_owner_predicate(actor_ph: &str) -> String {
    format!(
        "(\
            (application <> '' OR info_id <> '') AND creator = {actor_ph}\
          ) OR EXISTS(\
            SELECT 1 FROM auth_person p \
              JOIN auth_person_role pr ON pr.person_id = p.id \
              JOIN auth_role r ON r.id = pr.role_id \
             WHERE {} \
               AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)",
        shared::identity::caller_id_is("p", actor_ph)
    )
}

/// 0 行命中时区分 403/404。该读**不参与授权**：判定已由带谓词的写语句完成。
async fn ownership_error(db: &DatabaseConnection, table: &str, id: &str) -> AppError {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1) AS row_exists");
    let stmt = Statement::from_sql_and_values(DbBackend::Postgres, sql, [id.into()]);
    match db.query_one_raw(stmt).await {
        Ok(Some(row)) => match row.try_get::<bool>("", "row_exists") {
            Ok(true) => AppError::Forbidden,
            Ok(false) => AppError::NotFound,
            Err(e) => AppError::internal_with_source(concat!(file!(), ":", line!()), e),
        },
        Ok(None) => AppError::NotFound,
        Err(e) => AppError::internal_with_source(concat!(file!(), ":", line!()), e),
    }
}

// 热图实体
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct HotPic {
    pub id: String,
    pub application: String,
    pub info_id: String,
    pub title: String,
    pub base64: String,
}

/// 获取热图列表
/// 从数据库查询 x_hotpic 表
pub async fn list(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let actor = session.person_unique.clone();
    // R626b: 真父 list 身份盲读全表, 任意视图可读他人热图 base64。
    // 可见范围收敛为: 本人创建 OR 全局行(application 与 info_id 皆空) OR admin。
    // admin 判定与 HOTPIC_OWNER_PREDICATE 同口径(auth_person/role, fail-closed)。
    // t178：管理员身份经 shared::identity 解析（unique_id 优先、跨列碰撞歧义拒绝）。
    let sql = format!(
        r#"SELECT id, application, info_id, title, base64 FROM x_hotpic
        WHERE deleted_at IS NULL AND (
          creator = $1
          OR (application = '' AND info_id = '')
          OR EXISTS(
            SELECT 1 FROM auth_person p
              JOIN auth_person_role pr ON pr.person_id = p.id
              JOIN auth_role r ON r.id = pr.role_id
             WHERE p.id = {}
               AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false
          )
        ) ORDER BY create_time DESC LIMIT 20"#,
        shared::identity::resolve_expr("$1")
    );
    let stmt = Statement::from_sql_and_values(DbBackend::Postgres, sql, [actor.into()]);
    let rows =
        db.0.query_all_raw(stmt)
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| -> Result<Value, AppError> {
            let get = |col: &str| {
                r.try_get::<String>("", col)
                    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))
            };
            let base64 = r
                .try_get::<Option<String>>("", "base64")
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .unwrap_or_default();
            Ok(Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(get("id")?)),
                (
                    "application".to_string(),
                    Value::String(get("application")?),
                ),
                ("infoId".to_string(), Value::String(get("info_id")?)),
                ("title".to_string(), Value::String(get("title")?)),
                ("base64".to_string(), Value::String(base64)),
            ])))
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(ActionResult::success(
        serde_json::to_value(DataListRow {
            count: data.len(),
            data,
        })
        .expect("DataListRow 必须可序列化"),
    )))
}

/// 读路径可见范围：精确键 OR 全局（空键对）。
///
/// `(application, info_id)` 两列皆空 = 部署级全局热点图，在任何 application 视图下可见；
/// 具体键只在自己的视图可见。这里只用 AND/OR 精确比较，不做 LIKE/COALESCE 之类的模糊匹配。
fn visible_scope(application: &str, info_id: &str) -> Condition {
    Condition::any()
        .add(
            Condition::all()
                .add(hotpic::Column::Application.eq(application))
                .add(hotpic::Column::InfoId.eq(info_id)),
        )
        .add(
            Condition::all()
                .add(hotpic::Column::Application.eq(""))
                .add(hotpic::Column::InfoId.eq("")),
        )
}

/// 根据应用和信息ID获取热图
/// 查询 x_hotpic 表中指定应用和信息ID的热图
pub async fn list_by_app_and_info(
    db: Extension<DatabaseConnection>,
    axum::extract::Path((application, info_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let models = hotpic::Entity::find()
        .filter(visible_scope(&application, &info_id))
        .order_by_desc(hotpic::Column::CreateTime)
        .limit(20)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(m.id.clone())),
                (
                    "application".to_string(),
                    Value::String(m.application.clone()),
                ),
                ("infoId".to_string(), Value::String(m.info_id.clone())),
                ("title".to_string(), Value::String(m.title.clone())),
                (
                    "base64".to_string(),
                    Value::String(m.base64.clone().unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(
        serde_json::to_value(DataListRow {
            count: data.len(),
            data,
        })
        .expect("DataListRow 必须可序列化"),
    )))
}

/// 检查热图是否存在
/// 验证指定应用和信息ID的热图是否存在
pub async fn exists_check(
    db: Extension<DatabaseConnection>,
    axum::extract::Path((application, info_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let count: u64 = hotpic::Entity::find()
        .filter(visible_scope(&application, &info_id))
        .count(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = Value::Object(serde_json::Map::from_iter([
        ("allExists".to_string(), Value::Bool(count > 0)),
        (
            "count".to_string(),
            Value::Number(serde_json::Number::from(count)),
        ),
    ]));

    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
pub async fn create(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    let id = uuid::Uuid::new_v4().to_string();
    let application = payload
        .get("application")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let info_id = payload
        .get("infoId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let base64 = payload
        .get("base64")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let active_model = hotpic::ActiveModel {
        id: Set(id.clone()),
        application: Set(application.clone()),
        info_id: Set(info_id.clone()),
        title: Set(title.clone()),
        base64: Set(base64),
        create_time: Set(Some(chrono::Utc::now().naive_utc())),
        deleted_at: Set(None),
    };

    active_model
        .insert(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("application".to_string(), Value::String(application)),
            ("infoId".to_string(), Value::String(info_id)),
            ("title".to_string(), Value::String(title)),
        ]),
    ))))
}

pub async fn delete_by_id(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let actor = session.person_unique;
    let sql = format!(
        "UPDATE x_hotpic SET deleted_at = NOW() WHERE id = $1 AND ({}) \
         AND deleted_at IS NULL RETURNING id",
        hotpic_owner_predicate("$2")
    );
    let stmt =
        Statement::from_sql_and_values(DbBackend::Postgres, sql, [id.clone().into(), actor.into()]);
    let res =
        db.0.execute_raw(stmt)
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if res.rows_affected() == 0 {
        return Err(ownership_error(&db.0, "x_hotpic", &id).await);
    }
    Ok(Json(ActionResult::success(
        serde_json::json!({"success": true}),
    )))
}

/// 创建热图核心实体路由
/// 注册以下路由：
/// - /hotpic/core/entity/list - 热图列表
/// - /hotpic/core/entity/list/by/{application}/{infoId} - 按条件查询
/// - /hotpic/core/entity/exists/check/{application}/{infoId} - 检查存在
/// - /hotpic/core/entity/create - 创建热图
/// - /hotpic/core/entity/delete/{id} - 删除热图
pub fn hotpic_core_entity_router(db: DatabaseConnection) -> Router {
    Router::new()
        .route("/hotpic/core/entity/list", get(list))
        .route(
            "/hotpic/core/entity/list/by/{application}/{infoId}",
            get(list_by_app_and_info),
        )
        .route(
            "/hotpic/core/entity/exists/check/{application}/{infoId}",
            get(exists_check),
        )
        .route("/hotpic/core/entity/create", post(create))
        .route("/hotpic/core/entity/delete/{id}", delete(delete_by_id))
        .layer(Extension(db))
}

#[cfg(test)]
mod security_gate_tests_b72;
#[cfg(test)]
mod security_gate_tests_idor_b4;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(db: DatabaseConnection) -> axum::Router {
    crate::hotpic_core_entity_router(db)
}
