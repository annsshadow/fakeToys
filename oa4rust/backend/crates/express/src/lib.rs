// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Json, extract::Extension, extract::Query};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::Value;

use shared::{error::AppError, response::ActionResult};

pub mod batch_query;
pub mod dto;
pub mod routes;

/// 安全审计（round4-b71）：快递订阅真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （`pool.get()`）之前，杜绝匿名写 `x_express_subscribe`（含 body 带入的
/// 任意 callback 地址）。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

pub use batch_query::{
    express_group_list, express_identity_list, express_person_list, express_person_with_identity,
    express_person_with_unit, express_role_list, express_unit_list,
};

#[derive(Debug, Deserialize)]
pub struct ExpressQuery {
    pub code: Option<String>,
    pub company: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ExpressSubscribeRequest {
    pub code: Option<String>,
    pub company: Option<String>,
    pub callback: Option<String>,
}

pub async fn get_express_info(
    pool: Extension<Pool>,
    Query(params): Query<ExpressQuery>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let code = params.code.unwrap_or_default();
    let company = params.company.unwrap_or_default();

    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT \"xtrackingNumber\", xstatus, xcompany FROM x_express_info WHERE \"xtrackingNumber\" = $1 AND xcompany = $2",
            &[&code, &company],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = if rows.is_empty() {
        Value::Object(serde_json::Map::from_iter([
            ("code".to_string(), Value::String(code)),
            ("company".to_string(), Value::String(company)),
            ("status".to_string(), Value::String("not_found".to_string())),
            ("traces".to_string(), Value::Array(vec![])),
        ]))
    } else {
        let row = &rows[0];
        Value::Object(serde_json::Map::from_iter([
            ("code".to_string(), Value::String(code)),
            ("company".to_string(), Value::String(company)),
            (
                "status".to_string(),
                Value::String(row.get::<_, Option<String>>("xstatus").unwrap_or_default()),
            ),
            ("traces".to_string(), Value::Array(vec![])),
        ]))
    };

    Ok(Json(ActionResult::success(data)))
}

pub async fn list_express_companies(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xcode, xname FROM x_express_company ORDER BY xname LIMIT 50",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let companies: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "code".to_string(),
                    Value::String(row.get::<_, Option<String>>("xcode").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("xname").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(companies.len() as i64)),
            ),
            ("data".to_string(), Value::Array(companies)),
        ]),
    ))))
}

pub async fn subscribe_express(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<ExpressSubscribeRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let code = payload.code.unwrap_or_default();
    let company = payload.company.unwrap_or_default();
    let callback = payload.callback.unwrap_or_default();
    // 请求校验（O10）：快递单号/公司为空属于请求缺陷，400 指认字段；
    // 不能放行进 DB 靠约束炸成 500。
    if code.is_empty() {
        return Err(AppError::BadRequest("code（快递单号）必填".into()));
    }
    if company.is_empty() {
        return Err(AppError::BadRequest("company（快递公司）必填".into()));
    }

    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            // id 列 NOT NULL 无默认值（曾漏写 → 23502 → 500，O10 实证）；与 xid 同值。
            // xid 是行身份（与 id 同值），不是人员键；订阅归属写 creator_person（会话身份），
            // 读端 list_express_subscribes 据此只返回本人订阅。
            "INSERT INTO x_express_subscribe (id, xid, \"xtrackingNumber\", xcompany, xcallback, creator_person, create_time, update_time) VALUES ($1, $1, $2, $3, $4, $5, NOW(), NOW())",
            &[&id, &code, &company, &callback, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("code".to_string(), Value::String(code)),
            ("company".to_string(), Value::String(company)),
            ("callback".to_string(), Value::String(callback)),
            ("subscribed".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// 快递订阅读端（t17）：只返回会话本人的订阅。
///
/// 归属键是 creator_person（订阅时写入的会话身份）；xid 只是行身份（与 id 同值），
/// 不能当人员键用。空集合返回空数组，绝不返回全表。
pub async fn list_express_subscribes(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;

    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, \"xtrackingNumber\", xcompany, xcallback, create_time::text FROM x_express_subscribe WHERE creator_person = $1 AND deleted_at IS NULL ORDER BY create_time DESC NULLS LAST, id",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let subscribes: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get::<_, String>("id"))),
                (
                    "code".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xtrackingNumber")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "company".to_string(),
                    Value::String(row.get::<_, Option<String>>("xcompany").unwrap_or_default()),
                ),
                (
                    "callback".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcallback")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    row.get::<_, Option<String>>("create_time")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(subscribes.len() as i64)),
            ),
            ("data".to_string(), Value::Array(subscribes)),
        ]),
    ))))
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    routes::router(pool)
}

#[cfg(test)]
mod security_gate_tests_b71;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
