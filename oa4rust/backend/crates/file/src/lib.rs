// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[allow(dead_code)]
use axum::{
    Json,
    extract::{Extension, Multipart},
};
use deadpool_postgres::Pool;
use serde::Serialize;
use serde_json::Value;
use shared::{
    error::AppError,
    input_validation::{
        validate_file_size, validate_length, validate_mime_type, validate_required,
    },
    response::ActionResult,
};

/// 第六十一批：file 写面门禁——会话存在档（无会话 401，先于任何 SQL）。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 第六十一批：权限配置写门禁——admin 档（无会话 401 / 非 admin 403）。
async fn require_admin(
    pool: &Pool,
    session: Option<Extension<shared::session::Session>>,
) -> Result<(), AppError> {
    let s = require_session(session)?;
    if shared::middleware::is_admin(pool, &s.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

const ALLOWED_MIME_TYPES: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/gif",
    "application/pdf",
    "text/plain",
];
const MAX_FILE_SIZE: u64 = 5 * 1024 * 1024;

pub mod routes;

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    routes::router(pool)
}

#[derive(Debug, Serialize)]
struct ComplexTopResponse {
    folder_list: Vec<Value>,
    attachment_list: Vec<Value>,
}

#[utoipa::path(
    get,
    path = "/file/folder/list/top",
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_list_top(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, person, superior FROM FILE_FOLDER WHERE superior IS NULL OR superior = '' ORDER BY name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut entries = vec![
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("person".to_string(), Value::String(row.get("person"))),
                (
                    "attachmentCount".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
                (
                    "folderCount".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
            ];
            if let Some(superior) = row.get::<_, Option<String>>("superior") {
                entries.push(("superior".to_string(), Value::String(superior)));
            }
            Value::Object(serde_json::Map::from_iter(entries))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[utoipa::path(
    get,
    path = "/file/folder/list/{id}",
    params(
        ("id" = String, Path, description = "Folder ID")
    ),
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_list_with_folder(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t663：与 file_assemble_control::folder_list_id 同口径——会话门 + 非 admin 仅本人子目录。
    let sess = require_session(session)?;
    let admin = shared::middleware::is_admin(&pool, &sess.person_unique).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, person, superior FROM FILE_FOLDER WHERE superior = $1 \
             AND ($2::bool OR LOWER(TRIM(person)) = LOWER(TRIM($3))) ORDER BY name",
            &[&id, &admin, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut entries = vec![
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("person".to_string(), Value::String(row.get("person"))),
                (
                    "attachmentCount".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
                (
                    "folderCount".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
            ];
            if let Some(superior) = row.get::<_, Option<String>>("superior") {
                entries.push(("superior".to_string(), Value::String(superior)));
            }
            Value::Object(serde_json::Map::from_iter(entries))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[utoipa::path(
    get,
    path = "/file/complex/top",
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn complex_top(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let folder_rows = client
        .query(
            "SELECT id, name, person, superior FROM FILE_FOLDER WHERE (superior IS NULL OR superior = '') AND deleted_at IS NULL ORDER BY name LIMIT 10",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let folder_list: Vec<Value> = folder_rows
        .iter()
        .map(|row| {
            let mut entries = vec![
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("person".to_string(), Value::String(row.get("person"))),
                (
                    "attachmentCount".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
                (
                    "size".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
                (
                    "folderCount".to_string(),
                    Value::Number(serde_json::Number::from(0)),
                ),
            ];
            if let Some(superior) = row.get::<_, Option<String>>("superior") {
                entries.push(("superior".to_string(), Value::String(superior)));
            }
            Value::Object(serde_json::Map::from_iter(entries))
        })
        .collect();

    let attachment_rows = client
        .query(
            "SELECT id, name, person, \"referenceType\", extension, length FROM FILE_FILE WHERE deleted_at IS NULL ORDER BY name LIMIT 10",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let attachment_list: Vec<Value> = attachment_rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("person".to_string(), Value::String(row.get("person"))),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("referenceType")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();

    let response = ComplexTopResponse {
        folder_list,
        attachment_list,
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::to_value(&response)
            .unwrap()
            .as_object()
            .unwrap()
            .clone(),
    ))))
}

#[utoipa::path(
    post,
    path = "/file/upload",
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_upload(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    mut form: Multipart,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第六十一批：文件上传收会话存在档（无会话 401）；person 仍取表单（冒名残留记 §五）。
    require_session(session)?;
    let mut file_data: Option<Vec<u8>> = None;
    let mut mime_type: Option<String> = None;
    let mut filename: Option<String> = None;
    let mut name: Option<String> = None;
    let mut person: Option<String> = None;
    let mut reference_id: Option<String> = None;
    let mut reference_type: Option<String> = None;

    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| AppError::BadRequest("表单解析失败".to_string()))?
    {
        if let Some(fname) = field.file_name() {
            mime_type = field.content_type().map(|s| s.to_string());
            filename = Some(fname.to_string());
            file_data = Some(
                field
                    .bytes()
                    .await
                    .map_err(|_| AppError::BadRequest("文件读取失败".to_string()))?
                    .to_vec(),
            );
        } else {
            let field_name = field.name().unwrap_or("").to_string();
            let value = field
                .text()
                .await
                .map_err(|_| AppError::BadRequest("表单读取失败".to_string()))?;
            match field_name.as_str() {
                "name" => name = Some(value),
                "person" => person = Some(value),
                "referenceId" => reference_id = Some(value),
                "referenceType" => reference_type = Some(value),
                _ => {}
            }
        }
    }

    let data = match file_data {
        Some(d) => d,
        None => return Ok(Json(ActionResult::error("未提供文件"))),
    };

    let mime = mime_type.as_deref().unwrap_or("");
    validate_mime_type("mimeType", mime, ALLOWED_MIME_TYPES).map_err(|e| e.to_app_error())?;
    validate_file_size("file", data.len() as u64, MAX_FILE_SIZE).map_err(|e| e.to_app_error())?;

    let ext = match mime {
        "image/jpeg" => "jpg".to_string(),
        "image/png" => "png".to_string(),
        "image/gif" => "gif".to_string(),
        "application/pdf" => "pdf".to_string(),
        "text/plain" => "txt".to_string(),
        _ => {
            if let Some(ref fname) = filename {
                if let Some(ext) = fname.split('.').next_back() {
                    ext.to_lowercase()
                } else {
                    "bin".to_string()
                }
            } else {
                "bin".to_string()
            }
        }
    };

    let id = uuid::Uuid::new_v4().to_string();
    let name = name.unwrap_or_else(|| filename.clone().unwrap_or_else(|| format!("file-{}", id)));
    let person = person.unwrap_or_else(|| "system".to_string());
    let reference_id = reference_id.unwrap_or_default();
    let reference_type = reference_type.unwrap_or_else(|| "file".to_string());

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW(), NOW())",
            &[&id, &name, &person, &reference_id, &reference_type, &ext, &(data.len() as i64), &mime],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(name)),
        ("person".to_string(), Value::String(person)),
        ("referenceId".to_string(), Value::String(reference_id)),
        ("referenceType".to_string(), Value::String(reference_type)),
        ("extension".to_string(), Value::String(ext)),
        (
            "length".to_string(),
            Value::Number(serde_json::Number::from(data.len() as i64)),
        ),
        ("mimeType".to_string(), Value::String(mime.to_string())),
        (
            "createTime".to_string(),
            Value::String(chrono::Local::now().to_rfc3339()),
        ),
        (
            "updateTime".to_string(),
            Value::String(chrono::Local::now().to_rfc3339()),
        ),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
pub(crate) async fn upload_file_record(
    pool: Extension<Pool>,
    data: Vec<u8>,
    mime: String,
    filename: Option<String>,
    name: Option<String>,
    person: Option<String>,
    reference_id: Option<String>,
    reference_type: Option<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    validate_mime_type("mimeType", &mime, ALLOWED_MIME_TYPES).map_err(|e| e.to_app_error())?;
    validate_file_size("file", data.len() as u64, MAX_FILE_SIZE).map_err(|e| e.to_app_error())?;

    let ext = match mime.as_str() {
        "image/jpeg" => "jpg".to_string(),
        "image/png" => "png".to_string(),
        "image/gif" => "gif".to_string(),
        "application/pdf" => "pdf".to_string(),
        "text/plain" => "txt".to_string(),
        _ => {
            if let Some(ref fname) = filename {
                if let Some(ext) = fname.split('.').next_back() {
                    ext.to_lowercase()
                } else {
                    "bin".to_string()
                }
            } else {
                "bin".to_string()
            }
        }
    };

    let id = uuid::Uuid::new_v4().to_string();
    let name = name.unwrap_or_else(|| filename.clone().unwrap_or_else(|| format!("file-{}", id)));
    let person = person.unwrap_or_else(|| "system".to_string());
    let reference_id = reference_id.unwrap_or_default();
    let reference_type = reference_type.unwrap_or_else(|| "file".to_string());

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO FILE_FILE (id, name, person, reference_id, reference_type, extension, length, mime_type, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW(), NOW())",
            &[&id, &name, &person, &reference_id, &reference_type, &ext, &(data.len() as i64), &mime],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(name)),
        ("person".to_string(), Value::String(person)),
        ("referenceId".to_string(), Value::String(reference_id)),
        ("referenceType".to_string(), Value::String(reference_type)),
        ("extension".to_string(), Value::String(ext)),
        (
            "length".to_string(),
            Value::Number(serde_json::Number::from(data.len() as i64)),
        ),
        ("mimeType".to_string(), Value::String(mime)),
        (
            "createTime".to_string(),
            Value::String(chrono::Local::now().to_rfc3339()),
        ),
        (
            "updateTime".to_string(),
            Value::String(chrono::Local::now().to_rfc3339()),
        ),
    ]));

    Ok(Json(ActionResult::success(result)))
}

#[utoipa::path(
    get,
    path = "/file/download/{id}",
    params(
        ("id" = String, Path, description = "File ID")
    ),
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn file_download(
    pool: Extension<Pool>,
    Extension(session): Extension<shared::session::Session>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, person, superior, reference_type, extension, length, mime_type, create_time::text FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            // O9/t92：读面授权 = owner、admin 或 FILE_PERMISSION.readers 显式授权；否则 403。
            let owner: String = row.get::<_, Option<String>>("person").unwrap_or_default();
            let superior: String = row.get::<_, Option<String>>("superior").unwrap_or_default();
            if !file_read_allowed(&pool, &session, &id, &owner, &superior).await? {
                return Err(AppError::Forbidden);
            }
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("person".to_string(), Value::String(row.get("person"))),
                (
                    "referenceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("reference_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "extension".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("extension")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "length".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("length").unwrap_or(0),
                    )),
                ),
                (
                    "mimeType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("mime_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("file not found"))),
    }
}

#[utoipa::path(
    post,
    path = "/file/folder/create",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R628b：归属人取会话，body 的 person 不再采信，收敛冒名残留。
    let sess = require_session(session)?;
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let superior = body.get("superior").and_then(|v| v.as_str());
    // R628b：归属人只认会话身份；body 的 person 即使传入也不影响落库值。
    let person = sess.person_unique.clone();

    validate_required("name", &name).map_err(|e| e.to_app_error())?;
    validate_length("name", &name, 1, 255).map_err(|e| e.to_app_error())?;

    let client = shared::db::acquire(&pool).await?;

    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO FILE_FOLDER (id, name, person, superior, create_time, update_time) \
             VALUES ($1, $2, $3, $4, NOW(), NOW())",
            &[&id, &name, &person, &superior],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut entries = vec![
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(name)),
        ("person".to_string(), Value::String(person)),
    ];
    if let Some(superior) = superior {
        entries.push(("superior".to_string(), Value::String(superior.to_string())));
    }
    let result = Value::Object(serde_json::Map::from_iter(entries));

    Ok(Json(ActionResult::success(result)))
}

#[utoipa::path(
    post,
    path = "/file/folder/update",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_update(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R628a: 保留会话并做归属校验（本人或 admin），避免冒名改他人文件夹。
    let sess = require_session(session)?;
    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    validate_required("name", &name).map_err(|e| e.to_app_error())?;
    validate_length("name", &name, 1, 255).map_err(|e| e.to_app_error())?;

    let client = shared::db::acquire(&pool).await?;

    // R628a: 先取归属人再校验（本人或 admin 放行，否则 403）；查不到维持 folder not found。
    let owner_row = client
        .query_opt(
            "SELECT person FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let owner: String = match owner_row {
        Some(row) => row.get::<_, Option<String>>("person").unwrap_or_default(),
        None => return Ok(Json(ActionResult::error("folder not found"))),
    };
    shared::middleware::require_owner(&pool, &sess, &owner).await?;

    let result = client
        .execute(
            "UPDATE FILE_FOLDER SET name = $1, update_time = NOW() WHERE id = $2 AND deleted_at IS NULL",
            &[&name, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("folder not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            (
                "updateTime".to_string(),
                Value::String(chrono::Local::now().to_rfc3339()),
            ),
        ]),
    ))))
}

#[utoipa::path(
    post,
    path = "/file/folder/remove",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn folder_remove(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // R628a: 保留会话并做归属校验（本人或 admin），避免冒名软删他人文件夹。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    // R628a: 先取归属人再校验（本人或 admin 放行，否则 403）；查不到维持 folder not found。
    let owner_row = client
        .query_opt(
            "SELECT person FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let owner: String = match owner_row {
        Some(row) => row.get::<_, Option<String>>("person").unwrap_or_default(),
        None => return Ok(Json(ActionResult::error("folder not found"))),
    };
    shared::middleware::require_owner(&pool, &sess, &owner).await?;

    let result = client
        .execute(
            "UPDATE FILE_FOLDER SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("folder not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "deletedAt".to_string(),
                Value::String(chrono::Local::now().to_rfc3339()),
            ),
        ]),
    ))))
}

/// t92：文件读面授权判定（owner / admin / FILE_PERMISSION 显式 readers）。
///
/// `FILE_PERMISSION.permissions` 约定：
/// `{ "readers": ["<personUnique>", ...] }`
/// `readers` 是「除 owner 与 admin 之外额外可读的人员唯一标识数组」；
/// 缺字段、空数组、非数组、非法 JSON 一律按「无额外可读人」处理（fail closed）。
/// 目录级授权查 `('folder', file_superior)`，`file_superior` 为空时只查文件级。
pub async fn file_read_allowed(
    pool: &Pool,
    session: &shared::session::Session,
    file_id: &str,
    file_owner: &str,
    file_superior: &str,
) -> Result<bool, AppError> {
    // ① admin ② owner：与既有 require_owner 同口径，读面行为不变。
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        return Ok(true);
    }
    if session.person_unique == file_owner {
        return Ok(true);
    }
    let superior = file_superior.trim();
    let client = shared::db::acquire(pool).await?;
    let rows = client
        .query(
            "SELECT target_type, target_id, permissions::text FROM FILE_PERMISSION \
             WHERE (target_type = 'file' AND target_id = $1) \
                OR (target_type = 'folder' AND target_id = $2)",
            &[&file_id, &superior],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    for row in rows {
        let target_type: String = row
            .get::<_, Option<String>>("target_type")
            .unwrap_or_default();
        let target_id: String = row
            .get::<_, Option<String>>("target_id")
            .unwrap_or_default();
        let Some(text) = row.get::<_, Option<String>>("permissions") else {
            continue;
        };
        let parsed: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(target_type = %target_type, target_id = %target_id, error = %e, "FILE_PERMISSION.permissions 解析失败，按无授权处理");
                continue;
            }
        };
        let readers = match parsed.get("readers") {
            Some(Value::Array(items)) => items,
            _ => continue,
        };
        if readers
            .iter()
            .any(|v| v.as_str() == Some(session.person_unique.as_str()))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
#[utoipa::path(
    post,
    path = "/file/permission/set",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_set(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 第六十一批：权限配置写收 admin 档（无会话 401 / 非 admin 403）。
    require_admin(&pool.0, session).await?;
    let client = shared::db::acquire(&pool).await?;

    let target_type = body
        .get("targetType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let target_id = body
        .get("targetId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let permissions: Option<Value> = body.get("permissions").cloned();
    // 权限 JSON 是不透明结构：缺省时落空对象 '{}'，旧实现会把空串写进 JSONB 列直接 500。
    let permissions_str = permissions
        .as_ref()
        .map(|v| serde_json::to_string(v).unwrap_or_default())
        .unwrap_or_else(|| "{}".to_string());

    if target_type.is_empty() {
        return Ok(Json(ActionResult::error("targetType is required")));
    }
    if target_id.is_empty() {
        return Ok(Json(ActionResult::error("targetId is required")));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO FILE_PERMISSION (id, target_type, target_id, permissions, create_time) \
             VALUES ($1, $2, $3, $4::text::jsonb, NOW()) \
             ON CONFLICT (target_type, target_id) DO UPDATE SET permissions = $4::text::jsonb, update_time = NOW()",
            &[&id, &target_type, &target_id, &permissions_str],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("targetType".to_string(), Value::String(target_type)),
            ("targetId".to_string(), Value::String(target_id)),
            (
                "permissions".to_string(),
                permissions.unwrap_or(Value::Object(serde_json::Map::new())),
            ),
            (
                "updateTime".to_string(),
                Value::String(chrono::Local::now().to_rfc3339()),
            ),
        ]),
    ))))
}

#[utoipa::path(
    get,
    path = "/file/permission/get",
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "file"
)]
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn permission_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 权限配置读：会话存在档（无会话 401），再按目标归属放行（本人或 admin，否则 403）。
    let sess = require_session(session)?;
    let target_type = params.get("targetType").cloned().unwrap_or_default();
    let target_id = params.get("targetId").cloned().unwrap_or_default();
    if target_type.is_empty() || target_id.is_empty() {
        return Err(AppError::BadRequest(
            "targetType and targetId are required".to_string(),
        ));
    }

    let client = shared::db::acquire(&pool).await?;

    // 归属门：file / folder 目标取各自表的归属人；未知目标类型没有归属证据，
    // 只放给 admin（不能把「查不到归属」当成「无主可读」）。
    let owner_sql = match target_type.as_str() {
        "file" => Some("SELECT person FROM FILE_FILE WHERE id = $1 AND deleted_at IS NULL"),
        "folder" => Some("SELECT person FROM FILE_FOLDER WHERE id = $1 AND deleted_at IS NULL"),
        _ => None,
    };
    let owner: Option<String> = match owner_sql {
        Some(sql) => client
            .query_opt(sql, &[&target_id])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .map(|row| row.get::<_, Option<String>>("person").unwrap_or_default()),
        None => None,
    };
    match owner {
        Some(owner) => shared::middleware::require_owner(&pool, &sess, &owner).await?,
        None => {
            if !shared::middleware::is_admin(&pool, &sess.person_unique).await {
                return Err(AppError::Forbidden);
            }
        }
    }

    let row = client
        .query_opt(
            "SELECT id, permissions::text AS permissions_text, update_time::text AS update_time_text FROM FILE_PERMISSION WHERE target_type = $1 AND target_id = $2",
            &[&target_type, &target_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let (id, permissions, update_time) = match row {
        Some(row) => (
            Value::String(row.get::<_, String>("id")),
            row.get::<_, Option<String>>("permissions_text")
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .unwrap_or_else(|| Value::Object(serde_json::Map::new())),
            row.get::<_, Option<String>>("update_time_text")
                .map(Value::String)
                .unwrap_or(Value::Null),
        ),
        // 未设置权限不是错误：回空结构，调用方不必区分「无配置」与 404。
        None => (
            Value::Null,
            Value::Object(serde_json::Map::new()),
            Value::Null,
        ),
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), id),
            ("targetType".to_string(), Value::String(target_type)),
            ("targetId".to_string(), Value::String(target_id)),
            ("permissions".to_string(), permissions),
            ("updateTime".to_string(), update_time),
        ]),
    ))))
}
#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
