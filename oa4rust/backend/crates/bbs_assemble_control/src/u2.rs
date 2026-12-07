// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 — BBS 端点全量闭合（对照 o2server 静态提取的 106 条 o2server 全集补齐）。
//!
//! 分层约定（沿用 cms_assemble_control U2 先例）：
//! - 读操作公开；写操作按 IDOR 门禁：
//!   · 个人资源（subject/reply/attachment 的改删、toggle）先校验所有者
//!     （gate_*_owner：admin 放行、非所有者 403、不存在走契约错误体）；
//!   · 管理资源（forum/section/role/setting/shutup 管理）一律 require_admin。
//! - 表：既有表优先（x_bbs_forum/x_bbs_section/x_bbs_topic/x_bbs_reply/x_bbs_shutup），
//!   缺列由 migrations/067_bbs_u2_tables.sql 幂等补齐；全新域建表见同 migration。
//! - 无法落地的端点（二进制上传下载依赖 shared::storage 接线、图片引擎、
//!   外部 x_program_center 同步）注册为显式 501 + tracing::warn。
//! - normalize_legacy_path 归一化类级+方法级路径并折叠相邻重复段，
//!   防止 `{page}/{page}` 型畸形与通配吞并。

use axum::{
    extract::{Extension, Path, Query},
    Json,
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{
    error::AppError,
    response::{row_opt_json, ActionResult},
};
use std::collections::HashMap;
use uuid::Uuid;

type ApiResult = Result<Json<ActionResult<Value>>, AppError>;
type PgClient = deadpool_postgres::tokio_postgres::Client;

// ══════════════════════════════════════════════════════════════════
// 路径归一化（防通配冲突 / 畸形重复段）
// ══════════════════════════════════════════════════════════════════

/// 拼接类级与方法级 路径注解 并归一化：去空段与首尾斜杠；折叠相邻重复段
/// （历史事故形态 `reply/filter/list/{page}/{page}/{count}/{count}`），
/// 使同一参数名不会在同一路由中出现两次。
pub fn normalize_legacy_path(class_path: &str, method_path: &str) -> String {
    let raw = format!(
        "{}/{}",
        class_path.trim_matches('/'),
        method_path.trim_matches('/')
    );
    let mut segments: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        if seg.is_empty() {
            continue;
        }
        if segments.last() == Some(&seg) {
            continue;
        }
        segments.push(seg);
    }
    segments.join("/")
}

// ══════════════════════════════════════════════════════════════════
// IDOR 门禁（对齐 cms u2_check_owner 语义）
// ══════════════════════════════════════════════════════════════════

pub(crate) enum U2Gate {
    NotFound,
    Forbidden,
    Allowed,
}

async fn u2_gate_by_sql(
    pool: &Pool,
    sql: &str,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Ok(U2Gate::NotFound),
        Some(r) => {
            let owner = r.get::<_, Option<String>>("owner").unwrap_or_default();
            if shared::middleware::is_admin(pool, person_unique).await
                || (!owner.is_empty() && owner == person_unique)
            {
                Ok(U2Gate::Allowed)
            } else {
                Ok(U2Gate::Forbidden)
            }
        }
    }
}

async fn gate_topic_owner(pool: &Pool, id: &str, person_unique: &str) -> Result<U2Gate, AppError> {
    u2_gate_by_sql(
        pool,
        "SELECT creator AS owner FROM x_bbs_topic WHERE id = $1 AND deleted_at IS NULL",
        id,
        person_unique,
    )
    .await
}

async fn gate_reply_owner(pool: &Pool, id: &str, person_unique: &str) -> Result<U2Gate, AppError> {
    u2_gate_by_sql(
        pool,
        "SELECT creator AS owner FROM x_bbs_reply WHERE id = $1 AND deleted_at IS NULL",
        id,
        person_unique,
    )
    .await
}

/// table 仅由本模块常量字面量传入，无注入面。
async fn gate_attachment_owner(
    pool: &Pool,
    table: &str,
    id: &str,
    person_unique: &str,
) -> Result<U2Gate, AppError> {
    let sql = format!(
        "SELECT creator AS owner FROM {} WHERE id = $1 AND deleted_at IS NULL",
        table
    );
    u2_gate_by_sql(pool, &sql, id, person_unique).await
}

async fn u2_require_admin(pool: &Pool, session: &shared::session::Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn body_str(body: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| {
        body.get(*k)
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    })
}

/// LIKE/ILIKE 通配符转义（配合 ESCAPE '\\' 使用），防关键词注入通配扫描。
// 轮95：与 shared::db::escape_like 逐字重复，统一到 canonical 实现（re-export 保持调用点不变）。
pub use shared::db::escape_like as like_escape;

// ══════════════════════════════════════════════════════════════════
// base64（纯逻辑，无新增依赖）
// ══════════════════════════════════════════════════════════════════

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

// ══════════════════════════════════════════════════════════════════
// 主题 flag 白名单（toggle 端点共用；杜绝动态列名注入）
// ══════════════════════════════════════════════════════════════════

pub const TOPIC_FLAG_COLUMNS: &[&str] = &[
    "is_cream",
    "is_original",
    "is_recommend",
    "top_to_bbs",
    "top_to_forum",
    "top_to_main_section",
    "top_to_section",
    "locked",
    "completed",
];

pub fn topic_flag_column(flag: &str) -> Option<&'static str> {
    TOPIC_FLAG_COLUMNS.iter().copied().find(|c| *c == flag)
}

// ══════════════════════════════════════════════════════════════════
// 测试辅助：与 migration 067 相同的幂等 DDL（live 测试自足性）
// ══════════════════════════════════════════════════════════════════

#[cfg(test)]
pub(crate) async fn ensure_u2_schema(client: &PgClient) {
    let ddl: &[&str] = &[
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS is_cream BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS is_original BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS is_recommend BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS top_to_bbs BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS top_to_forum BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS top_to_main_section BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS top_to_section BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS locked BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS completed BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS accept_reply_id VARCHAR(255)",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS vote_count INTEGER NOT NULL DEFAULT 0",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS section_name VARCHAR(255)",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS subject_type VARCHAR(255)",
        "ALTER TABLE x_bbs_topic ADD COLUMN IF NOT EXISTS subject_grade VARCHAR(255)",
        "ALTER TABLE x_bbs_reply ADD COLUMN IF NOT EXISTS accepted BOOLEAN NOT NULL DEFAULT false",
        "ALTER TABLE x_bbs_shutup ADD COLUMN IF NOT EXISTS reason TEXT",
        "ALTER TABLE x_bbs_section ADD COLUMN IF NOT EXISTS parent_id VARCHAR(255)",
        "CREATE TABLE IF NOT EXISTS x_bbs_attachment (id VARCHAR(255) PRIMARY KEY, subject_id VARCHAR(255), name TEXT, extension TEXT, url TEXT, description TEXT, content BYTEA, length BIGINT DEFAULT 0, creator TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP, update_time TIMESTAMP, deleted_at TIMESTAMP)",
        "CREATE TABLE IF NOT EXISTS x_bbs_subject_attachment (id VARCHAR(255) PRIMARY KEY, subject_id VARCHAR(255), name TEXT, description TEXT, url TEXT, content BYTEA, length BIGINT DEFAULT 0, creator TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP, update_time TIMESTAMP, deleted_at TIMESTAMP)",
        "CREATE TABLE IF NOT EXISTS x_bbs_config_setting (id VARCHAR(255) PRIMARY KEY, name TEXT, code VARCHAR(255), value TEXT, description TEXT, creator TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP, update_time TIMESTAMP, deleted_at TIMESTAMP)",
        "CREATE TABLE IF NOT EXISTS x_bbs_role (id VARCHAR(255) PRIMARY KEY, name TEXT, code VARCHAR(255), description TEXT, forum_id VARCHAR(255), section_id VARCHAR(255), creator TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP, update_time TIMESTAMP, deleted_at TIMESTAMP)",
        "CREATE TABLE IF NOT EXISTS x_bbs_role_bind (id VARCHAR(255) PRIMARY KEY, role_id VARCHAR(255), object_type VARCHAR(64), object_code VARCHAR(255), object_name TEXT, creator TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP)",
        "CREATE TABLE IF NOT EXISTS x_bbs_permission (id VARCHAR(255) PRIMARY KEY, code VARCHAR(255), name TEXT, forum_id VARCHAR(255), section_id VARCHAR(255), role_code VARCHAR(255), max_reply BIGINT DEFAULT -1, publish BOOLEAN NOT NULL DEFAULT true, reply BOOLEAN NOT NULL DEFAULT true, visible BOOLEAN NOT NULL DEFAULT true, creator TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP, deleted_at TIMESTAMP)",
        "CREATE TABLE IF NOT EXISTS x_bbs_vote_record (id VARCHAR(255) PRIMARY KEY, topic_id VARCHAR(255), person VARCHAR(255), option_id VARCHAR(255), option_name TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP)",
        "CREATE TABLE IF NOT EXISTS x_bbs_user_info (id VARCHAR(255) PRIMARY KEY, person VARCHAR(255), nick_name TEXT, icon TEXT, signature TEXT, create_time TIMESTAMP DEFAULT CURRENT_TIMESTAMP, update_time TIMESTAMP, deleted_at TIMESTAMP)",
        "INSERT INTO x_bbs_config_setting (id, name, code, value) VALUES ('bbs-setting-bbs-name', 'BBS名称', 'BBS_NAME', 'O2社区') ON CONFLICT (id) DO NOTHING",
    ];
    for stmt in ddl {
        let _ = client.execute(*stmt, &[]).await;
    }
}

// ══════════════════════════════════════════════════════════════════
// 显式 501（无法落地：二进制存储 / 图片引擎 / 外部同步依赖）
// ══════════════════════════════════════════════════════════════════

// （unimplemented_endpoint! 宏已删除：十类功能3 将最后一个 501 桩替换为真实现，
//   BBS 端点现无显式 501——新桩一律禁止直接落地，须给真实实现或记档桶外。）

// o2server AttachmentAction.downloadWithSubject：附件二进制流下载。
// 读 x_bbs_attachment.content BYTEA 转 base64（镜像 u2_subjectattach_base64）。
pub async fn u2_attachment_download(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    attachment_download_base64(&pool, &id).await
}

pub async fn u2_attachment_download_stream(
    pool: Extension<Pool>,
    Path((id, _stream)): Path<(String, String)>,
) -> ApiResult {
    attachment_download_base64(&pool, &id).await
}

async fn attachment_download_base64(pool: &Pool, id: &str) -> ApiResult {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT name, extension, content FROM x_bbs_attachment \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => {
            let content: Option<Vec<u8>> = r.get("content");
            match content {
                Some(bytes) => Ok(Json(ActionResult::success(Value::Object(
                    serde_json::Map::from_iter([
                        ("id".to_string(), Value::String(id.to_string())),
                        (
                            "name".to_string(),
                            row_opt_json::<String>(&r, "name").unwrap_or(Value::Null),
                        ),
                        (
                            "extension".to_string(),
                            row_opt_json::<String>(&r, "extension").unwrap_or(Value::Null),
                        ),
                        ("base64".to_string(), Value::String(base64_encode(&bytes))),
                    ]),
                )))),
                None => Ok(Json(ActionResult::error(
                    "attachment has no binary content",
                ))),
            }
        }
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

// o2server AttachmentAction.upload：multipart 上传，字节存 x_bbs_attachment.content BYTEA。
#[allow(non_snake_case)]
pub async fn u2_attachment_upload(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(subjectId): Path<String>,
    multipart: axum::extract::Multipart,
) -> ApiResult {
    let sess = crate::require_session(session)?;
    attachment_upload_store(&pool, &sess.person_unique, &subjectId, multipart).await
}

#[allow(non_snake_case)]
pub async fn u2_attachment_upload_callback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((subjectId, _callback)): Path<(String, String)>,
    multipart: axum::extract::Multipart,
) -> ApiResult {
    let sess = crate::require_session(session)?;
    attachment_upload_store(&pool, &sess.person_unique, &subjectId, multipart).await
}

async fn attachment_upload_store(
    pool: &Pool,
    creator: &str,
    subject_id: &str,
    mut multipart: axum::extract::Multipart,
) -> ApiResult {
    let mut filename = String::from("upload.bin");
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("malformed multipart".to_string()))?
    {
        if let Some(fname) = field.file_name() {
            if !fname.is_empty() {
                filename = fname.to_string();
            }
        }
        let data = field
            .bytes()
            .await
            .map_err(|_| AppError::BadRequest("unreadable upload field".to_string()))?;
        if !data.is_empty() {
            bytes = data.to_vec();
            break;
        }
    }
    if bytes.is_empty() {
        return Err(AppError::BadRequest("no file content provided".to_string()));
    }
    let id = Uuid::new_v4().to_string();
    let extension = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_string())
        .unwrap_or_default();
    let length = bytes.len() as i64;
    let client = shared::db::acquire(pool).await?;
    client
        .execute(
            "INSERT INTO x_bbs_attachment \
             (id, subject_id, name, extension, content, length, creator, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())",
            &[
                &id,
                &subject_id,
                &filename,
                &extension,
                &bytes,
                &length,
                &creator,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(filename)),
            (
                "length".to_string(),
                Value::Number(serde_json::Number::from(length)),
            ),
            ("uploaded".to_string(), Value::Bool(true)),
        ]),
    ))))
}
// o2server PictureAction.pictureEncode：图片解码缩放后转 base64。
// 十类功能3：接入 image 引擎（png/jpeg 解码 → thumbnail({size}) → PNG → base64），
// 替换原「图像引擎不可用」501 桩。
pub async fn picture_encode(Path(size): Path<u32>, Json(body): Json<Value>) -> ApiResult {
    let input = body_str(&body, &["base64", "fileBase64", "image"]).unwrap_or_default();
    if input.is_empty() {
        return Err(AppError::BadRequest("base64 is required".to_string()));
    }
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, input.as_str())
        .map_err(|_| AppError::BadRequest("invalid base64 image".to_string()))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|_| AppError::BadRequest("unsupported image format".to_string()))?;
    let scaled = img.thumbnail(size.max(1), size.max(1));
    let mut png: Vec<u8> = Vec::new();
    scaled
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "base64".to_string(),
                Value::String(base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    &png,
                )),
            ),
            ("length".to_string(), Value::from(png.len())),
            ("size".to_string(), Value::from(size)),
            ("format".to_string(), Value::String("png".to_string())),
        ]),
    ))))
}

// 十类功能3：板块图标上传（原 501 桩「pending shared::storage wiring」）。
// base64 图片解码校验 → 缩放到 128px PNG → UPDATE bbs_section_info.icon
// （migrations/107 幂等补列）；管理动作走 u2_require_admin。
pub async fn picture_section_icon(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    u2_require_admin(&pool, &session).await?;
    let input = body_str(&body, &["base64", "iconBase64", "icon"]).unwrap_or_default();
    if input.is_empty() {
        return Err(AppError::BadRequest("icon base64 is required".to_string()));
    }
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, input.as_str())
        .map_err(|_| AppError::BadRequest("invalid base64 image".to_string()))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|_| AppError::BadRequest("unsupported image format".to_string()))?;
    let icon_png = img.thumbnail(128, 128);
    let mut png: Vec<u8> = Vec::new();
    icon_png
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let client = shared::db::acquire(&pool).await?;
    let exists: bool = client
        .query_one(
            "SELECT EXISTS(SELECT 1 FROM bbs_section_info WHERE id = $1)",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    if !exists {
        return Err(AppError::NotFound);
    }
    let stored = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png);
    client
        .execute(
            "UPDATE bbs_section_info SET icon = $2 WHERE id = $1",
            &[&id, &stored],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("iconLength".to_string(), Value::from(png.len())),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// o2server SectionInfoAction.syn（ActionSynApplicationsFromMarket）：从应用市场
// 同步板块。十类功能3：以本仓 program_center 应用市场（x_program_module）为数据源，
// 落地为**差异报告**（市场应用 ↔ 板块 名称差集，只读）——不做自动建板块
// （o2 的创建规则未在契约文档中定义，编造规则即造假）。
pub async fn section_syn(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let apps: Vec<String> = client
        .query(
            "SELECT name FROM x_program_module WHERE deleted_at IS NULL AND name IS NOT NULL ORDER BY name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .iter()
        .map(|r| r.get::<_, Option<String>>(0).unwrap_or_default())
        .filter(|n| !n.is_empty())
        .collect();
    let sections: Vec<String> = client
        .query(
            "SELECT name FROM bbs_section_info WHERE deleted_at IS NULL ORDER BY name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .iter()
        .map(|r| r.get::<_, Option<String>>(0).unwrap_or_default())
        .collect();
    let section_set: std::collections::BTreeSet<&str> =
        sections.iter().map(|s| s.as_str()).collect();
    let app_set: std::collections::BTreeSet<&str> = apps.iter().map(|s| s.as_str()).collect();
    let apps_without_section: Vec<String> = apps
        .iter()
        .filter(|a| !section_set.contains(a.as_str()))
        .cloned()
        .collect();
    let sections_without_app: Vec<String> = sections
        .iter()
        .filter(|s| !app_set.contains(s.as_str()))
        .cloned()
        .collect();
    let apps_wo = apps_without_section.len();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("marketApps".to_string(), Value::from(apps.len())),
            ("sections".to_string(), Value::from(sections.len())),
            (
                "appsWithoutSection".to_string(),
                Value::Array(
                    apps_without_section
                        .into_iter()
                        .map(Value::String)
                        .collect(),
                ),
            ),
            (
                "sectionsWithoutApp".to_string(),
                Value::Array(
                    sections_without_app
                        .into_iter()
                        .map(Value::String)
                        .collect(),
                ),
            ),
            ("synced".to_string(), Value::Bool(apps_wo == 0)),
        ]),
    ))))
}

// ══════════════════════════════════════════════════════════════════
// user/subject 域（27 条）：18 个 flag toggle + acceptreply + get/save/
// change/section/vote/my-list/voterecord/软删
// ══════════════════════════════════════════════════════════════════

async fn set_topic_flag(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    id: String,
    flag: &'static str,
    value: bool,
) -> ApiResult {
    let pool = pool.0;
    match gate_topic_owner(&pool, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("subject not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let column = topic_flag_column(flag)
                .ok_or_else(|| AppError::BadRequest(format!("unknown flag {}", flag)))?;
            let sql = format!(
                "UPDATE x_bbs_topic SET {} = $1 WHERE id = $2 AND deleted_at IS NULL",
                column
            );
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(sql.as_str(), &[&value, &id])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("flag".to_string(), Value::String(flag.to_string())),
                    ("value".to_string(), Value::Bool(value)),
                    ("updated".to_string(), Value::Bool(affected > 0)),
                ]),
            ))))
        }
    }
}

macro_rules! topic_toggle_endpoints {
    ($($fn_name:ident => ($flag:ident, $value:expr)),* $(,)?) => {$(
        #[axum::debug_handler]
        pub async fn $fn_name(
            pool: Extension<Pool>,
            session: Extension<shared::session::Session>,
            Path(id): Path<String>,
        ) -> ApiResult {
            set_topic_flag(pool, session, id, stringify!($flag), $value).await
        }
    )*};
}

topic_toggle_endpoints! {
    u2_subject_set_cream => (is_cream, true),
    u2_subject_non_cream => (is_cream, false),
    u2_subject_set_original => (is_original, true),
    u2_subject_non_original => (is_original, false),
    u2_subject_set_recommend_index => (is_recommend, true),
    u2_subject_non_recommend_index => (is_recommend, false),
    u2_subject_top_to_bbs => (top_to_bbs, true),
    u2_subject_non_top_to_bbs => (top_to_bbs, false),
    u2_subject_top_to_forum => (top_to_forum, true),
    u2_subject_non_top_to_forum => (top_to_forum, false),
    u2_subject_top_to_main_section => (top_to_main_section, true),
    u2_subject_non_top_to_main_section => (top_to_main_section, false),
    u2_subject_top_to_section => (top_to_section, true),
    u2_subject_non_top_to_section => (top_to_section, false),
    u2_subject_lock => (locked, true),
    u2_subject_unlock => (locked, false),
    u2_subject_complete => (completed, true),
    u2_subject_uncomplete => (completed, false),
}

/// GET user/subject/{id} — 单条主题详情。
#[allow(non_snake_case)]
pub async fn u2_subject_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, title, content, creator, author_id, forum_id, section_id, \
             section_name, subject_type, is_top, is_cream, is_original, is_recommend, \
             locked, completed, view_count, reply_count \
             FROM x_bbs_topic WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => {
            let map = serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                ("title".to_string(), Value::String(r.get("title"))),
                (
                    "content".to_string(),
                    r.get::<_, Option<String>>("content")
                        .map(Value::String)
                        .unwrap_or_else(|| Value::String(String::new())),
                ),
                (
                    "creator".to_string(),
                    r.get::<_, Option<String>>("creator")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                ("authorId".to_string(), Value::String(r.get("author_id"))),
                (
                    "forumId".to_string(),
                    r.get::<_, Option<String>>("forum_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                ("sectionId".to_string(), Value::String(r.get("section_id"))),
                (
                    "sectionName".to_string(),
                    r.get::<_, Option<String>>("section_name")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "subjectType".to_string(),
                    r.get::<_, Option<String>>("subject_type")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "isTop".to_string(),
                    Value::Bool(r.get::<_, Option<bool>>("is_top").unwrap_or(false)),
                ),
                ("isCream".to_string(), Value::Bool(r.get("is_cream"))),
                ("isOriginal".to_string(), Value::Bool(r.get("is_original"))),
                (
                    "isRecommend".to_string(),
                    Value::Bool(r.get("is_recommend")),
                ),
                ("locked".to_string(), Value::Bool(r.get("locked"))),
                ("completed".to_string(), Value::Bool(r.get("completed"))),
                (
                    "viewCount".to_string(),
                    Value::Number(serde_json::Number::from(
                        r.get::<_, Option<i32>>("view_count").unwrap_or(0),
                    )),
                ),
                (
                    "replyCount".to_string(),
                    Value::Number(serde_json::Number::from(
                        r.get::<_, Option<i32>>("reply_count").unwrap_or(0),
                    )),
                ),
            ]);
            Ok(Json(ActionResult::success(Value::Object(map))))
        }
        None => Ok(Json(ActionResult::error("subject not found"))),
    }
}

/// POST user/subject — 发表主题（o2server SubjectInfoManagerUserAction.save）。
#[allow(non_snake_case)]
pub async fn u2_subject_save(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let sess = crate::require_session(session)?;
    let title = match body_str(&body, &["title"]) {
        Some(t) => t,
        None => return Err(AppError::BadRequest("title is required".to_string())),
    };
    let content = body_str(&body, &["content"]).unwrap_or_default();
    // creator 以会话登录人为事实源：客户端传值可伪造归属（冒名发帖）
    let creator = sess.person_unique.clone();
    let forum_id = body_str(&body, &["forumId"]).unwrap_or_default();
    let section_id = body_str(&body, &["sectionId"]).unwrap_or_default();
    let section_name = body_str(&body, &["sectionName"]).unwrap_or_default();
    let subject_type = body_str(&body, &["subjectType"]).unwrap_or_default();
    let id = Uuid::new_v4().to_string();

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO x_bbs_topic (id, title, content, author_id, creator, forum_id, \
             section_id, section_name, subject_type, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())",
            &[
                &id,
                &title,
                &content,
                &creator,
                &creator,
                &forum_id,
                &section_id,
                &section_name,
                &subject_type,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("title".to_string(), Value::String(title)),
            ("sectionId".to_string(), Value::String(section_id)),
        ]),
    ))))
}

/// GET user/subject/acceptreply/{id}/{replyId} — 设定被采纳回复（owner 门禁）。
#[allow(non_snake_case)]
pub async fn u2_subject_accept_reply(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((id, reply_id)): Path<(String, String)>,
) -> ApiResult {
    let pool = pool.0;
    match gate_topic_owner(&pool, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("subject not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            // 采纳 = topic.accept_reply_id 与 reply.accepted 的跨表不变量对，必须原子；
            // 此前第二写 `let _ =` 吞错且两写非事务，回帖标记失败会留主题悬空指向。
            let mut client = shared::db::acquire(&pool).await?;
            let tx = client.transaction().await?;
            // R622b：事务内、任何写之前校验回帖属于被采纳主题，杜绝跨主题污染。
            let belongs = tx
                .query_opt(
                    "SELECT 1 FROM x_bbs_reply WHERE id = $1 AND topic_id = $2 AND deleted_at IS NULL",
                    &[&reply_id, &id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if belongs.is_none() {
                tx.commit().await?;
                return Ok(Json(ActionResult::error("reply not found in subject")));
            }
            let affected = tx
                .execute(
                    "UPDATE x_bbs_topic SET accept_reply_id = $1 WHERE id = $2 AND deleted_at IS NULL",
                    &[&reply_id, &id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            tx.execute(
                "UPDATE x_bbs_reply SET accepted = true WHERE id = $1 AND deleted_at IS NULL",
                &[&reply_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            tx.commit().await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("acceptReplyId".to_string(), Value::String(reply_id)),
                    ("updated".to_string(), Value::Bool(affected > 0)),
                ]),
            ))))
        }
    }
}

/// GET user/subject/unacceptreply/{id} — 取消采纳。
#[allow(non_snake_case)]
pub async fn u2_subject_unaccept_reply(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    match gate_topic_owner(&pool, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("subject not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            // 取消采纳须同步清回帖侧 accepted 标记：此前只清主题指针，
            // 旧回帖残留 accepted=true，会与后续新采纳并存造成双采纳。
            let mut client = shared::db::acquire(&pool).await?;
            let tx = client.transaction().await?;
            let prev: Option<String> = tx
                .query_opt(
                    "SELECT accept_reply_id FROM x_bbs_topic WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .and_then(|r| r.get::<_, Option<String>>("accept_reply_id"));
            if prev.is_none() {
                tx.commit().await?;
                return Ok(Json(ActionResult::success(Value::Object(
                    serde_json::Map::from_iter([
                        ("id".to_string(), Value::String(id)),
                        ("acceptReplyId".to_string(), Value::Null),
                    ]),
                ))));
            }
            tx.execute(
                "UPDATE x_bbs_topic SET accept_reply_id = NULL WHERE id = $1 AND deleted_at IS NULL",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if let Some(prev_id) = prev {
                tx.execute(
                    "UPDATE x_bbs_reply SET accepted = false WHERE id = $1",
                    &[&prev_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            }
            tx.commit().await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("acceptReplyId".to_string(), Value::Null),
                ]),
            ))))
        }
    }
}

/// DELETE user/subject/{id} — 软删主题（owner 门禁）。
#[allow(non_snake_case)]
pub async fn u2_subject_soft_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    match gate_topic_owner(&pool, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("subject not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_bbs_topic SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
            ))))
        }
    }
}

/// PUT user/subject/change/section — 调整主题所在版块（owner 门禁）。
#[allow(non_snake_case)]
pub async fn u2_subject_change_section(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let id = match body_str(&body, &["subjectId", "id"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("subjectId is required".to_string())),
    };
    let section_id = body_str(&body, &["sectionId"]).unwrap_or_default();
    let section_name = body_str(&body, &["sectionName"]).unwrap_or_default();
    match gate_topic_owner(&pool, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("subject not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_bbs_topic SET section_id = $1, section_name = $2 WHERE id = $3 AND deleted_at IS NULL",
                    &[&section_id, &section_name, &id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("sectionId".to_string(), Value::String(section_id)),
                    ("updated".to_string(), Value::Bool(affected > 0)),
                ]),
            ))))
        }
    }
}

/// PUT user/subject — 投票提交（voteSubmit）：写投票记录并累加计数。
#[allow(non_snake_case)]
pub async fn u2_vote_submit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let sess = crate::require_session(session)?;
    let topic_id = match body_str(&body, &["subjectId", "topicId", "id"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("subjectId is required".to_string())),
    };
    let option_id = body_str(&body, &["optionId"]).unwrap_or_default();
    let option_name = body_str(&body, &["optionName"]).unwrap_or_default();
    let person = sess.person_unique.clone();
    let record_id = Uuid::new_v4().to_string();

    let mut client = shared::db::acquire(&pool).await?;
    // 投票=原子地「写投票记录」+「topic 票数 +1」，二写须同事务：否则 INSERT 成功而
    // UPDATE 失败会留下有记录却未计数的态（计数与记录数永久不一致）。
    let tx = client.transaction().await?;
    let inserted = tx
        .execute(
            "INSERT INTO x_bbs_vote_record (id, topic_id, person, option_id, option_name) \
             VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (topic_id, person) DO NOTHING",
            &[&record_id, &topic_id, &person, &option_id, &option_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if inserted > 0 {
        tx.execute(
            "UPDATE x_bbs_topic SET vote_count = vote_count + 1 WHERE id = $1 AND deleted_at IS NULL",
            &[&topic_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    tx.commit().await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(record_id)),
            ("subjectId".to_string(), Value::String(topic_id)),
            ("voted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// PUT user/subject/voterecord/list/page/{page}/count/{count} — 投票记录分页。
#[allow(non_snake_case)]
pub async fn u2_voterecord_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let topic_id = match body_str(&body, &["subjectId", "topicId"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("subjectId is required".to_string())),
    };
    let (count, offset) = shared::response::page_window(page, count)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, person, option_id, option_name FROM x_bbs_vote_record \
             WHERE topic_id = $1 ORDER BY create_time DESC LIMIT $2 OFFSET $3",
            &[&topic_id, &count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_vote_record WHERE topic_id = $1",
            &[&topic_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                (
                    "person".to_string(),
                    r.get::<_, Option<String>>("person")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "optionId".to_string(),
                    r.get::<_, Option<String>>("option_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "optionName".to_string(),
                    r.get::<_, Option<String>>("option_name")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total_row.get::<_, i64>(0))),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// PUT user/subject/my/list/page/{page}/count/{count} — 我的主题分页（按会话人）。
#[allow(non_snake_case)]
pub async fn u2_my_subject_list(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((page, count)): Path<(i64, i64)>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    // 会话优先，兼容 body 显式传 creator 的管理查询。
    let person =
        body_str(&body, &["creator", "person"]).unwrap_or_else(|| session.person_unique.clone());
    let (count, offset) = shared::response::page_window(page, count)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, title, content, creator, forum_id, create_time::text AS create_time \
             FROM x_bbs_topic WHERE deleted_at IS NULL AND (creator = $1 OR author_id = $1) \
             ORDER BY create_time DESC LIMIT $2 OFFSET $3",
            &[&person, &count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic WHERE deleted_at IS NULL AND (creator = $1 OR author_id = $1)",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                ("title".to_string(), Value::String(r.get("title"))),
                (
                    "content".to_string(),
                    r.get::<_, Option<String>>("content")
                        .map(Value::String)
                        .unwrap_or_else(|| Value::String(String::new())),
                ),
                (
                    "creator".to_string(),
                    r.get::<_, Option<String>>("creator")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "forumId".to_string(),
                    r.get::<_, Option<String>>("forum_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "createTime".to_string(),
                    r.get::<_, Option<String>>("create_time")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total_row.get::<_, i64>(0))),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

/// PUT user/reply/my/list/page/{page}/count/{count} — 我的回复分页。
#[allow(non_snake_case)]
pub async fn u2_my_reply_list(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((page, count)): Path<(i64, i64)>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let person =
        body_str(&body, &["creator", "person"]).unwrap_or_else(|| session.person_unique.clone());
    let (count, offset) = shared::response::page_window(page, count)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, topic_id, content, creator, create_time::text AS create_time \
             FROM x_bbs_reply WHERE deleted_at IS NULL AND (creator = $1 OR author_id = $1) \
             ORDER BY create_time DESC LIMIT $2 OFFSET $3",
            &[&person, &count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_reply WHERE deleted_at IS NULL AND (creator = $1 OR author_id = $1)",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                (
                    "topicId".to_string(),
                    r.get::<_, Option<String>>("topic_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                ("content".to_string(), Value::String(r.get("content"))),
                (
                    "creator".to_string(),
                    r.get::<_, Option<String>>("creator")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "createTime".to_string(),
                    r.get::<_, Option<String>>("create_time")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total_row.get::<_, i64>(0))),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

// ══════════════════════════════════════════════════════════════════
// reply 域（4 条缺口）
// ══════════════════════════════════════════════════════════════════

/// GET reply/{id} — 单条回复。
#[allow(non_snake_case)]
pub async fn u2_reply_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, topic_id, content, creator, accepted, create_time::text FROM x_bbs_reply \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                (
                    "topicId".to_string(),
                    r.get::<_, Option<String>>("topic_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                ("content".to_string(), Value::String(r.get("content"))),
                (
                    "creator".to_string(),
                    r.get::<_, Option<String>>("creator")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "accepted".to_string(),
                    Value::Bool(r.get::<_, Option<bool>>("accepted").unwrap_or(false)),
                ),
                (
                    "createTime".to_string(),
                    r.get::<_, Option<String>>("create_time")
                        .map(Value::String)
                        .unwrap_or(Value::String(String::new())),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("reply not found"))),
    }
}

/// PUT reply/filter/list/page/{page}/count/{count} — 回复分页（可按 topicId 过滤）。
#[allow(non_snake_case)]
pub async fn u2_reply_filter_list(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let (count, offset) = shared::response::page_window(page, count)?;
    let client = shared::db::acquire(&pool).await?;
    let (rows, total) = match body_str(&body, &["topicId", "subjectId"]) {
        Some(topic_id) => {
            let rows = client
                .query(
                    "SELECT id, topic_id, content, creator, create_time::text FROM x_bbs_reply \
                     WHERE deleted_at IS NULL AND topic_id = $1 \
                     ORDER BY create_time DESC LIMIT $2 OFFSET $3",
                    &[&topic_id, &count, &offset],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let t = client
                .query_one(
                    "SELECT COUNT(*) FROM x_bbs_reply WHERE deleted_at IS NULL AND topic_id = $1",
                    &[&topic_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            (rows, t.get::<_, i64>(0))
        }
        None => {
            let rows = client
                .query(
                    "SELECT id, topic_id, content, creator, create_time::text FROM x_bbs_reply \
                     WHERE deleted_at IS NULL ORDER BY create_time DESC LIMIT $1 OFFSET $2",
                    &[&count, &offset],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let t = client
                .query_one(
                    "SELECT COUNT(*) FROM x_bbs_reply WHERE deleted_at IS NULL",
                    &[],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            (rows, t.get::<_, i64>(0))
        }
    };
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                (
                    "topicId".to_string(),
                    r.get::<_, Option<String>>("topic_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                ("content".to_string(), Value::String(r.get("content"))),
                (
                    "creator".to_string(),
                    r.get::<_, Option<String>>("creator")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "createTime".to_string(),
                    r.get::<_, Option<String>>("create_time")
                        .map(Value::String)
                        .unwrap_or(Value::String(String::new())),
                ),
            ]))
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

/// POST user/reply — 发表回复（o2server ReplyInfoManagerUserAction.save）。
#[allow(non_snake_case)]
pub async fn u2_user_reply_save(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let sess = crate::require_session(session)?;
    let content = match body_str(&body, &["content"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("content is required".to_string())),
    };
    let topic_id = body_str(&body, &["topicId", "subjectId"]).unwrap_or_default();
    // creator 以会话登录人为事实源：客户端传值可伪造归属（冒名回帖）
    let creator = sess.person_unique.clone();
    let id = Uuid::new_v4().to_string();

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO x_bbs_reply (id, topic_id, content, creator, create_time) \
             VALUES ($1, $2, $3, $4, NOW())",
            &[&id, &topic_id, &content, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("topicId".to_string(), Value::String(topic_id)),
        ]),
    ))))
}

/// PUT user/reply/accept — 采纳回复（owner 门禁：仅主题所有者可采纳）。
#[allow(non_snake_case)]
pub async fn u2_user_reply_accept(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let subject_id = match body_str(&body, &["subjectId", "topicId"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("subjectId is required".to_string())),
    };
    let reply_id = match body_str(&body, &["replyId", "id"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("replyId is required".to_string())),
    };
    match gate_topic_owner(&pool, &subject_id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("subject not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            // 同 u2_subject_accept_reply：跨表不变量对原子化。
            let mut client = shared::db::acquire(&pool).await?;
            let tx = client.transaction().await?;
            // R622b：事务内、任何写之前校验回帖属于被采纳主题，杜绝跨主题污染。
            let belongs = tx
                .query_opt(
                    "SELECT 1 FROM x_bbs_reply WHERE id = $1 AND topic_id = $2 AND deleted_at IS NULL",
                    &[&reply_id, &subject_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if belongs.is_none() {
                tx.commit().await?;
                return Ok(Json(ActionResult::error("reply not found in subject")));
            }
            tx.execute(
                "UPDATE x_bbs_reply SET accepted = true WHERE id = $1 AND deleted_at IS NULL",
                &[&reply_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            tx.execute(
                "UPDATE x_bbs_topic SET accept_reply_id = $1 WHERE id = $2 AND deleted_at IS NULL",
                &[&reply_id, &subject_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            tx.commit().await?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("subjectId".to_string(), Value::String(subject_id)),
                    ("acceptReplyId".to_string(), Value::String(reply_id)),
                ]),
            ))))
        }
    }
}

/// DELETE user/reply/{id} — 软删回复（owner 门禁）。
#[allow(non_snake_case)]
pub async fn u2_user_reply_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    match gate_reply_owner(&pool, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("reply not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_bbs_reply SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
            ))))
        }
    }
}

// ══════════════════════════════════════════════════════════════════
// user/forum 域（管理资源：require_admin）
// ══════════════════════════════════════════════════════════════════

/// POST user/forum — 创建论坛（admin）。
#[allow(non_snake_case)]
pub async fn u2_user_forum_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let name = match body_str(&body, &["name", "forumName"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("name is required".to_string())),
    };
    let description = body_str(&body, &["description"]).unwrap_or_default();
    let creator = session.person_unique.clone();
    let id = Uuid::new_v4().to_string();

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO x_bbs_forum (id, name, description, creator, create_time) \
             VALUES ($1, $2, $3, $4, NOW())",
            &[&id, &name, &description, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
        ]),
    ))))
}

/// DELETE user/forum/{id} — 软删论坛（admin）。
#[allow(non_snake_case)]
pub async fn u2_user_forum_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "UPDATE x_bbs_forum SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
    ))))
}

// ══════════════════════════════════════════════════════════════════
// section 域（6 条缺口）
// ══════════════════════════════════════════════════════════════════

fn section_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("name".to_string(), Value::String(row.get("name"))),
        ("forumId".to_string(), Value::String(row.get("forum_id"))),
        (
            "parentId".to_string(),
            row.get::<_, Option<String>>("parent_id")
                .map(Value::String)
                .unwrap_or(Value::Null),
        ),
        (
            "sort".to_string(),
            Value::Number(serde_json::Number::from(
                row.get::<_, Option<i32>>("sort").unwrap_or(0),
            )),
        ),
        (
            "description".to_string(),
            row_opt_json::<String>(row, "description").unwrap_or(Value::Null),
        ),
    ]))
}

async fn query_sections(
    client: &PgClient,
    where_clause: &str,
    param: &str,
) -> Result<Vec<Value>, AppError> {
    // where_clause 仅由本模块常量字面量传入。
    let sql = format!(
        "SELECT id, name, forum_id, parent_id, sort, description FROM x_bbs_section \
         WHERE deleted_at IS NULL AND {} ORDER BY sort, create_time",
        where_clause
    );
    let rows = client
        .query(sql.as_str(), &[&param])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows.iter().map(section_row_to_value).collect())
}

/// GET section/{id} — 版块详情。
#[allow(non_snake_case)]
pub async fn u2_section_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let data = query_sections(&client, "id = $1", &id).await?;
    match data.into_iter().next() {
        Some(v) => Ok(Json(ActionResult::success(v))),
        None => Ok(Json(ActionResult::error("section not found"))),
    }
}

/// GET section/viewsub/{sectionId} — 主版块的子版块。
#[allow(non_snake_case)]
pub async fn u2_section_viewsub(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let data = query_sections(&client, "parent_id = $1", &id).await?;
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET user/section/forum/{forumId} — 论坛下的版块。
#[allow(non_snake_case)]
pub async fn u2_user_section_forum(
    pool: Extension<Pool>,
    Path(forum_id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let data = query_sections(&client, "forum_id = $1", &forum_id).await?;
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// GET user/section/sub/{sectionId} — 子版块全量（管理视图）。
#[allow(non_snake_case)]
pub async fn u2_user_section_sub(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    u2_section_viewsub(pool, Path(id)).await
}

/// POST user/section — 创建版块（admin）。
#[allow(non_snake_case)]
pub async fn u2_user_section_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let name = match body_str(&body, &["name", "sectionName"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("name is required".to_string())),
    };
    let forum_id = match body_str(&body, &["forumId"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("forumId is required".to_string())),
    };
    let parent_id = body_str(&body, &["parentId", "mainSectionId"]).unwrap_or_default();
    let description = body_str(&body, &["description"]).unwrap_or_default();
    let creator = session.person_unique.clone();
    let id = Uuid::new_v4().to_string();

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO x_bbs_section (id, forum_id, name, parent_id, description, creator, create_time) \
             VALUES ($1, $2, $3, NULLIF($4, ''), $5, $6, NOW())",
            &[&id, &forum_id, &name, &parent_id, &description, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("forumId".to_string(), Value::String(forum_id)),
        ]),
    ))))
}

/// DELETE user/section/{id} — 软删版块（admin）。
#[allow(non_snake_case)]
pub async fn u2_user_section_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "UPDATE x_bbs_section SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
    ))))
}

/// DELETE user/section/force/{id} — 物理删除版块（admin）。
#[allow(non_snake_case)]
pub async fn u2_user_section_delete_force(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute("DELETE FROM x_bbs_section WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
    ))))
}

// ══════════════════════════════════════════════════════════════════
// user/role 域（11 条；写操作 admin）
// ══════════════════════════════════════════════════════════════════

fn role_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "name".to_string(),
            row_opt_json::<String>(row, "name").unwrap_or(Value::Null),
        ),
        (
            "code".to_string(),
            row_opt_json::<String>(row, "code").unwrap_or(Value::Null),
        ),
        (
            "description".to_string(),
            row_opt_json::<String>(row, "description").unwrap_or(Value::Null),
        ),
        (
            "forumId".to_string(),
            row_opt_json::<String>(row, "forum_id").unwrap_or(Value::Null),
        ),
        (
            "sectionId".to_string(),
            row_opt_json::<String>(row, "section_id").unwrap_or(Value::Null),
        ),
    ]))
}

/// GET user/role/{id} — BBS 角色详情。
#[allow(non_snake_case)]
pub async fn u2_role_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, code, description, forum_id, section_id FROM x_bbs_role \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match rows.first() {
        Some(r) => Ok(Json(ActionResult::success(role_row_to_value(r)))),
        None => Ok(Json(ActionResult::error("role not found"))),
    }
}

/// GET user/role/all — BBS 角色全量（对齐 o2server RoleInfoAction.listAll，读 x_bbs_role）。
#[allow(non_snake_case)]
pub async fn u2_role_all(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, code, description, forum_id, section_id FROM x_bbs_role \
             WHERE deleted_at IS NULL ORDER BY create_time",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(role_row_to_value).collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// POST user/role — 创建角色（admin）。
#[allow(non_snake_case)]
pub async fn u2_role_save(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let name = match body_str(&body, &["name", "roleName"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("name is required".to_string())),
    };
    let code = body_str(&body, &["code", "roleCode"]).unwrap_or_else(|| name.clone());
    let description = body_str(&body, &["description"]).unwrap_or_default();
    let forum_id = body_str(&body, &["forumId"]).unwrap_or_default();
    let section_id = body_str(&body, &["sectionId"]).unwrap_or_default();
    let creator = session.person_unique.clone();
    let id = Uuid::new_v4().to_string();

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO x_bbs_role (id, name, code, description, forum_id, section_id, creator) \
             VALUES ($1, $2, $3, $4, NULLIF($5,''), NULLIF($6,''), $7)",
            &[
                &id,
                &name,
                &code,
                &description,
                &forum_id,
                &section_id,
                &creator,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("code".to_string(), Value::String(code)),
        ]),
    ))))
}

/// DELETE user/role/{id} — 软删角色（admin）。
#[allow(non_snake_case)]
pub async fn u2_role_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "UPDATE x_bbs_role SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
    ))))
}

async fn list_roles_by_column(pool: Extension<Pool>, column: &str, value: &str) -> ApiResult {
    // column 仅来自本文件两处常量调用（"forum_id" / "section_id"）。
    let sql = format!(
        "SELECT id, name, code, description, forum_id, section_id FROM x_bbs_role \
         WHERE deleted_at IS NULL AND {} = $1 ORDER BY create_time",
        column
    );
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(sql.as_str(), &[&value])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(role_row_to_value).collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// PUT user/role/forum/{forumId} — 按论坛列角色。
#[allow(non_snake_case)]
pub async fn u2_role_list_by_forum(
    pool: Extension<Pool>,
    Path(forum_id): Path<String>,
) -> ApiResult {
    list_roles_by_column(pool, "forum_id", &forum_id).await
}

/// PUT user/role/section/{sectionId} — 按版块列角色。
#[allow(non_snake_case)]
pub async fn u2_role_list_by_section(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    list_roles_by_column(pool, "section_id", &id).await
}

async fn resolve_role_id(
    client: &PgClient,
    role_id: Option<String>,
    role_code: Option<String>,
) -> Result<Option<String>, AppError> {
    if let Some(id) = role_id {
        return Ok(Some(id));
    }
    if let Some(code) = role_code {
        let row = client
            .query_opt(
                "SELECT id FROM x_bbs_role WHERE code = $1 AND deleted_at IS NULL",
                &[&code],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return Ok(row.map(|r| r.get::<_, String>("id")));
    }
    Ok(None)
}

async fn insert_bind(
    client: &PgClient,
    role_id: &str,
    object_type: &str,
    object_code: &str,
    object_name: &str,
    creator: &str,
) -> Result<(), AppError> {
    let id = Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_bbs_role_bind (id, role_id, object_type, object_code, object_name, creator) \
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[&id, &role_id, &object_type, &object_code, &object_name, &creator],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(())
}

fn bind_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("roleId".to_string(), Value::String(row.get("role_id"))),
        (
            "objectType".to_string(),
            row_opt_json::<String>(row, "object_type").unwrap_or(Value::Null),
        ),
        (
            "objectCode".to_string(),
            row_opt_json::<String>(row, "object_code").unwrap_or(Value::Null),
        ),
        (
            "objectName".to_string(),
            row_opt_json::<String>(row, "object_name").unwrap_or(Value::Null),
        ),
    ]))
}

/// PUT user/role/bind/object — 绑定对象到角色（admin）。
#[allow(non_snake_case)]
pub async fn u2_role_bind_object(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let role_id = {
        let client = shared::db::acquire(&pool).await?;
        resolve_role_id(
            &client,
            body_str(&body, &["roleId"]),
            body_str(&body, &["roleCode"]),
        )
        .await?
    };
    let Some(role_id) = role_id else {
        return Err(AppError::BadRequest(
            "roleId or valid roleCode required".to_string(),
        ));
    };
    let objects = body
        .get("objects")
        .or_else(|| body.get("personList"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut bound = 0usize;
    let mut client = shared::db::acquire(&pool).await?;
    // N 次绑定插入事务化：中途失败整体回滚，不留半绑定中间态。
    let tx = client.transaction().await?;
    for obj in objects {
        let object_type = obj
            .get("type")
            .or_else(|| obj.get("objectType"))
            .and_then(|v| v.as_str())
            .unwrap_or("person")
            .to_string();
        let object_code = obj
            .get("code")
            .or_else(|| obj.get("objectCode"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let object_name = obj
            .get("name")
            .or_else(|| obj.get("objectName"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        insert_bind(
            tx.client(),
            &role_id,
            &object_type,
            &object_code,
            &object_name,
            &session.person_unique,
        )
        .await?;
        bound += 1;
    }
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("roleId".to_string(), Value::String(role_id)),
            (
                "bound".to_string(),
                Value::Number(serde_json::Number::from(bound as i64)),
            ),
        ]),
    ))))
}

/// PUT user/role/bind/role — 把人绑定到一组角色（admin）。
#[allow(non_snake_case)]
pub async fn u2_role_bind_user(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let person = match body_str(&body, &["personCode", "userCode", "person"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("personCode is required".to_string())),
    };
    let role_ids = body
        .get("roleIds")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut bound = 0usize;
    let mut client = shared::db::acquire(&pool).await?;
    // N 次绑定插入事务化：中途失败整体回滚，不留半绑定中间态。
    let tx = client.transaction().await?;
    for rid in role_ids {
        let Some(rid) = rid.as_str().map(String::from) else {
            continue;
        };
        insert_bind(
            tx.client(),
            &rid,
            "person",
            &person,
            "",
            &session.person_unique,
        )
        .await?;
        bound += 1;
    }
    tx.commit().await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("personCode".to_string(), Value::String(person)),
            (
                "bound".to_string(),
                Value::Number(serde_json::Number::from(bound as i64)),
            ),
        ]),
    ))))
}

async fn binds_for_role(client: &PgClient, role_id: &str) -> Result<Vec<Value>, AppError> {
    let rows = client
        .query(
            "SELECT id, role_id, object_type, object_code, object_name FROM x_bbs_role_bind WHERE role_id = $1",
            &[&role_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows.iter().map(bind_row_to_value).collect())
}

/// PUT user/role/rolecode/selected — 按 roleCode 列绑定对象。
#[allow(non_snake_case)]
pub async fn u2_role_selected_by_code(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let code = match body_str(&body, &["roleCode", "code"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("roleCode is required".to_string())),
    };
    let client = shared::db::acquire(&pool).await?;
    let role_id = resolve_role_id(&client, None, Some(code)).await?;
    let Some(role_id) = role_id else {
        return Ok(Json(ActionResult::error("role not found")));
    };
    let data = binds_for_role(&client, &role_id).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("roleId".to_string(), Value::String(role_id)),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

async fn roles_bound_to(
    client: &PgClient,
    object_type: &str,
    object_code: &str,
) -> Result<Vec<Value>, AppError> {
    // object_type 仅由本模块常量字面量（"unit"/"person"）传入。
    let sql = format!(
        "SELECT r.id, r.name, r.code, r.description, r.forum_id, r.section_id \
         FROM x_bbs_role r JOIN x_bbs_role_bind b ON b.role_id = r.id \
         WHERE r.deleted_at IS NULL AND b.object_type = '{}' AND b.object_code = $1",
        object_type
    );
    let rows = client
        .query(sql.as_str(), &[&object_code])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows.iter().map(role_row_to_value).collect())
}

/// PUT user/role/unit/selected — 按组织列出已绑角色。
#[allow(non_snake_case)]
pub async fn u2_role_by_unit(pool: Extension<Pool>, body: axum::extract::Json<Value>) -> ApiResult {
    let unit = match body_str(&body, &["unitCode", "unit"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("unitCode is required".to_string())),
    };
    let client = shared::db::acquire(&pool).await?;
    let data = roles_bound_to(&client, "unit", &unit).await?;
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// PUT user/role/user/selected — 按人列出已绑角色。
#[allow(non_snake_case)]
pub async fn u2_role_by_user(pool: Extension<Pool>, body: axum::extract::Json<Value>) -> ApiResult {
    let person = match body_str(&body, &["personCode", "userCode", "person"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("personCode is required".to_string())),
    };
    let client = shared::db::acquire(&pool).await?;
    let data = roles_bound_to(&client, "person", &person).await?;
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

// ══════════════════════════════════════════════════════════════════
// permission 域（4 条新实现 + 2 条重挂既有 handler）
// ══════════════════════════════════════════════════════════════════

fn permission_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "code".to_string(),
            row_opt_json::<String>(row, "code").unwrap_or(Value::Null),
        ),
        (
            "name".to_string(),
            row_opt_json::<String>(row, "name").unwrap_or(Value::Null),
        ),
        (
            "forumId".to_string(),
            row_opt_json::<String>(row, "forum_id").unwrap_or(Value::Null),
        ),
        (
            "sectionId".to_string(),
            row_opt_json::<String>(row, "section_id").unwrap_or(Value::Null),
        ),
        (
            "roleCode".to_string(),
            row_opt_json::<String>(row, "role_code").unwrap_or(Value::Null),
        ),
        (
            "maxReply".to_string(),
            Value::Number(serde_json::Number::from(row.get::<_, i64>("max_reply"))),
        ),
        ("publish".to_string(), Value::Bool(row.get("publish"))),
        ("reply".to_string(), Value::Bool(row.get("reply"))),
        ("visible".to_string(), Value::Bool(row.get("visible"))),
    ]))
}

/// GET permission — 全局权限概要（x_bbs_permission 聚合）。
#[allow(non_snake_case)]
pub async fn u2_permission_root(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_permission WHERE deleted_at IS NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total_row.get::<_, i64>(0))),
            ),
            // 无显式权限配置时与 o2server 默认一致：登录即可发帖回帖。
            ("defaultPublishable".to_string(), Value::Bool(true)),
            ("defaultReplyPublishable".to_string(), Value::Bool(true)),
        ]),
    ))))
}

async fn permissions_by_column(pool: Extension<Pool>, column: &str, value: &str) -> ApiResult {
    // column 仅来自本文件常量调用（forum_id / section_id / role_code）。
    let sql = format!(
        "SELECT id, code, name, forum_id, section_id, role_code, max_reply, publish, reply, visible \
         FROM x_bbs_permission WHERE deleted_at IS NULL AND {} = $1",
        column
    );
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(sql.as_str(), &[&value])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(permission_row_to_value).collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn u2_permission_admin_forum(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    permissions_by_column(pool, "forum_id", &id).await
}

#[allow(non_snake_case)]
pub async fn u2_permission_admin_section(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> ApiResult {
    permissions_by_column(pool, "section_id", &id).await
}

#[allow(non_snake_case)]
pub async fn u2_permission_admin_role(
    pool: Extension<Pool>,
    Path(code): Path<String>,
) -> ApiResult {
    permissions_by_column(pool, "role_code", &code).await
}

// ══════════════════════════════════════════════════════════════════
// setting 域（5 条；写操作 admin）
// ══════════════════════════════════════════════════════════════════

fn setting_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "name".to_string(),
            row_opt_json::<String>(row, "name").unwrap_or(Value::Null),
        ),
        (
            "code".to_string(),
            row_opt_json::<String>(row, "code").unwrap_or(Value::Null),
        ),
        (
            "value".to_string(),
            row_opt_json::<String>(row, "value").unwrap_or(Value::Null),
        ),
    ]))
}

async fn query_settings(
    client: &PgClient,
    filter: Option<(&str, &str)>,
) -> Result<Vec<Value>, AppError> {
    let rows = match filter {
        Some((col, val)) => {
            // col 仅由本模块常量字面量传入（"code"/"id"）。
            let sql = format!(
                "SELECT id, name, code, value FROM x_bbs_config_setting \
                 WHERE deleted_at IS NULL AND {} = $1 ORDER BY code",
                col
            );
            client.query(sql.as_str(), &[&val]).await
        }
        None => {
            client
                .query(
                    "SELECT id, name, code, value FROM x_bbs_config_setting \
                     WHERE deleted_at IS NULL ORDER BY code",
                    &[],
                )
                .await
        }
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows.iter().map(setting_row_to_value).collect())
}

/// GET setting/bbsName — 论坛名称（BBS_NAME 配置，缺省 O2社区）。
#[allow(non_snake_case)]
pub async fn u2_setting_bbs_name(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let data = query_settings(&client, Some(("code", "BBS_NAME"))).await?;
    let name = data
        .first()
        .and_then(|v| v.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("O2社区")
        .to_string();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("bbsName".to_string(), Value::String(name))]),
    ))))
}

/// GET user/setting/{id} — 单条配置。
#[allow(non_snake_case)]
pub async fn u2_setting_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let data = query_settings(&client, Some(("id", &id))).await?;
    match data.into_iter().next() {
        Some(v) => Ok(Json(ActionResult::success(v))),
        None => Ok(Json(ActionResult::error("setting not found"))),
    }
}

/// GET user/setting/all — 全量配置。
#[allow(non_snake_case)]
pub async fn u2_setting_all(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let data = query_settings(&client, None).await?;
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// PUT user/setting — 更新/新增配置（admin；按 id 更新，未命中则插入）。
#[allow(non_snake_case)]
pub async fn u2_setting_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let code = match body_str(&body, &["code"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("code is required".to_string())),
    };
    let value = body_str(&body, &["value"]).unwrap_or_default();
    let name = body_str(&body, &["name"]).unwrap_or_else(|| code.clone());
    let creator = session.person_unique.clone();
    let id = body_str(&body, &["id"]).unwrap_or_else(|| Uuid::new_v4().to_string());

    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute(
            "UPDATE x_bbs_config_setting SET value = $1, name = $2, update_time = NOW() \
             WHERE id = $3 AND deleted_at IS NULL",
            &[&value, &name, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if affected == 0 {
        client
            .execute(
                "INSERT INTO x_bbs_config_setting (id, name, code, value, creator) VALUES ($1, $2, $3, $4, $5)",
                &[&id, &name, &code, &value, &creator],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("code".to_string(), Value::String(code)),
            ("value".to_string(), Value::String(value)),
            ("updated".to_string(), Value::Bool(affected > 0)),
        ]),
    ))))
}

/// PUT user/setting/code — 按 code 查配置（o2server getByCode）。
#[allow(non_snake_case)]
pub async fn u2_setting_get_by_code(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let code = match body_str(&body, &["code"]) {
        Some(v) => v,
        None => return Err(AppError::BadRequest("code is required".to_string())),
    };
    let client = shared::db::acquire(&pool).await?;
    let data = query_settings(&client, Some(("code", &code))).await?;
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

// ══════════════════════════════════════════════════════════════════
// userinfo 域（2 条）
// ══════════════════════════════════════════════════════════════════

/// GET userinfo/update/nick/name/{person}?nickname= — 更新 BBS 昵称（UPSERT）。
/// 仅本人或管理员可改他人昵称（路径含 person 但此前无校验=可改任意人昵称）。
#[allow(non_snake_case)]
pub async fn u2_userinfo_update_nick(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(person): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    if person != session.person_unique {
        u2_require_admin(&pool.0, &session).await?;
    }
    let nickname = q
        .get("nickname")
        .or_else(|| q.get("nickName"))
        .cloned()
        .filter(|s| !s.trim().is_empty());
    let Some(nickname) = nickname else {
        return Err(AppError::BadRequest(
            "nickname query param is required".to_string(),
        ));
    };
    let client = shared::db::acquire(&pool).await?;

    let existing = client
        .query_opt(
            "SELECT id FROM x_bbs_user_info WHERE person = $1 AND deleted_at IS NULL",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match existing {
        Some(row) => {
            let id: String = row.get("id");
            client
                .execute(
                    "UPDATE x_bbs_user_info SET nick_name = $1, update_time = NOW() WHERE id = $2",
                    &[&nickname, &id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("person".to_string(), Value::String(person)),
                    ("nickname".to_string(), Value::String(nickname)),
                    ("updated".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
        None => {
            let id = Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO x_bbs_user_info (id, person, nick_name) VALUES ($1, $2, $3)",
                    &[&id, &person, &nickname],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("person".to_string(), Value::String(person)),
                    ("nickname".to_string(), Value::String(nickname)),
                    ("updated".to_string(), Value::Bool(false)),
                ]),
            ))))
        }
    }
}

/// PUT userinfo/filterUserInfo — 按昵称模糊过滤 BBS 用户。
#[allow(non_snake_case)]
pub async fn u2_userinfo_filter(
    pool: Extension<Pool>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = match body_str(&body, &["name", "nickName", "key"]) {
        Some(key) => {
            let pattern = format!("%{}%", like_escape(&key));
            client
                .query(
                    "SELECT id, person, nick_name, icon, signature FROM x_bbs_user_info \
                     WHERE deleted_at IS NULL AND nick_name ILIKE $1 ESCAPE '\\' \
                     ORDER BY create_time LIMIT 200",
                    &[&pattern],
                )
                .await
        }
        None => {
            client
                .query(
                    "SELECT id, person, nick_name, icon, signature FROM x_bbs_user_info \
                     WHERE deleted_at IS NULL ORDER BY create_time LIMIT 200",
                    &[],
                )
                .await
        }
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                (
                    "person".to_string(),
                    r.get::<_, Option<String>>("person")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "nickname".to_string(),
                    r.get::<_, Option<String>>("nick_name")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "icon".to_string(),
                    r.get::<_, Option<String>>("icon")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "signature".to_string(),
                    r.get::<_, Option<String>>("signature")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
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

// ══════════════════════════════════════════════════════════════════
// attachment / subjectattach 域（元数据真实 SQL；二进制流 501）
// ══════════════════════════════════════════════════════════════════

const ATTACHMENT_TABLE: &str = "x_bbs_attachment";
const SUBJECT_ATTACHMENT_TABLE: &str = "x_bbs_subject_attachment";

fn attachment_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        (
            "subjectId".to_string(),
            row_opt_json::<String>(row, "subject_id").unwrap_or(Value::Null),
        ),
        (
            "name".to_string(),
            row_opt_json::<String>(row, "name").unwrap_or(Value::Null),
        ),
        (
            "extension".to_string(),
            row_opt_json::<String>(row, "extension").unwrap_or(Value::Null),
        ),
        (
            "url".to_string(),
            row_opt_json::<String>(row, "url").unwrap_or(Value::Null),
        ),
        (
            "description".to_string(),
            row_opt_json::<String>(row, "description").unwrap_or(Value::Null),
        ),
        (
            "length".to_string(),
            Value::Number(serde_json::Number::from(
                row.get::<_, Option<i64>>("length").unwrap_or(0),
            )),
        ),
    ]))
}

/// GET attachment/{id} — 附件元数据。
#[allow(non_snake_case)]
pub async fn u2_attachment_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, subject_id, name, extension, url, description, length FROM x_bbs_attachment \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match rows.first() {
        Some(r) => Ok(Json(ActionResult::success(attachment_row_to_value(r)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

/// GET attachment/list/subject/{subjectId} — 按主题列附件。
#[allow(non_snake_case)]
pub async fn u2_attachment_list_by_subject(
    pool: Extension<Pool>,
    Path(subject_id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, subject_id, name, extension, url, description, length FROM x_bbs_attachment \
             WHERE subject_id = $1 AND deleted_at IS NULL ORDER BY create_time LIMIT 100",
            &[&subject_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(attachment_row_to_value).collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// DELETE attachment/{id} — 软删附件（owner 门禁）。
#[allow(non_snake_case)]
pub async fn u2_attachment_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    match gate_attachment_owner(&pool, ATTACHMENT_TABLE, &id, &session.person_unique).await? {
        U2Gate::NotFound => Ok(Json(ActionResult::error("attachment not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_bbs_attachment SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
            ))))
        }
    }
}

/// GET subjectattach/{id} — 主题附件元数据。
#[allow(non_snake_case)]
pub async fn u2_subjectattach_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, subject_id, name, extension, url, description, length FROM x_bbs_subject_attachment \
             WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match rows.first() {
        Some(r) => Ok(Json(ActionResult::success(attachment_row_to_value(r)))),
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

/// GET subjectattach/list/subject/{id} — 真实查询（替换 unwrap_or_default 存根）。
#[allow(non_snake_case)]
pub async fn u2_subjectattach_list(
    pool: Extension<Pool>,
    Path(subject_id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, subject_id, name, extension, url, description, length FROM x_bbs_subject_attachment \
             WHERE subject_id = $1 AND deleted_at IS NULL ORDER BY create_time LIMIT 100",
            &[&subject_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(attachment_row_to_value).collect();
    let total_data = data.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total_data as i64,
        0,
    )))
}

/// GET subjectattach/{id}/binary/base64/{size} — 存量字节转 base64。
/// o2server 版会按 size 缩放图片；无图像引擎时返回原始字节 base64（size 仅透传）。
#[allow(non_snake_case)]
pub async fn u2_subjectattach_base64(
    pool: Extension<Pool>,
    Path((id, size)): Path<(String, i64)>,
) -> ApiResult {
    if size <= 0 || size > 4096 {
        return Err(AppError::BadRequest(
            "size must be within (0, 4096]".to_string(),
        ));
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT content FROM x_bbs_subject_attachment WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => {
            let content: Option<Vec<u8>> = r.get("content");
            match content {
                Some(bytes) => Ok(Json(ActionResult::success(Value::Object(
                    serde_json::Map::from_iter([
                        ("id".to_string(), Value::String(id)),
                        (
                            "size".to_string(),
                            Value::Number(serde_json::Number::from(size)),
                        ),
                        ("base64".to_string(), Value::String(base64_encode(&bytes))),
                    ]),
                )))),
                None => Ok(Json(ActionResult::error(
                    "attachment has no binary content",
                ))),
            }
        }
        None => Ok(Json(ActionResult::error("attachment not found"))),
    }
}

/// DELETE subjectattach/{id} — 软删主题附件（owner 门禁）。
#[allow(non_snake_case)]
pub async fn u2_subjectattach_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    match gate_attachment_owner(&pool, SUBJECT_ATTACHMENT_TABLE, &id, &session.person_unique)
        .await?
    {
        U2Gate::NotFound => Ok(Json(ActionResult::error("attachment not found"))),
        U2Gate::Forbidden => Err(AppError::Forbidden),
        U2Gate::Allowed => {
            let client = shared::db::acquire(&pool).await?;
            let affected = client
                .execute(
                    "UPDATE x_bbs_subject_attachment SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                    &[&id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
            ))))
        }
    }
}

// ══════════════════════════════════════════════════════════════════
// shutup 补充 + subject 统计/搜索/过滤分页
// ══════════════════════════════════════════════════════════════════

/// GET shutup/get/shutup — 当前会话人的禁言记录。
#[allow(non_snake_case)]
pub async fn u2_shutup_get_mine(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> ApiResult {
    let person = session.person_unique.clone();
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, person, reason, create_time FROM x_bbs_shutup \
             WHERE person = $1 AND deleted_at IS NULL ORDER BY create_time DESC",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(r.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "person".to_string(),
                    r.get::<_, Option<String>>("person")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "reason".to_string(),
                    row_opt_json::<String>(r, "reason").unwrap_or(Value::Null),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        r.get::<_, Option<String>>("create_time")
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

/// DELETE shutup/{id} — 解除禁言（admin 门禁；对齐 ShutupAction.delete 管理语义）。
#[allow(non_snake_case)]
pub async fn u2_shutup_delete_admin(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let pool = pool.0;
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let affected = client
        .execute("DELETE FROM x_bbs_shutup WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(affected > 0))]),
    ))))
}

/// GET subject/statgrade/sectionName/{s}/subjectType/{t} — 按版块与类型统计等级分布。
#[allow(non_snake_case)]
pub async fn u2_statgrade(
    pool: Extension<Pool>,
    Path((section_name, subject_type)): Path<(String, String)>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT subject_grade, COUNT(*) AS total FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND ($1 = '-' OR section_name = $1) \
             AND ($2 = '-' OR subject_type = $2) GROUP BY subject_grade",
            &[&section_name, &subject_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut grades = serde_json::Map::new();
    let mut total = 0i64;
    for r in &rows {
        let count: i64 = r.get("total");
        total += count;
        let grade = r
            .get::<_, Option<String>>("subject_grade")
            .unwrap_or_else(|| "none".to_string());
        grades.insert(grade, Value::Number(serde_json::Number::from(count)));
    }
    grades.insert(
        "total".to_string(),
        Value::Number(serde_json::Number::from(total)),
    );
    Ok(Json(ActionResult::success(Value::Object(grades))))
}

/// PUT subject/search/list/page/{page}/count/{count} — 关键词参数化搜索。
#[allow(non_snake_case)]
pub async fn u2_subject_search_page(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let keyword = body_str(&body, &["keyword", "key", "title", "search"]).unwrap_or_default();
    let (count, offset) = shared::response::page_window(page, count)?;
    let client = shared::db::acquire(&pool).await?;

    if keyword.is_empty() {
        let rows = client
            .query(
                "SELECT id, title, content, creator, forum_id, author_id, section_name, create_time::text, is_top, is_cream, reply_count, view_count FROM x_bbs_topic WHERE deleted_at IS NULL \
                 ORDER BY create_time DESC LIMIT $1 OFFSET $2",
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
        return search_response(&rows, total_row.get::<_, i64>(0));
    }

    // 关键词走参数化 ILIKE + 通配符转义，杜绝注入通配扫描。
    let pattern = format!("%{}%", like_escape(&keyword));
    let rows = client
        .query(
            "SELECT id, title, content, creator, forum_id, author_id, section_name, create_time::text, is_top, is_cream, reply_count, view_count FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND (title ILIKE $1 ESCAPE '\\' OR content ILIKE $1 ESCAPE '\\') \
             ORDER BY create_time DESC LIMIT $2 OFFSET $3",
            &[&pattern, &count, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let total_row = client
        .query_one(
            "SELECT COUNT(*) FROM x_bbs_topic \
             WHERE deleted_at IS NULL AND (title ILIKE $1 ESCAPE '\\' OR content ILIKE $1 ESCAPE '\\')",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    search_response(&rows, total_row.get::<_, i64>(0))
}

fn search_response(rows: &[deadpool_postgres::tokio_postgres::Row], total: i64) -> ApiResult {
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                ("title".to_string(), Value::String(r.get("title"))),
                (
                    "content".to_string(),
                    r.get::<_, Option<String>>("content")
                        .map(Value::String)
                        .unwrap_or_else(|| Value::String(String::new())),
                ),
                (
                    "creator".to_string(),
                    r.get::<_, Option<String>>("creator")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "forumId".to_string(),
                    r.get::<_, Option<String>>("forum_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "author".to_string(),
                    r.get::<_, Option<String>>("author_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "sectionName".to_string(),
                    r.get::<_, Option<String>>("section_name")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "createTime".to_string(),
                    r.get::<_, Option<String>>("create_time")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "isTop".to_string(),
                    Value::Bool(r.get::<_, Option<bool>>("is_top").unwrap_or(false)),
                ),
                (
                    "creamed".to_string(),
                    Value::Bool(r.get::<_, Option<bool>>("is_cream").unwrap_or(false)),
                ),
                (
                    "replyCount".to_string(),
                    Value::Number(serde_json::Number::from(
                        r.get::<_, Option<i32>>("reply_count").unwrap_or(0),
                    )),
                ),
                (
                    "viewCount".to_string(),
                    Value::Number(serde_json::Number::from(
                        r.get::<_, Option<i32>>("view_count").unwrap_or(0),
                    )),
                ),
            ]))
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

/// POST subject/filter/listsubjectinfo/page/{page}/count/{count} — 带体过滤的分页。
#[allow(non_snake_case)]
pub async fn u2_subject_listsubjectinfo_page(
    pool: Extension<Pool>,
    Path((page, count)): Path<(i64, i64)>,
    body: axum::extract::Json<Value>,
) -> ApiResult {
    let (count, offset) = shared::response::page_window(page, count)?;
    let forum_id = body_str(&body, &["forumId"]);
    let subject_type = body_str(&body, &["subjectType"]);
    let creator = body_str(&body, &["creator", "person"]);

    // 占位符编号随过滤参数动态递增；page/count 为服务端解析的路径整数（可信），
    // LIMIT/OFFSET 直接内插，用户可控值一律占位符绑定。
    let mut conds: Vec<String> = vec!["deleted_at IS NULL".to_string()];
    let mut sparams: Vec<String> = Vec::new();
    if let Some(v) = forum_id {
        sparams.push(v);
        conds.push(format!("forum_id = ${}", sparams.len()));
    }
    if let Some(v) = subject_type {
        sparams.push(v);
        conds.push(format!("subject_type = ${}", sparams.len()));
    }
    if let Some(v) = creator {
        sparams.push(v);
        conds.push(format!(
            "(creator = ${0} OR author_id = ${0})",
            sparams.len()
        ));
    }
    let where_sql = conds.join(" AND ");
    let count_sql = format!("SELECT COUNT(*) FROM x_bbs_topic WHERE {}", where_sql);
    let select_sql = format!(
        "SELECT id, title, content, creator, forum_id, section_name, subject_type, author_id, create_time::text, is_top, is_cream, reply_count, view_count FROM x_bbs_topic \
         WHERE {} ORDER BY create_time DESC LIMIT {} OFFSET {}",
        where_sql, count, offset
    );

    let filter_params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> = sparams
        .iter()
        .map(|s| s as &(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync))
        .collect();

    let client = shared::db::acquire(&pool).await?;
    let total_row = client
        .query_one(count_sql.as_str(), &filter_params[..])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let rows = client
        .query(select_sql.as_str(), &filter_params[..])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(r.get("id"))),
                ("title".to_string(), Value::String(r.get("title"))),
                (
                    "content".to_string(),
                    r.get::<_, Option<String>>("content")
                        .map(Value::String)
                        .unwrap_or_else(|| Value::String(String::new())),
                ),
                (
                    "creator".to_string(),
                    r.get::<_, Option<String>>("creator")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "forumId".to_string(),
                    r.get::<_, Option<String>>("forum_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "sectionName".to_string(),
                    r.get::<_, Option<String>>("section_name")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "subjectType".to_string(),
                    r.get::<_, Option<String>>("subject_type")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "author".to_string(),
                    r.get::<_, Option<String>>("author_id")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "createTime".to_string(),
                    r.get::<_, Option<String>>("create_time")
                        .map(Value::String)
                        .unwrap_or(Value::Null),
                ),
                (
                    "isTop".to_string(),
                    Value::Bool(r.get::<_, Option<bool>>("is_top").unwrap_or(false)),
                ),
                (
                    "creamed".to_string(),
                    Value::Bool(r.get::<_, Option<bool>>("is_cream").unwrap_or(false)),
                ),
                (
                    "replyCount".to_string(),
                    Value::Number(serde_json::Number::from(
                        r.get::<_, Option<i32>>("reply_count").unwrap_or(0),
                    )),
                ),
                (
                    "viewCount".to_string(),
                    Value::Number(serde_json::Number::from(
                        r.get::<_, Option<i32>>("view_count").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total_row.get::<_, i64>(0))),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}
