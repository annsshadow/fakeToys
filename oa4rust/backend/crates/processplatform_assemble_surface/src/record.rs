// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[allow(non_snake_case)]
pub async fn record_job_job_manage(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xtitle, \"xcreateTime\", \"xupdateTime\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\" FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate')) AS rec WHERE rec.xid = $1",
            &[&job],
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
        None => Ok(Json(ActionResult::error("record not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn record_list_job_job(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xtitle, \"xcreateTime\", \"xupdateTime\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate')) AS rec WHERE rec.xjob = $1 ORDER BY \"xcreateTime\" DESC",
            &[&job],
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
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn record_list_job_job_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((job, page, size)): axum::extract::Path<(String, i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xtitle, \"xcreateTime\", \"xupdateTime\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate')) AS rec WHERE rec.xjob = $1 ORDER BY \"xcreateTime\" DESC LIMIT $2::bigint OFFSET $3::bigint",
            &[&job, &size, &offset],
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
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn record_list_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &workOrWorkCompleted).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xtitle, \"xcreateTime\", \"xupdateTime\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate')) AS rec WHERE rec.xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&workOrWorkCompleted],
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
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub(crate) async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core(
    pool: Extension<Pool>,
    workOrWorkCompleted: String,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xtitle, \"xcreateTime\", \"xupdateTime\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\", COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xwork FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate')) AS rec WHERE rec.xwork = $1 ORDER BY \"xcreateTime\" DESC LIMIT $2::bigint OFFSET $3::bigint",
            &[&workOrWorkCompleted, &size, &offset],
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
            ]))
        })
        .collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(
            Value::Array(data),
            count,
            0,
        )))
    }
}

#[allow(non_snake_case)]
pub async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((workOrWorkCompleted, page, size)): axum::extract::Path<(String, i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core(
        pool,
        workOrWorkCompleted,
        page,
        size,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_p4(
    pool: Extension<Pool>,
    axum::extract::Path((workOrWorkCompleted, page, size, _s3)): axum::extract::Path<(
        String,
        i64,
        i64,
        String,
    )>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core(
        pool,
        workOrWorkCompleted,
        page,
        size,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn record_id_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, xjob, xtitle, \"xcreateTime\", \"xupdateTime\" FROM (SELECT r.id AS xid, COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AS xjob, COALESCE(NULLIF(TRIM(r.title), ''), NULLIF(TRIM(w.title), ''), '') AS xtitle, COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xcreateTime\", COALESCE(to_char(r.create_time, 'YYYY-MM-DD HH24:MI:SS'), '') AS \"xupdateTime\" FROM x_record r LEFT JOIN x_work w ON w.id = COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), '')) AND w.deleted_at IS NULL WHERE r.deleted_at IS NULL AND LOWER(TRIM(r.record_type)) IN ('complete', 'reject', 'terminate')) AS rec WHERE rec.xid = $1",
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
        None => Ok(Json(ActionResult::error("record not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn record_id_manage_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool.0, session.as_ref().map(|Extension(s)| s)).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_RECORD WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("record not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_RECORD WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_RECORD WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("record not found")));
    }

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
        None => Ok(Json(ActionResult::error("record not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn record_id_manage_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin_opt(&pool.0, session.as_ref().map(|Extension(s)| s)).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_RECORD SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("record not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_RECORD WHERE xid = $1",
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
        None => Ok(Json(ActionResult::error("record not found"))),
    }
}
