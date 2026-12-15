// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub async fn form_v2_lookup_taskcompleted_taskcompleted(
    pool: Extension<Pool>,
    axum::extract::Path(taskcompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&taskcompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_v2_lookup_taskcompleted_taskcompleted_mobile(
    pool: Extension<Pool>,
    axum::extract::Path(taskcompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&taskcompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_v2_lookup_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // W4/E2E：新栈契约优先——work id → 流程定义 → begin/manual 绑定的表单 →
    // x_cms_form.definition（moduleList）。未命中再回退 parity 表。
    let process_flag: Option<String> = client
        .query_opt(
            "SELECT process FROM x_work WHERE id = $1 AND deleted_at IS NULL",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|row| row.get::<_, Option<String>>("process"));
    if let Some(process_flag) = process_flag {
        let definition_row = client
            .query_opt(
                "SELECT process_definition::text AS definition FROM x_process_definition WHERE id = $1",
                &[&process_flag],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        if let Some(definition_row) = definition_row {
            let raw: String = definition_row.get("definition");
            let parsed: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
            let form_flag = parsed
                .get("begin")
                .and_then(|begin| begin.get("form"))
                .and_then(Value::as_str)
                .filter(|f| !f.is_empty())
                .or_else(|| {
                    parsed
                        .get("manualList")
                        .and_then(Value::as_array)
                        .and_then(|list| list.first())
                        .and_then(|manual| manual.get("form"))
                        .and_then(Value::as_str)
                        .filter(|f| !f.is_empty())
                });
            if let Some(form_flag) = form_flag {
                let form_row = client
                    .query_opt(
                        "SELECT definition FROM x_cms_form WHERE id = $1 AND deleted_at IS NULL",
                        &[&form_flag],
                    )
                    .await
                    .map_err(|e| {
                        AppError::internal_with_source(concat!(file!(), ":", line!()), e)
                    })?;
                if let Some(form_row) = form_row {
                    let definition_text: Option<String> = form_row.get("definition");
                    let definition_value: Value = definition_text
                        .and_then(|text| serde_json::from_str(&text).ok())
                        .unwrap_or(Value::Null);
                    return Ok(Json(ActionResult::success(definition_value)));
                }
            }
        }
    }

    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_v2_lookup_workorworkcompleted_workOrWorkCompleted_mobile(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_v2_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_v2_id_mobile(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_flag(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_flag_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((flag, _applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_flag_application_applicationFlag_mobile(
    pool: Extension<Pool>,
    axum::extract::Path((flag, _applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn form_flag_mobile(
    pool: Extension<Pool>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xname, xapplication, \"xapplicationName\", \"xcreatorPerson\", \"xcreateTime\", \"xupdateTime\" FROM PP_E_FORM WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("xid").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xcreateTime")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("xupdateTime")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("form not found"))),
    }
}
