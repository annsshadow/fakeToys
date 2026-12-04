// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code, non_snake_case)]
use axum::{
    extract::{Extension, Path},
    Json, Router,
};
use chrono::Utc;
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{
    error::AppError,
    middleware::is_admin,
    response::{row_opt_json, ActionResult},
    session::Session,
};
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

pub const API_BASE: &str = "/api/bbs_assemble_control";
pub mod routes;

/// plan002 U2 — o2server 端点全量闭合（106 条对齐）新增实现。
pub mod u2;

/// 会话存在档门：无会话（Option<Extension<Session>> = None）→ 401。
fn require_session(session: Option<Extension<Session>>) -> Result<Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_u2;

thread_local! {
    static TOKEN_STORE: Mutex<HashMap<String, String>> = Mutex::new(HashMap::new());
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub credential: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateTopicRequest {
    // mobile/o2 前端发 camelCase（轮76 new.vue forumId），snake 同收双向兼容。
    #[serde(alias = "forumId")]
    pub forum_id: Option<String>,
    #[serde(alias = "sectionId")]
    pub section_id: Option<String>,
    #[serde(alias = "authorId")]
    pub author_id: Option<String>,
    pub title: Option<String>,
    pub content: Option<String>,
    pub creator: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateReplyRequest {
    #[serde(alias = "subjectId")]
    pub subject_id: Option<String>,
    #[serde(alias = "topicId")]
    pub topic_id: Option<String>,
    #[serde(alias = "authorId")]
    pub author_id: Option<String>,
    pub content: Option<String>,
    pub creator: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ForumRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub sort: i32,
    pub creator: String,
    pub create_time: String,
}

#[derive(Debug, Serialize)]
pub struct TopicRow {
    pub id: String,
    pub forum_id: String,
    pub title: String,
    pub content: String,
    pub creator: String,
    pub create_time: String,
    // R126: BBS主列表计数键——前端 BBSForum.vue:97-98/:154-155 读 camelCase 的 replyCount/viewCount
    #[serde(rename = "replyCount")]
    pub reply_count: i32,
    #[serde(rename = "viewCount")]
    pub view_count: i32,
    // R194: BBS主列表卡片精华/置顶标签——前端 BBSForum.vue:85 读 creamed、:86 读 isTop
    #[serde(rename = "creamed")]
    pub is_cream: bool,
    #[serde(rename = "isTop")]
    pub is_top: bool,
}

#[derive(Debug, Serialize)]
pub struct ReplyRow {
    pub id: String,
    pub topic_id: String,
    pub content: String,
    pub creator: String,
    pub create_time: String,
}

fn row_to_forum(row: &deadpool_postgres::tokio_postgres::Row) -> ForumRow {
    ForumRow {
        id: row.get("id"),
        name: row.get("name"),
        description: row
            .get::<_, Option<String>>("description")
            .unwrap_or_default(),
        sort: row.get::<_, Option<i32>>("sort").unwrap_or(0),
        creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
        create_time: row
            .get::<_, Option<String>>("create_time")
            .unwrap_or_default(),
    }
}

fn row_to_topic(row: &deadpool_postgres::tokio_postgres::Row) -> TopicRow {
    TopicRow {
        id: row.get("id"),
        // forum_id / content 在 x_bbs_topic 中可空（见 033/067 迁移），非 Option 读取遇
        // NULL 会 panic——与同函数 creator / create_time 的可空读法对齐。
        forum_id: row.get::<_, Option<String>>("forum_id").unwrap_or_default(),
        title: row.get("title"),
        content: row.get::<_, Option<String>>("content").unwrap_or_default(),
        creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
        create_time: row
            .get::<_, Option<String>>("create_time")
            .unwrap_or_default(),
        // R126: try_get 双容错——缺列(Err)/NULL(Err)均归 0，兼容未补列的其余调用点
        reply_count: row.try_get::<_, i32>("reply_count").unwrap_or(0),
        view_count: row.try_get::<_, i32>("view_count").unwrap_or(0),
        // R194: try_get bool 双容错——缺列(Err)/NULL(Err)均归 false，兼容未补列调用点
        is_cream: row.try_get::<_, bool>("is_cream").unwrap_or(false),
        is_top: row.try_get::<_, bool>("is_top").unwrap_or(false),
    }
}

fn row_to_reply(row: &deadpool_postgres::tokio_postgres::Row) -> ReplyRow {
    ReplyRow {
        id: row.get("id"),
        // topic_id 在 x_bbs_reply 中可空，非 Option 读取遇 NULL 会 panic（对齐 creator / create_time）
        topic_id: row.get::<_, Option<String>>("topic_id").unwrap_or_default(),
        content: row.get("content"),
        creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
        create_time: row
            .get::<_, Option<String>>("create_time")
            .unwrap_or_default(),
    }
}

fn verify_person_password(plain: &str, stored: &str) -> bool {
    // 安全审计（2026-10）：委托 auth::password 统一校验。bcrypt 前缀走 bcrypt；
    // 遗留 MD5/DES 仅在 AUTH_LEGACY_COMPAT 开启（legacy_compat=true）时接受，
    // 默认关闭即 fail-closed，杜绝本模块绕过 auth 主链路的无盐 MD5 登录。
    auth::password::verify_password(
        plain,
        stored,
        "",
        auth::password::legacy_compat_from_env(),
        None,
    )
}

fn now_iso() -> String {
    Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn get_control_config(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_one(
            "SELECT enabled, max_forum_count, allow_anonymous FROM x_bbs_assemble_control_config LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = Value::Object(serde_json::Map::from_iter([
        (
            "enabled".to_string(),
            Value::Bool(row.get::<_, Option<bool>>("enabled").unwrap_or(false)),
        ),
        (
            "maxForumCount".to_string(),
            Value::Number(serde_json::Number::from(
                row.get::<_, i32>("max_forum_count"),
            )),
        ),
        (
            "allowAnonymous".to_string(),
            Value::Bool(
                row.get::<_, Option<bool>>("allow_anonymous")
                    .unwrap_or(false),
            ),
        ),
    ]));

    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_control_sections(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, enabled FROM x_bbs_assemble_control_section ORDER BY sort LIMIT 100",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let sections: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                (
                    "enabled".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("enabled").unwrap_or(false)),
                ),
            ]))
        })
        .collect();

    let total_sections = sections.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(sections),
        total_sections as i64,
        0,
    )))
}

// ── 版块发布/管理写路由（W14 x_component_ForumSection）──────────────────────
// x_bbs_assemble_control_section 无 deleted_at 列 → 硬删（shared::crud 惯例，
// 表/列白名单静态、值全 $N 占位符防注入）；creator 缺省取会话登录人。
fn section_create_spec() -> shared::CrudSpec {
    shared::CrudSpec {
        table: "x_bbs_assemble_control_section",
        columns: &[("name", "name"), ("creator", "creator")],
        soft_delete: false,
    }
}
fn section_update_spec() -> shared::CrudSpec {
    shared::CrudSpec {
        table: "x_bbs_assemble_control_section",
        columns: &[("name", "name")],
        soft_delete: false,
    }
}

#[axum::debug_handler]
pub async fn section_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：版块为管理元数据（与 section_delete 同口径），写入收 admin 门
    // （无会话 401 / 非 admin 403）。此前任意登录人可建版块且可冒填 creator。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let mut obj = match body.0 {
        Value::Object(o) => o,
        _ => serde_json::Map::new(),
    };
    if obj
        .get("creator")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .is_none_or(|s| s.is_empty())
    {
        obj.insert(
            "creator".to_string(),
            Value::String(sess.person_unique.clone()),
        );
    }
    // R318 跨端桥接：PC 版块须对 H5 发帖 picker（读 x_bbs_forum）可见。
    // forum id 与 section id 保持一致，topic 按 forum_id 归档才不会错归属。
    // crud_create 内部自取连接，无法并入同一事务；forum 写入失败时补偿硬删 section，
    // 避免『section 建成但 forum 缺失』半状态，且 id 固定不产生重复 forum。
    let bridged_name = obj
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let bridged_creator = obj
        .get("creator")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let id = shared::crud_create(&pool, &section_create_spec(), &Value::Object(obj)).await?;
    let bridge_result = async {
        let client = shared::db::acquire(&pool).await?;
        client
            .execute(
                "INSERT INTO x_bbs_forum (id, name, description, creator, create_time) VALUES ($1, $2, $3, $4, NOW())",
                &[&id, &bridged_name, &String::new(), &bridged_creator],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        Ok::<(), AppError>(())
    }
    .await;
    if bridge_result.is_err() {
        if let Ok(client) = shared::db::acquire(&pool).await {
            let _ = client
                .execute(
                    "DELETE FROM x_bbs_assemble_control_section WHERE id = $1",
                    &[&id],
                )
                .await;
        }
        return bridge_result.map(|_| unreachable!());
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

#[axum::debug_handler]
pub async fn section_update(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // A3-N9：版块为管理元数据（与 section_delete 同口径），写入收 admin 门。
    // 此前本 handler 连会话都不取，任意登录人可改任意版块名。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let saved = shared::crud_save(&pool, &section_update_spec(), &id, &body.0).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("saved".to_string(), Value::Bool(saved)),
        ]),
    ))))
}

#[axum::debug_handler]
pub async fn section_delete(
    pool: Extension<Pool>,
    session: Extension<Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 版块管理=admin 动作（与 assemble/control 删除族同口径）
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    // R320 对称删除：section 与 t98 桥接写入的 x_bbs_forum 同 id，必须在同一
    // 事务内一起删除，杜绝「section 删了、forum 还在 H5 picker 可见」半状态。
    // crud_delete 内部自取连接无法并入事务，这里用同口径白名单静态 SQL + $1 占位。
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    let deleted_rows = tx
        .execute(
            "DELETE FROM x_bbs_assemble_control_section WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // 同 id 软删桥接 forum；历史无桥接 forum 的 section 此处 affected=0 属正常，不误判。
    let _forum_rows = tx
        .execute(
            "UPDATE x_bbs_forum SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let deleted = deleted_rows > 0;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(deleted)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn update_control_config(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R7 收口（第五十一批）：BBS 控制配置为无归属系统数据，写入收管理员档
    //（无会话 401 / 非管理员 403，查管理员角色对不可用库 fail-closed）。门在取连接之前，离线即证。
    let Some(Extension(sess)) = session else {
        return Err(AppError::Unauthorized);
    };
    if !is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;

    let enabled = body
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    // 实列 `max_forum_count` 是 `integer`（information_schema 现场），绑 `i64` 会
    // `ToSql(1) WrongType { Int4, i64 }`；按列真实类型收窄到 i32。
    let max_forum_count_i64 = body
        .get("maxForumCount")
        .and_then(|v| v.as_i64())
        .unwrap_or(1000);
    let max_forum_count = i32::try_from(max_forum_count_i64).unwrap_or(1000);
    let allow_anonymous = body
        .get("allowAnonymous")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let rows_affected = client
        .execute(
            "UPDATE x_bbs_assemble_control_config SET enabled = $1, max_forum_count = $2, allow_anonymous = $3 WHERE id = (SELECT id FROM x_bbs_assemble_control_config ORDER BY create_time LIMIT 1)",
            &[&enabled, &max_forum_count, &allow_anonymous],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("updated".to_string(), Value::Bool(rows_affected > 0)),
            ("config".to_string(), body.0),
        ]),
    ))))
}

/// GET /api/bbs/assemble/control/forum/list
#[allow(non_snake_case)]
pub async fn list_forums(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, description, sort, creator, create_time::text FROM x_bbs_forum WHERE deleted_at IS NULL ORDER BY sort ASC LIMIT 100",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(row_to_forum)
        .map(|f| serde_json::to_value(f).unwrap())
        .collect();

    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// GET /api/bbs/assemble/control/forum/{id}
#[allow(non_snake_case)]
pub async fn get_forum(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, description, sort, creator, create_time::text FROM x_bbs_forum WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(
            serde_json::to_value(row_to_forum(&row)).unwrap(),
        ))),
        None => Ok(Json(ActionResult::error("forum not found"))),
    }
}

/// POST /api/bbs/assemble/control/topic/create
#[allow(non_snake_case)]
pub async fn create_topic(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    axum::extract::Json(req): Json<CreateTopicRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let forum_id = req.forum_id.clone().unwrap_or_default();
    let title = req.title.unwrap_or_default();
    let content = req.content.unwrap_or_default();
    // creator/author 以会话登录人为事实源：客户端传值可伪造归属（冒名发帖）
    let creator = sess.person_unique.clone();
    // x_bbs_topic.author_id/section_id 为 NOT NULL（无默认）：author 缺省回退 creator，
    // section 缺省回退 forum_id（版块维度），杜绝 500。
    let author_id = req.author_id.clone().unwrap_or_else(|| creator.clone());
    // W-b8：非管理员冒名发帖（author_id 与会话人不一致）→ 403，不再静默改写归属。
    if author_id != creator && !is_admin(&pool, &sess.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let section_id = req
        .section_id
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| forum_id.clone());

    client
        .execute(
            "INSERT INTO x_bbs_topic (id, forum_id, title, content, creator, author_id, section_id, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())",
            &[&id, &forum_id, &title, &content, &creator, &author_id, &section_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("forumId".to_string(), Value::String(forum_id)),
        ("title".to_string(), Value::String(title)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

/// GET /api/bbs/assemble/control/topic/list/{forumId}
#[allow(non_snake_case)]
pub async fn list_topics_by_forum(
    pool: Extension<Pool>,
    axum::extract::Path(forum_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic WHERE forum_id = $1 AND deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT 100",
            &[&forum_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();

    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// POST /api/bbs/assemble/control/reply/create
#[allow(non_snake_case)]
pub async fn create_reply(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): Json<CreateReplyRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    // x_bbs_reply.subject_id/author_id 为 NOT NULL（无默认）。subjectId/topicId 同义，
    // 归一到 subject 并双写 topic_id（回复列表按 topic_id 过滤）；作者缺省取登录人。
    let subject_id = req
        .subject_id
        .clone()
        .or_else(|| req.topic_id.clone())
        .unwrap_or_default();
    let creator = req
        .creator
        .clone()
        .or_else(|| req.author_id.clone())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| sess.person_unique.clone());

    client
        .execute(
            "INSERT INTO x_bbs_reply (id, subject_id, author_id, topic_id, content, creator, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW())",
            &[&id, &subject_id, &creator, &subject_id, &req.content.clone().unwrap_or_default(), &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("topicId".to_string(), Value::String(subject_id)),
    ]));

    Ok(Json(ActionResult::success(result)))
}

pub fn bbs_assemble_control_router(pool: Pool) -> Router {
    routes::router(pool)
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::bbs_assemble_control_router(pool)
}

#[allow(non_snake_case)]
pub async fn forum_view_all(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, description, sort, creator, create_time::text FROM x_bbs_forum WHERE deleted_at IS NULL ORDER BY sort ASC LIMIT 100",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(row_to_forum)
        .map(|f| serde_json::to_value(f).unwrap())
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn forum_id(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, description, sort, creator, create_time::text FROM x_bbs_forum WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(
            serde_json::to_value(row_to_forum(&row)).unwrap(),
        ))),
        None => Ok(Json(ActionResult::error("forum not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn mobile_view_all(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT 20",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn permission_replyPublishable_subjectId(
    pool: Extension<Pool>,
    Path(subject_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id FROM x_bbs_topic WHERE id = $1 AND deleted_at IS NULL",
            &[&subject_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let publishable = row.is_some();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("replyPublishable".to_string(), Value::Bool(publishable))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn permission_subjectPublishable_sectionId(
    pool: Extension<Pool>,
    Path(section_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let section_exists = client
        .query_opt(
            "SELECT 1 FROM x_bbs_section WHERE id = $1 AND deleted_at IS NULL",
            &[&section_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "subjectPublishable".to_string(),
            Value::Bool(section_exists),
        )]),
    ))))
}

#[allow(non_snake_case)]
pub async fn reply_filter_list_page_page_count_count(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;

    let rows = client
        .query(
            "SELECT id, topic_id, content, creator, create_time::text FROM x_bbs_reply WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT $2 OFFSET $1",
            &[&offset, &count],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(row_to_reply)
        .map(|r| serde_json::to_value(r).unwrap())
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn reply_list_sub_id(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, topic_id, content, creator, create_time::text FROM x_bbs_reply WHERE topic_id = $1 AND deleted_at IS NULL ORDER BY create_time ASC LIMIT 100",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(row_to_reply)
        .map(|r| serde_json::to_value(r).unwrap())
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn subject_view_id(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(
            serde_json::to_value(row_to_topic(&row)).unwrap(),
        ))),
        None => Ok(Json(ActionResult::error("subject not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn subject_top_sectionId(
    pool: Extension<Pool>,
    Path(section_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic WHERE forum_id = $1 AND is_top = true AND deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT 100",
            &[&section_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn permission_section_sectionId(
    pool: Extension<Pool>,
    Path(section_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let section_exists = client
        .query_opt(
            "SELECT 1 FROM x_bbs_section WHERE id = $1 AND deleted_at IS NULL",
            &[&section_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("publishable".to_string(), Value::Bool(section_exists)),
            ("replyPublishable".to_string(), Value::Bool(section_exists)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn permission_subject_subjectId(
    pool: Extension<Pool>,
    Path(subject_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let topic_exists = client
        .query_opt(
            "SELECT 1 FROM x_bbs_topic WHERE id = $1 AND deleted_at IS NULL",
            &[&subject_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .is_some();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("editable".to_string(), Value::Bool(topic_exists)),
            ("deletable".to_string(), Value::Bool(topic_exists)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn section_viewforum_forumId(
    pool: Extension<Pool>,
    Path(forum_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, forum_id, sort, description FROM x_bbs_section WHERE forum_id = $1 AND deleted_at IS NULL ORDER BY sort LIMIT 100",
            &[&forum_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(row.get("id")));
            map.insert("name".to_string(), Value::String(row.get("name")));
            map.insert("forumId".to_string(), Value::String(row.get("forum_id")));
            map.insert(
                "sort".to_string(),
                Value::Number(serde_json::Number::from(
                    row.get::<_, Option<i32>>("sort").unwrap_or(0),
                )),
            );
            if let Some(val) = row_opt_json::<String>(row, "description") {
                map.insert("description".to_string(), val);
            }
            Value::Object(map)
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn delete_forum(
    pool: Extension<Pool>,
    session: Extension<Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // assemble/control 侧删除=管理面板动作（BBSForum.vue 与禁言/角色并列），
    // 任何登录人可调=越权管理面 → admin 门禁
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute(
            "UPDATE x_bbs_forum SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(rows_affected > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn delete_reply(
    pool: Extension<Pool>,
    session: Extension<Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute(
            "UPDATE x_bbs_reply SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(rows_affected > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn delete_subject(
    pool: Extension<Pool>,
    session: Extension<Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute(
            "UPDATE x_bbs_topic SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(rows_affected > 0))]),
    ))))
}

// —— assemble/control 侧 delete/{forum,reply,subject}：前端 BBSForum.vue 以
// `api.post(url, { id })` 携 JSON 体调用（无路径参数），故这些路由须从体读 id，
// 而非 Path（0 槽路由 + Path handler 恒 arity-500）。Path 版保留给 core/entity/{id}。
fn body_id(body: &Value) -> String {
    body.get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

#[allow(non_snake_case)]
pub async fn delete_forum_body(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::Json(body): axum::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let id = body_id(&body);
    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute(
            "UPDATE x_bbs_forum SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(rows_affected > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn delete_reply_body(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::Json(body): axum::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let id = body_id(&body);
    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute(
            "UPDATE x_bbs_reply SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(rows_affected > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn delete_subject_body(
    pool: Extension<Pool>,
    session: Extension<Session>,
    axum::Json(body): axum::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let id = body_id(&body);
    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute(
            "UPDATE x_bbs_topic SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(rows_affected > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn list_reply_filter(
    pool: Extension<Pool>,
    // 该路由（list/reply/filter）无路径参数，此前却声明 Path((page,count))，
    // 导致每次调用都在提取阶段失败（路由形同虚设）。改为可选 query 参数。
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let page: i64 = q.get("page").and_then(|v| v.parse().ok()).unwrap_or(1);
    let count: i64 = q.get("count").and_then(|v| v.parse().ok()).unwrap_or(200);
    let subject_id = q.get("subjectId").map(|s| s.as_str()).unwrap_or("");
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = if subject_id.is_empty() {
        client
            .query(
                "SELECT id, topic_id, content, creator, create_time::text FROM x_bbs_reply \
                 WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT $1 OFFSET $2",
                &[&count, &offset],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                "SELECT id, topic_id, content, creator, create_time::text FROM x_bbs_reply \
                 WHERE deleted_at IS NULL AND topic_id = $1 \
                 ORDER BY create_time::timestamp DESC LIMIT $2 OFFSET $3",
                &[&subject_id, &count, &offset],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_reply WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_reply)
        .map(|r| serde_json::to_value(r).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn list_topics_creamed(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND is_cream = true ORDER BY create_time::timestamp DESC \
             LIMIT $1 OFFSET $2",
            &[&count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_cream = true",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn list_topics_recommended(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND is_recommend = true ORDER BY create_time::timestamp DESC \
             LIMIT $1 OFFSET $2",
            &[&count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_recommend = true",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn list_subjects_filtered(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic \
             WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT $1 OFFSET $2",
            &[&count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn list_subjects_index(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND is_top = true ORDER BY create_time::timestamp DESC \
             LIMIT $1 OFFSET $2",
            &[&count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_top = true",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn list_subjects_recommended_index(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND is_recommend = true ORDER BY create_time::timestamp DESC \
             LIMIT $1 OFFSET $2",
            &[&count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_recommend = true",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn login(
    pool: Extension<Pool>,
    body: axum::extract::Json<LoginRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let credential = body.credential.trim();
    let password = body.password.trim();
    if credential.is_empty() || password.is_empty() {
        return Ok(Json(ActionResult::error("invalid credentials")));
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, unique_id, name, password_hash, locked FROM auth_person \
             WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("invalid credentials")));
    };
    if row.get::<_, bool>("locked") {
        return Ok(Json(ActionResult::error("invalid credentials")));
    }
    let password_hash: String = row.get("password_hash");
    if !verify_person_password(password, &password_hash) {
        return Ok(Json(ActionResult::error("invalid credentials")));
    }
    let person_id: String = row.get("id");
    let person_unique: String = row.get("unique_id");
    let person_name: String = row.get("name");
    let role_rows = client
        .query(
            "SELECT r.name FROM auth_role r JOIN auth_person_role pr ON r.id = pr.role_id \
             WHERE pr.person_id = $1 AND r.deleted_at IS NULL",
            &[&person_id],
        )
        .await
        .unwrap_or_default();
    let role_list: Vec<String> = role_rows
        .iter()
        .map(|r| r.get::<_, String>("name"))
        .collect();
    let token = Uuid::new_v4().to_string();
    TOKEN_STORE.with(|m| {
        m.lock()
            .unwrap()
            .insert(token.clone(), person_unique.clone());
    });
    let data = Value::Object(serde_json::Map::from_iter([
        ("token".to_string(), Value::String(token)),
        ("id".to_string(), Value::String(person_id)),
        ("unique".to_string(), Value::String(person_unique)),
        ("name".to_string(), Value::String(person_name)),
        (
            "roleList".to_string(),
            Value::Array(role_list.iter().map(|s| Value::String(s.clone())).collect()),
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn logout(
    _pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let token = body
        .get("token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let removed = token
        .as_ref()
        .is_some_and(|t| TOKEN_STORE.with(|m| m.lock().unwrap().remove(t).is_some()));
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("success".to_string(), Value::Bool(removed))]),
    ))))
}

// 接线点（plan002 U6b）：本 crate 目前只有图片/附件的【查询】端点
// （picture_list 从 x_bbs_topic.content 提取 URL；subjectattach_list 读
// x_bbs_subject_attachment.url），没有上传端点，因此未接入 shared::storage。
// 未来新增图片/附件上传端点时：调用 shared::storage::storage_from_env() 获取
// Arc<dyn BlobStorage>，put(bytes) 后把返回 key 存入附件表 url 字段；
// STORAGE_BACKEND=fs 时写文件、=db 时保持现状行为不变。
#[allow(non_snake_case)]
pub async fn picture_list(
    pool: Extension<Pool>,
    Path(subject_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT content FROM x_bbs_topic WHERE id = $1 AND deleted_at IS NULL",
            &[&subject_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let urls: Vec<Value> = match row {
        Some(r) => {
            let content: String = r.get::<_, Option<String>>("content").unwrap_or_default();
            content
                .split_whitespace()
                .filter(|s| {
                    s.starts_with("http")
                        && (s.ends_with(".jpg")
                            || s.ends_with(".jpeg")
                            || s.ends_with(".png")
                            || s.ends_with(".gif")
                            || s.contains(".svg")
                            || s.contains(".webp"))
                })
                .map(|s| Value::String(s.to_string()))
                .collect()
        }
        None => Vec::new(),
    };
    let total_urls = urls.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(urls),
        total_urls as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn shutup_create(
    pool: Extension<Pool>,
    session: Extension<Session>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 禁言是 BBS 管理动作（与 section_delete/delete_forum 同口径）：非管理员不得禁言他人。
    // 前端 BBSForum.vue 存禁言走本端点（管理面板，调用者为 admin）；任何登录用户可禁言他人=越权。
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let person = body.get("person").and_then(|v| v.as_str()).unwrap_or("");
    let reason = body.get("reason").and_then(|v| v.as_str()).unwrap_or("");
    let id = Uuid::new_v4().to_string();
    let ct = now_iso();
    let client = shared::db::acquire(&pool).await?;
    let _ = client
        .execute(
            "INSERT INTO x_bbs_shutup (id, person, reason, create_time) VALUES ($1, $2, $3, $4)",
            &[&id, &person, &reason, &ct],
        )
        .await;
    let data = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id.clone())),
        ("person".to_string(), Value::String(person.to_string())),
        ("reason".to_string(), Value::String(reason.to_string())),
        ("createTime".to_string(), Value::String(ct)),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn shutup_delete(
    pool: Extension<Pool>,
    session: Extension<Session>,
    // 前端 BBSForum.vue: api.post('.../shutup/delete', { person }) —— 无路径参数，从体读 person，
    // 解除该 person 的禁言（此前误声明 Path(id) 致 0 槽路由恒 arity-500）。
    axum::Json(body): axum::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 解禁言同为 BBS 管理动作（与 section_delete/delete_forum 同口径）：非管理员不得解禁。
    if !is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let person = body
        .get("person")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute("DELETE FROM x_bbs_shutup WHERE person = $1", &[&person])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(rows_affected > 0))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn shutup_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, person, reason, create_time FROM x_bbs_shutup \
             ORDER BY create_time::timestamp DESC LIMIT $1 OFFSET $2",
            &[&count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one("SELECT COUNT(*) FROM x_bbs_shutup", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert(
                "id".to_string(),
                Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
            );
            map.insert(
                "person".to_string(),
                Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
            );
            if let Some(val) = row_opt_json::<String>(row, "reason") {
                map.insert("reason".to_string(), val);
            }
            map.insert(
                "createTime".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("create_time")
                        .unwrap_or_default(),
                ),
            );
            Value::Object(map)
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn subject_creamed_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_topics_creamed(pool, Path((page, count))).await
}

#[allow(non_snake_case)]
pub async fn subject_filter_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_subjects_filtered(pool, Path((page, count))).await
}

#[allow(non_snake_case)]
pub async fn subject_filter_listsubjectinfo(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let forum_id = body.get("forumId").and_then(|v| v.as_str()).unwrap_or("");
    let page_val = body.get("page").and_then(|v| v.as_i64()).unwrap_or(1);
    let size_val = body.get("count").and_then(|v| v.as_i64()).unwrap_or(20);
    let (limit_val, offset) = shared::response::page_window(page_val, size_val)?;
    let sql = if forum_id.is_empty() {
        "SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC LIMIT $1 OFFSET $2"
    } else {
        "SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic WHERE deleted_at IS NULL AND forum_id = $3 ORDER BY create_time::timestamp DESC LIMIT $1 OFFSET $2"
    };
    let rows = if forum_id.is_empty() {
        client
            .query(sql, &[&limit_val, &offset])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(sql, &[&limit_val, &offset, &forum_id])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    let total_row = if forum_id.is_empty() {
        client
            .query_one(
                "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL",
                &[],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query_one(
                "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND forum_id = $1",
                &[&forum_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn subject_index_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_subjects_index(pool, Path((page, count))).await
}

#[allow(non_snake_case)]
pub async fn subject_search(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text, reply_count, view_count, is_top, is_cream FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND (title ILIKE $1 OR content ILIKE $1) \
             ORDER BY create_time::timestamp DESC LIMIT $2 OFFSET $3",
            &[&"%".to_string(), &count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND (title ILIKE $1 OR content ILIKE $1)",
            &[&"%".to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn subject_statgrade(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let cream_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_cream = true",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let cream: i64 = cream_row.get(0);
    let rec_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_recommend = true",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let recommended: i64 = rec_row.get(0);
    let top_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND is_top = true",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let top: i64 = top_row.get(0);
    let data = Value::Object(serde_json::Map::from_iter([
        (
            "total".to_string(),
            Value::Number(serde_json::Number::from(total)),
        ),
        (
            "cream".to_string(),
            Value::Number(serde_json::Number::from(cream)),
        ),
        (
            "recommended".to_string(),
            Value::Number(serde_json::Number::from(recommended)),
        ),
        (
            "top".to_string(),
            Value::Number(serde_json::Number::from(top)),
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn topic_creamed_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_topics_creamed(pool, Path((page, count))).await
}

#[allow(non_snake_case)]
pub async fn topic_filter_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_subjects_filtered(pool, Path((page, count))).await
}

#[allow(non_snake_case)]
pub async fn topic_filter_listsubjectinfo(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    subject_filter_listsubjectinfo(pool, body).await
}

#[allow(non_snake_case)]
pub async fn topic_index_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_subjects_index(pool, Path((page, count))).await
}

#[allow(non_snake_case)]
pub async fn topic_recommended_index(
    pool: Extension<Pool>,
    Path(count): Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND is_recommend = true ORDER BY create_time::timestamp DESC LIMIT $1",
            &[&count],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn topic_recommended_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    list_topics_recommended(pool, Path((page, count))).await
}

#[allow(non_snake_case)]
pub async fn topic_search(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND (title ILIKE $1 OR content ILIKE $1) \
             ORDER BY create_time::timestamp DESC LIMIT $2 OFFSET $3",
            &[&"%".to_string(), &count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND (title ILIKE $1 OR content ILIKE $1)",
            &[&"%".to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total: i64 = total_row.get(0);
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

#[allow(non_snake_case)]
pub async fn user_forum_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, description, sort, creator, create_time::text FROM x_bbs_forum \
             WHERE deleted_at IS NULL ORDER BY sort ASC LIMIT 100",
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
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "sort".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("sort").unwrap_or(0),
                    )),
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
            ]))
        })
        .collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn user_info(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, unique_id, name, mobile, email, icon, job, department, unit, position \
             FROM auth_person WHERE unique_id = $1 AND deleted_at IS NULL",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => {
            let id: String = row.get("id");
            let unique: String = row.get("unique_id");
            let name: String = row.get("name");
            let role_rows = client
                .query(
                    "SELECT r.name FROM auth_role r JOIN auth_person_role pr ON r.id = pr.role_id \
                     WHERE pr.person_id = $1 AND r.deleted_at IS NULL",
                    &[&id],
                )
                .await
                .unwrap_or_default();
            let role_list: Vec<String> = role_rows
                .iter()
                .map(|r| r.get::<_, String>("name"))
                .collect();
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(id));
            map.insert("unique".to_string(), Value::String(unique));
            map.insert("name".to_string(), Value::String(name));
            if let Some(val) = row_opt_json::<String>(&row, "mobile") {
                map.insert("mobile".to_string(), val);
            }
            if let Some(val) = row_opt_json::<String>(&row, "email") {
                map.insert("email".to_string(), val);
            }
            if let Some(val) = row_opt_json::<String>(&row, "icon") {
                map.insert("icon".to_string(), val);
            }
            map.insert(
                "roleList".to_string(),
                Value::Array(role_list.iter().map(|s| Value::String(s.clone())).collect()),
            );
            let data = Value::Object(map);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("user not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn user_reply_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, topic_id, content, creator, create_time::text FROM x_bbs_reply \
             WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_reply)
        .map(|r| serde_json::to_value(r).unwrap())
        .collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn user_role_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, description FROM auth_role WHERE deleted_at IS NULL ORDER BY name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(row.get("id")));
            map.insert("name".to_string(), Value::String(row.get("name")));
            if let Some(val) = row_opt_json::<String>(row, "description") {
                map.insert("description".to_string(), val);
            }
            Value::Object(map)
        })
        .collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn user_section_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, forum_id, sort, description FROM x_bbs_section \
             WHERE deleted_at IS NULL ORDER BY sort",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(row.get("id")));
            map.insert("name".to_string(), Value::String(row.get("name")));
            map.insert("forumId".to_string(), Value::String(row.get("forum_id")));
            map.insert(
                "sort".to_string(),
                Value::Number(serde_json::Number::from(
                    row.get::<_, Option<i32>>("sort").unwrap_or(0),
                )),
            );
            if let Some(val) = row_opt_json::<String>(row, "description") {
                map.insert("description".to_string(), val);
            }
            Value::Object(map)
        })
        .collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn user_setting(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT settings FROM auth_person WHERE settings IS NOT NULL LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = match row {
        Some(r) => {
            let s: String = r.get("settings");
            serde_json::from_str(&s).unwrap_or(Value::Object(serde_json::Map::new()))
        }
        None => Value::Object(serde_json::Map::new()),
    };
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn user_subject_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, forum_id, title, content, creator, create_time::text FROM x_bbs_topic \
             WHERE deleted_at IS NULL ORDER BY create_time::timestamp DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(row_to_topic)
        .map(|t| serde_json::to_value(t).unwrap())
        .collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn uuid_generate() -> Result<Json<ActionResult<Value>>, AppError> {
    let uuid = uuid::Uuid::new_v4().to_string();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("uuid".to_string(), Value::String(uuid))]),
    ))))
}

#[allow(non_snake_case)]
pub async fn subjectattach_list(
    pool: Extension<Pool>,
    Path(_subject_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, url, description FROM x_bbs_subject_attachment \
             WHERE subject_id = $1 ORDER BY create_time ASC LIMIT 100",
            &[&_subject_id],
        )
        .await
        .unwrap_or_default();
    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(row.get("id")));
            map.insert(
                "url".to_string(),
                Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
            );
            if let Some(val) = row_opt_json::<String>(row, "description") {
                map.insert("description".to_string(), val);
            }
            Value::Object(map)
        })
        .collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}
