// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json,
    extract::{Extension, Multipart, Path},
    http::HeaderMap,
};
use deadpool_postgres::Pool;
use serde::Serialize;
use serde_json::{Value, json};
use shared::error::AppError;
use shared::response::ActionResult;

use auth::SessionManager;
use base64::Engine;
use uuid::Uuid;

// 允许的 MIME 类型白名单（契约：jpeg/png/webp）
const ALLOWED_MIME_TYPES: &[&str] = &["image/jpeg", "image/png", "image/webp"];

// 最大文件大小（5MB）
pub const MAX_FILE_SIZE: u64 = 5 * 1024 * 1024;

// 头像存储目录（相对工作目录，不映射为 web 可访问路径）
pub const AVATAR_DIR: &str = "data/avatar";

// 头像信息响应 DTO
#[derive(Debug, Serialize)]
pub struct AvatarInfo {
    pub id: String,
    pub person_unique: String,
    pub mime_type: String,
    pub size: i64,
    pub url: String,
}

/// MIME 白名单校验
pub fn is_supported_mime(mime: &str) -> bool {
    ALLOWED_MIME_TYPES.contains(&mime)
}

/// 上传当前登录用户头像（PUT /person/icon）
///
/// 接收 multipart/form-data 文件，校验 MIME 白名单与 5MB 大小上限后写入
/// 本地目录 `data/avatar/{uuid}.{ext}`，DB `auth_person.icon` 存相对文件名。
///
/// # 参数
/// - `pool`: 数据库连接池
/// - `session_manager`: 会话管理器
/// - `headers`: 请求头，从中提取 Bearer token
/// - `mut form`: multipart 表单，包含头像文件字段
pub async fn upload(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    mut form: Multipart,
) -> Result<Json<ActionResult<AvatarInfo>>, AppError> {
    let token =
        shared::middleware::extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    // 从 multipart 中提取文件字段（按文件名判断，跳过普通表单字段）
    let mut file_data: Option<Vec<u8>> = None;
    let mut mime_type: Option<String> = None;
    let mut filename: Option<String> = None;

    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("表单解析失败".to_string()))?
    {
        if field.file_name().is_none() {
            continue;
        }
        mime_type = field.content_type().map(|s| s.to_string());
        filename = field.file_name().map(|f| f.to_string());
        file_data = Some(
            field
                .bytes()
                .await
                .map_err(|_| AppError::BadRequest("文件读取失败".to_string()))?
                .to_vec(),
        );
        break;
    }

    let data = match file_data {
        Some(d) => d,
        None => return Ok(Json(ActionResult::error("未提供头像文件"))),
    };

    // 文件大小校验（5MB 上限）
    if data.len() as u64 > MAX_FILE_SIZE {
        return Ok(Json(ActionResult::error("文件大小超过限制（最大 5MB）")));
    }

    // MIME 类型白名单校验
    let mime = mime_type.as_deref().unwrap_or("");
    if !is_supported_mime(mime) {
        return Ok(Json(ActionResult::error(
            "不支持的文件类型，仅允许: jpg, png, webp",
        )));
    }

    // Magic bytes 验证：防止 MIME 伪造
    if !validate_image_magic_bytes(&data, mime) {
        return Ok(Json(ActionResult::error("文件内容与 MIME 类型不匹配")));
    }

    let ext = get_extension(mime, &filename);
    let avatar_id = Uuid::new_v4().to_string();
    let rel_path = format!("{AVATAR_DIR}/{avatar_id}.{ext}");

    // 写入本地存储目录（不接入 file 模块、不承担文件迁移方案）
    tokio::fs::create_dir_all(AVATAR_DIR)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tokio::fs::write(&rel_path, &data)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let client = shared::db::acquire(&pool).await?;
    let rows_affected = client
        .execute(
            "UPDATE auth_person SET icon = $1, updated_at = NOW() \
             WHERE unique_id = $2 AND locked = false AND deleted_at IS NULL",
            &[&rel_path, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if rows_affected == 0 {
        let _ = tokio::fs::remove_file(&rel_path).await;
        return Ok(Json(ActionResult::error("user not found or disabled")));
    }

    let info = AvatarInfo {
        id: avatar_id,
        person_unique: session.person_unique,
        mime_type: mime.to_string(),
        size: data.len() as i64,
        url: rel_path,
    };

    Ok(Json(ActionResult::success(info)))
}

/// 获取当前登录用户头像（GET /person/icon）
pub async fn get_current_icon(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let token =
        shared::middleware::extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    load_icon_for_unique(&pool, &session.person_unique).await
}

/// 目标解析（t188 ⑥）：unique_id/id 经统一口径解析（unique_id 优先、歧义拒绝），
/// name 仅在唯一命中时兜底；绝不跨列 OR 猜测。
fn target_person_sql() -> String {
    format!(
        "SELECT id FROM auth_person \
         WHERE id = {} AND locked = false AND deleted_at IS NULL",
        shared::identity::resolve_expr("$1")
    )
}

/// 读权限（t188 ⑥）：目标行只对本人或管理员可见。
fn icon_read_sql() -> String {
    let caller = shared::identity::resolve_expr("$2");
    format!(
        "SELECT icon FROM auth_person ap WHERE ap.id = $1 \
         AND (ap.id = {caller} OR EXISTS(\
              SELECT 1 FROM auth_person_role pr JOIN auth_role r ON r.id = pr.role_id \
              WHERE pr.person_id = {caller} AND r.name = 'admin' \
                AND r.deleted_at IS NULL AND r.disable = false))"
    )
}

/// 获取指定用户头像（GET /icon/{person}，flag 支持 unique_id/name/id）
pub async fn get_icon(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    Path(person): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 校验请求方已登录
    let token =
        shared::middleware::extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    let client = shared::db::acquire(&pool).await?;
    let target = match client
        .query_opt(&target_person_sql(), &[&person])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    {
        Some(row) => Some(row.get::<_, String>("id")),
        None => {
            // name 兜底：只在恰好一人时命中，多人同名不猜。
            let rows = client
                .query(
                    "SELECT id FROM auth_person WHERE name = $1 \
                     AND locked = false AND deleted_at IS NULL ORDER BY id LIMIT 2",
                    &[&person],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            if rows.len() == 1 {
                Some(rows[0].get::<_, String>("id"))
            } else {
                None
            }
        }
    };
    let Some(target_id) = target else {
        return Ok(Json(ActionResult::error("用户不存在")));
    };

    let row = client
        .query_opt(&icon_read_sql(), &[&target_id, &session.person_unique])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(r) => {
            let icon: Option<String> = r.get("icon");
            Ok(render_icon(icon).await)
        }
        None => Err(AppError::Forbidden),
    }
}

/// 按 unique_id 读取用户头像文件并返回 base64
async fn load_icon_for_unique(
    pool: &Pool,
    person_unique: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT icon FROM auth_person WHERE unique_id = $1 AND locked = false AND deleted_at IS NULL",
            &[&person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(r) => {
            let icon: Option<String> = r.get("icon");
            Ok(render_icon(icon).await)
        }
        None => Ok(Json(ActionResult::error("用户不存在"))),
    }
}

/// 2026-10 安全审计（四轮 N2，纵深防御）：头像读路径只接受写侧
/// （upload 的 `data/avatar/{uuid}.{ext}`，见 :116）产出的严格形状——
/// 相对路径、无盘符/反斜杠/NUL、位于 `data/avatar/` 下且为单段文件名。
/// 若 `auth_person.icon` 列值经 DB 直写/迁移/他渠道被改为含 `..`、绝对路径
/// 或额外目录段，读侧一律按「无头像」处理，杜绝任意相对文件读。
fn is_safe_avatar_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.contains('\0') || rel.contains('\\') || rel.starts_with('/') {
        return false;
    }
    let rest = rel.strip_prefix(AVATAR_DIR).unwrap_or("");
    !rest.is_empty() && rest.starts_with('/') && !rest[1..].contains('/')
}

/// 读取存储文件并以 base64 返回；无头像或文件缺失时返回 exists=false
async fn render_icon(icon: Option<String>) -> Json<ActionResult<Value>> {
    let rel_path = icon
        .filter(|s| !s.is_empty())
        .filter(|s| is_safe_avatar_rel(s));
    match rel_path {
        Some(rel) => match tokio::fs::read(&rel).await {
            Ok(bytes) => {
                let avatar = base64::engine::general_purpose::STANDARD.encode(&bytes);
                Json(ActionResult::success(json!({
                    "avatar": avatar,
                    "mimeType": mime_from_path(&rel),
                    "exists": true,
                })))
            }
            Err(_) => Json(ActionResult::success(json!({
                "avatar": "",
                "exists": false,
            }))),
        },
        None => Json(ActionResult::success(json!({
            "avatar": "",
            "exists": false,
        }))),
    }
}

/// 依据存储路径推导 MIME 类型
fn mime_from_path(rel: &str) -> String {
    if rel.ends_with(".jpg") || rel.ends_with(".jpeg") {
        "image/jpeg".to_string()
    } else if rel.ends_with(".png") {
        "image/png".to_string()
    } else if rel.ends_with(".webp") {
        "image/webp".to_string()
    } else {
        "application/octet-stream".to_string()
    }
}

/// Magic bytes 验证：检查文件头是否符合常见图像格式
fn validate_image_magic_bytes(data: &[u8], mime: &str) -> bool {
    match mime {
        "image/jpeg" => data.len() >= 2 && data[0] == 0xFF && data[1] == 0xD8,
        "image/png" => {
            data.len() >= 8 && data.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])
        }
        "image/webp" => data.len() >= 12 && data.starts_with(b"RIFF") && &data[8..12] == b"WEBP",
        _ => false,
    }
}

/// 根据 MIME 类型或文件名提取文件扩展名
pub(crate) fn get_extension(mime: &str, filename: &Option<String>) -> String {
    match mime {
        "image/jpeg" => "jpg".to_string(),
        "image/png" => "png".to_string(),
        "image/webp" => "webp".to_string(),
        _ => {
            // 从文件名推断扩展名
            if let Some(name) = filename {
                if let Some(ext) = name.split('.').next_back() {
                    return ext.to_lowercase();
                }
            }
            "bin".to_string()
        }
    }
}

#[cfg(test)]
mod avatar_security_tests {
    use super::*;

    /// 四轮安全审计 N2 回归：头像读侧路径守卫必须对一切偏离写侧形状的
    /// `auth_person.icon` 值 fail-closed（无头像），杜绝任意相对文件读。
    #[test]
    fn avatar_read_side_guard_rejects_unsafe_rel() {
        // 写侧合法形状（data/avatar/{uuid}.{ext}）放行
        assert!(is_safe_avatar_rel(
            "data/avatar/6f1c2a9e-1111-2222-3333-444455556666.jpg"
        ));
        // 绝对路径 / 盘符 / 反斜杠 / 额外目录段 / .. / NUL / 空 / 目录本身：全拒
        assert!(!is_safe_avatar_rel("/etc/passwd"));
        assert!(!is_safe_avatar_rel(r"C:\windows\system.ini"));
        assert!(!is_safe_avatar_rel(r"data/avatar\..\..\evil"));
        assert!(!is_safe_avatar_rel("data/avatar/sub/x.png"));
        assert!(!is_safe_avatar_rel("data/avatar/../secret"));
        assert!(!is_safe_avatar_rel("data/avatar"));
        assert!(!is_safe_avatar_rel("other/x.png"));
        assert!(!is_safe_avatar_rel(""));
        assert!(!is_safe_avatar_rel("data/avatar/a\0b.png"));
    }

    /// t188 ⑥：头像读 SQL 不得跨列 OR 猜测身份，且必须带本人/管理员门。
    #[test]
    fn avatar_identity_sql_is_resolved_and_guarded() {
        let target = target_person_sql();
        assert!(
            target.contains("id = (SELECT"),
            "目标须经统一解析: {target}"
        );
        assert!(
            !target.contains("unique_id = $1 OR"),
            "不得跨列 OR: {target}"
        );

        let read = icon_read_sql();
        assert!(
            read.contains("ap.id = $1"),
            "必须锚定解析后的目标行: {read}"
        );
        assert!(
            read.contains("ap.id = (SELECT"),
            "调用者须经统一解析: {read}"
        );
        assert!(
            read.contains("r.name = 'admin'"),
            "须保留管理员正向: {read}"
        );
        assert!(!read.contains("unique_id = $2 OR"), "不得跨列 OR: {read}");
    }
}
