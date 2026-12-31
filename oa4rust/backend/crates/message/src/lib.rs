// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Json, extract::Extension};
use deadpool_postgres::Pool;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use shared::{error::AppError, response::ActionResult};

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_b73;

/// 系统消息发布门禁（安全审计 2026-10 二轮）：x_msg_message 为全员可见的系统
/// 通知，任意登录用户可 INSERT 伪造系统消息 → 仅 admin 可发布。
async fn require_admin(pool: &Pool, session: &shared::session::Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 安全审计（round4-b73）：mark_read 真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （`pool.get()`）之前，杜绝匿名把任意消息标为已读。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

#[derive(Debug, Deserialize)]
pub struct ConsumeListRequest {
    pub consume: String,
    pub count: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMessageRequest {
    pub title: Option<String>,
    pub body: Option<String>,
    pub r#type: Option<String>,
    pub consumer: Option<String>,
}

pub async fn consume_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((consume, count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    // F7：consume 路径参数必须与当前登录人同源（t6 已把前端改为 currentPersonUnique）。
    // require_owner 做 trim().to_lowercase() 归一化比较且 admin 放行，杜绝按固定消费组读到他人消息。
    shared::middleware::require_owner(&pool.0, &sess, &consume).await?;
    let count = shared::response::page_size(count)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xtitle, xbody, xtype, xconsumer, xperson, \"xcreateTime\" FROM x_msg_message WHERE xconsumer = $1 AND xconsumed = false ORDER BY \"xcreateTime\" ASC LIMIT $2",
            &[&consume, &count],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("xtitle").unwrap_or_default()),
                ),
                (
                    "body".to_string(),
                    Value::String(row.get::<_, Option<String>>("xbody").unwrap_or_default()),
                ),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("xtype").unwrap_or_default()),
                ),
                (
                    "consumer".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xconsumer")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("xperson").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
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

pub async fn update_single(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((id, r#type)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query("SELECT xconsumer FROM x_msg_message WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if rows.is_empty() {
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(id)),
                ("type".to_string(), Value::String(r#type)),
                ("updated".to_string(), Value::Bool(false)),
            ]),
        ))));
    }

    // t174：xconsumer 列可空（真库存在 NULL 行，见 mark_read 的 t122 修复注释）。
    // 非 Option 的 String 取会在 NULL 上 panic → 500；空归属也不送归属门
    // （空串只会被 admin 分支放行，等于把数据缺陷洗成放行），与 mark_read
    // 对缺失归属的口径一致：回错误信封，不 500、不 403 误判、不误标记。
    let owner = rows[0]
        .get::<_, Option<String>>("xconsumer")
        .unwrap_or_default();
    if owner.trim().is_empty() {
        return Ok(Json(ActionResult::error("consume not found")));
    }
    shared::middleware::require_owner(&pool, &sess, &owner).await?;

    let updated = !rows.is_empty();
    client
        .execute(
            "UPDATE x_msg_message SET xconsumed = true, is_read = true WHERE xid = $1 AND xconsumer = $2",
            &[&id, &owner],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("type".to_string(), Value::String(r#type)),
            ("updated".to_string(), Value::Bool(updated)),
        ]),
    ))))
}

pub async fn custom_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): Json<CreateMessageRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 系统消息发布仅 admin（安全审计 2026-10 二轮）。
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = Uuid::new_v4().to_string();
    let title = req.title.unwrap_or_default();
    let body = req.body.unwrap_or_default();
    let msg_type = req.r#type.unwrap_or_default();

    let consumer = req.consumer.unwrap_or_default();
    // O24-3 批次 4：`x_msg_message` 的 NOT NULL 列是规范列 id/title/type/consumer/is_read
    // （information_schema 现场确认），旧 SQL 只写 x* 遗留列 → E23502。
    // 规范列与遗留列同值写入，consumer 取请求字段。`id` 是 varchar、`xid` 是 text，
    // 同一个占位符会触发 `inconsistent types deduced`（E42P08），故主键值绑两次。
    let created = client
        .execute(
            "INSERT INTO x_msg_message \
             (id, title, body, type, consumer, xconsumer, is_read, xid, xtitle, xbody, xtype, xconsumed) \
             VALUES ($1, $2, $3, $4, $5, $5, false, $6, $2, $3, $4, false)",
            &[&id, &title, &body, &msg_type, &consumer, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("created".to_string(), Value::Bool(created > 0)),
            ("id".to_string(), Value::String(id)),
            ("title".to_string(), Value::String(title)),
        ]),
    ))))
}

pub async fn mark_read(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query("SELECT xconsumer FROM x_msg_message WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let marked_read = if !rows.is_empty() {
        // t122：xconsumer 列可空（真库存在 NULL 行），按非空 String 取会在 NULL 上崩溃成 500。
        // 空归属不送归属门（空串只会被 admin 分支放行，等于把数据缺陷洗成放行），
        // 与消息消费端点对缺失归属的口径一致：回错误信封，不 500、不 403 误判。
        let owner = rows[0].get::<_, Option<String>>("xconsumer");
        let owner = owner.unwrap_or_default();
        if owner.trim().is_empty() {
            return Ok(Json(ActionResult::error("consume not found")));
        }
        shared::middleware::require_owner(&pool, &sess, &owner).await?;
        client
            .execute(
                "UPDATE x_msg_message SET xconsumed = true, is_read = true WHERE xid = $1 AND xconsumer = $2",
                &[&id, &owner],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            > 0
    } else {
        false
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("markedRead".to_string(), Value::Bool(marked_read)),
        ]),
    ))))
}

pub async fn unread_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(consume): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    // F7：同上，未读数按当前登录人归属统计，禁止读取他人消费组。
    shared::middleware::require_owner(&pool.0, &sess, &consume).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT COUNT(*) as cnt FROM x_msg_message WHERE xconsumer = $1 AND xconsumed = false",
            &[&consume],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let count: i64 = rows[0].get("cnt");

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(count)),
            ),
            ("consumer".to_string(), Value::String(consume)),
        ]),
    ))))
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    routes::router(pool)
}

#[cfg(test)]
mod t6_message_tests {
    #[test]
    fn t740_mark_read_updates_both_canonical_and_legacy_columns() {
        let src = include_str!("lib.rs")
            .split("#[cfg(test)]\nmod t6_message_tests")
            .next()
            .unwrap_or("");
        assert!(
            src.matches("SET xconsumed = true, is_read = true").count() >= 2,
            "mark_read 与 update_single 必须双写规范列 is_read 与遗留列 xconsumed"
        );
    }
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub mod routes;
