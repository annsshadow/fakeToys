// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::{Extension, Multipart, Path},
    http::HeaderMap,
    Json,
};
use base64::Engine;
use deadpool_postgres::Pool;
use serde_json::{json, Value};
use shared::error::AppError;
use shared::response::ActionResult;

use auth::SessionManager;

use crate::resolve_current_person_unique;

const MAX_ICON_SIZE: u64 = 5 * 1024 * 1024;

/// GET /api/person/icon/{person}
///
/// 需认证。支持按 unique_id、name 或 id 查询用户头像；仅本人或 admin 可读。
/// 返回 auth_person.icon 字段（base64 字符串），未设置时 icon 为空字符串、exists 为 false。
pub async fn get(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    Path(person): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R656: 验会话后不得丢弃身份——无凭据 401；跨人读他人头像 fail-closed 403。
    let token =
        shared::middleware::extract_token_from_headers(&headers).ok_or(AppError::Unauthorized)?;
    let session = session_manager
        .validate_session(&token)
        .await
        .ok_or(AppError::Unauthorized)?;

    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT icon, id, unique_id FROM auth_person \
             WHERE (unique_id = $1 OR name = $1 OR id = $1) \
             AND locked = false AND deleted_at IS NULL",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(r) => {
            // R656: 身份门——目标是本人或 admin 才放行，否则 403。
            let target_unique: String = r.get("unique_id");
            let target_id: String = r.get("id");
            if session.person_unique != target_unique
                && session.person_unique != target_id
                && !shared::middleware::is_admin(&pool, &session.person_unique).await
            {
                return Err(AppError::Forbidden);
            }
            let icon: Option<String> = r.get("icon");
            let icon_str = icon.unwrap_or_default();
            let exists = !icon_str.is_empty();
            Ok(Json(ActionResult::success(json!({
                "icon": icon_str,
                "exists": exists,
            }))))
        }
        None => Ok(Json(ActionResult::error("用户不存在"))),
    }
}

/// POST /api/person/icon/upload
///
/// 接收 multipart/form-data 图片文件，base64 编码后写入 auth_person.icon 字段。
/// 需要认证，仅当前登录用户可更新自己的头像。
pub async fn upload(
    pool: Extension<Pool>,
    session_manager: Extension<SessionManager>,
    headers: HeaderMap,
    mut form: Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let person_unique = resolve_current_person_unique(&session_manager, &headers).await?;

    let mut file_data: Option<Vec<u8>> = None;

    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("表单解析失败".to_string()))?
    {
        if field.file_name().is_none() {
            continue;
        }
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

    if data.len() as u64 > MAX_ICON_SIZE {
        return Ok(Json(ActionResult::error("文件大小超过限制（最大 5MB）")));
    }

    let encoded = base64::engine::general_purpose::STANDARD.encode(&data);

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "UPDATE auth_person SET icon = $1, updated_at = NOW() \
             WHERE unique_id = $2 AND locked = false AND deleted_at IS NULL",
            &[&encoded, &person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(json!({
        "icon": encoded,
        "exists": true,
    }))))
}
