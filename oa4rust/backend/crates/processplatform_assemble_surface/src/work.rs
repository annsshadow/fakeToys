// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::count_row::CountRow;
use crate::dto::idtime::IdTimeRow;

#[allow(non_snake_case)]
pub async fn work_application_applicationFlag_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((applicationFlag, _processFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub(crate) async fn work_count_credential_core(
    pool: Extension<Pool>,
    credential: String,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM pp_c_work WHERE \"xcreatorPerson\" = $1",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn work_count_credential(
    pool: Extension<Pool>,
    axum::extract::Path(credential): axum::extract::Path<String>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    work_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn work_count_credential_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    work_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn work_count_credential_application_appId(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential, _s2)): axum::extract::Path<(String, String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM pp_c_work WHERE \"xcreatorPerson\" = $1",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn work_count_credential_application_appId_u2(
    pool: Extension<Pool>,
    axum::extract::Path((credential, app_id)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_WORK WHERE \"xcreatorPerson\" = $1 AND xapplication = $2",
            &[&credential, &app_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn work_filter_attribute_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_filter_attribute_application_applicationFlag_manage(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_list_count_application(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t102：计数与 /work/list/my 同源同谓词（x_work.creator + 软删排除）；admin 不特赦。
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_work WHERE creator = $1 AND deleted_at IS NULL",
            &[&sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::legacy_success(
        Value::Array(vec![]),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub(crate) async fn work_list_count_application_applicationFlag_process_core(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    applicationFlag: String,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t102：core 里的 touch 写操作自带会话+归属门，不靠调用方兜底。
    u4_require_ppc_actor(&pool.0, session, "PP_C_WORK", &applicationFlag).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_list_count_application_applicationFlag_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    work_list_count_application_applicationFlag_process_core(pool, session, applicationFlag).await
}

#[allow(non_snake_case)]
pub async fn work_list_count_application_applicationFlag_process_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    work_list_count_application_applicationFlag_process_core(pool, session, applicationFlag).await
}

#[allow(non_snake_case)]
pub(crate) async fn work_list_count_application_applicationFlag_process_manage_core(
    pool: Extension<Pool>,
    applicationFlag: String,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_list_count_application_applicationFlag_process_manage(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    work_list_count_application_applicationFlag_process_manage_core(pool, applicationFlag).await
}

#[allow(non_snake_case)]
pub async fn work_list_count_application_applicationFlag_process_manage_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    work_list_count_application_applicationFlag_process_manage_core(pool, applicationFlag).await
}

#[allow(non_snake_case)]
pub(crate) async fn work_list_filter_page_size_size_manage_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn work_list_filter_page_size_size_manage(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    work_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn work_list_filter_page_size_size_manage_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    work_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub(crate) async fn work_list_my_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    person: String,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // 发起 work 写入 x_work（新栈），故「我发起的」列表读 x_work 并回带 title；
    // 时间戳列以 to_char 转文本，避免按 String 反序列化 panic。分页 offset=(page-1)*size。
    let (size, offset) = shared::response::page_window(page, size)?;
    let rows = client
        .query(
            "SELECT id, title, process, application, \
             to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time, \
             current_node AS \"currentNode\", \
             COALESCE(work_status, '') AS work_status, \
             COALESCE((SELECT t.activity FROM x_task t WHERE t.work = x_work.id AND t.deleted_at IS NULL ORDER BY t.create_time DESC LIMIT 1), '') AS activity_name \
             FROM x_work WHERE deleted_at IS NULL AND creator = $3 ORDER BY create_time DESC \
             LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "processName".to_string(),
                    Value::String(row.get::<_, Option<String>>("process").unwrap_or_default()),
                ),
                (
                    "applicationName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("application")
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
                (
                    "currentNode".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("currentNode")
                            .filter(|v| !v.is_empty())
                            .or_else(|| row.get::<_, Option<String>>("activity_name"))
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "workStatus".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_work WHERE deleted_at IS NULL AND creator = $1",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[allow(non_snake_case)]
pub async fn work_list_my_paging_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    work_list_my_paging_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub(crate) async fn work_list_paging_page_size_size_application_applicationFlag_filter_manage_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    _applicationFlag: String,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn work_list_paging_page_size_size_application_applicationFlag_filter_manage(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size, _applicationFlag)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    work_list_paging_page_size_size_application_applicationFlag_filter_manage_core(
        pool,
        page,
        _size,
        _applicationFlag,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn work_list_paging_page_size_size_application_applicationFlag_filter_manage_p4(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size, _s2, _applicationFlag)): axum::extract::Path<(
        i64,
        i64,
        String,
        String,
    )>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    work_list_paging_page_size_size_application_applicationFlag_filter_manage_core(
        pool,
        page,
        _size,
        _applicationFlag,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn work_list_id_next_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1 AND xapplication = $2",
            &[&id, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_next_count_application_applicationFlag_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1 AND xapplication = $2",
            &[&id, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_next_count_application_applicationFlag_filter_manage(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, _applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        return Ok(Json(ActionResult::error("not found")));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let limit = if count <= 0 { 1_i64 } else { count };
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = rows.iter().map(IdTimeRow::from_row).last();
    match data {
        Some(row) => Ok(Json(ActionResult::success(row))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_list_id_next_count_application_applicationFlag_manage(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, _applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        return Ok(Json(ActionResult::error("not found")));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let limit = if count <= 0 { 1_i64 } else { count };
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = rows.iter().map(IdTimeRow::from_row).last();
    match data {
        Some(row) => Ok(Json(ActionResult::success(row))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_list_id_next_count_creator_current(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_next_count_creator_current_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_next_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1 AND xprocess = $2",
            &[&id, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) AND xprocess = $4 ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_prev_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1 AND xapplication = $2",
            &[&id, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_prev_count_application_applicationFlag_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1 AND xapplication = $2",
            &[&id, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_prev_count_application_applicationFlag_filter_manage(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, _applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        return Ok(Json(ActionResult::error("not found")));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let limit = if count <= 0 { 1_i64 } else { count };
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = rows.iter().map(IdTimeRow::from_row).last();
    match data {
        Some(row) => Ok(Json(ActionResult::success(row))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_list_id_prev_count_application_applicationFlag_manage(
    pool: Extension<Pool>,
    axum::extract::Path((id, count, _applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        return Ok(Json(ActionResult::error("not found")));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let limit = if count <= 0 { 1_i64 } else { count };
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = rows.iter().map(IdTimeRow::from_row).last();
    match data {
        Some(row) => Ok(Json(ActionResult::success(row))),
        None => Ok(Json(ActionResult::error("not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_list_id_prev_count_creator_current(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_prev_count_creator_current_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_list_id_prev_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1 AND xprocess = $2",
            &[&id, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) AND xprocess = $4 ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path(processFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_process_processFlag_force(
    pool: Extension<Pool>,
    axum::extract::Path(processFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub(crate) async fn work_v2_list_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    work_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn work_v2_list_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    work_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn work_v2_list_id_activity_goback(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1 ORDER BY \"xcreateTime\" DESC",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    {
        let count = data.len() as i64;
        Ok(Json(ActionResult::legacy_success(data, count, 0)))
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_v2_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::success(empty)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn work_v2_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_id_add_split(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_id_add_split_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // 第五十八批：拆分工作按 xcreatorPerson 校归属（无会话 401）。
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_id_reroute(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_id_reroute_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_id_retract(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t413：委托真实实现（会话门 + 归属门 + 事务：work 置 retracted、任务置 cancelled）。
    // 旧实现只 SELECT 一行就回 success，等于「假成功」。
    processplatform_service_processing::work_v2_id_retract(pool, session, axum::extract::Path(id))
        .await
}

#[allow(non_snake_case)]
pub async fn work_v2_id_retract_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_id_rollback(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t413：委托真实实现（归属门 + 事务回滚）；t474：透传退回原因。
    processplatform_service_processing::work_v2_id_rollback(
        pool,
        session,
        axum::extract::Path(id),
        body,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn work_v2_id_rollback_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v2_id_terminate(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t413：委托真实实现（会话门 + 归属门 + 状态机判据 + 事务终止）。
    processplatform_service_processing::work_v2_id_terminate(pool, session, axum::extract::Path(id))
        .await
}

#[allow(non_snake_case)]
pub async fn work_v2_id_terminate_manage(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t413：processing 里没有 terminate/manage 的真实对应物（只有 GET terminate）。
    // t6：能力下线入口（维持 501，绝不假成功）——surface 的 PP_C_WORK 是 legacy 表，
    // 而 processing 的 work_v2_id_terminate 写 x_work/x_task/x_record 新引擎表，
    // 两套表状态机不通，跨 crate 委托会 404。owner 口径：前端活端点应迁移到
    // processing `/processplatform/service/processing/work/v2/{id}/terminate`（或
    // `/work/{id}/terminate`），迁移完成后下线条目 2 路由；本路由在迁移前保留
    // 归属门 + 501，保证越权者拿到明确错误而非假成功。
    u4_require_work_actor(&pool.0, session, &id).await?;
    Err(AppError::NotImplemented)
}

#[allow(non_snake_case)]
pub async fn work_v2_id_trigger_processing(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v3_retract(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v3_retract_stage_job_job(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&job],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_v3_workorworkcompleted_workOrWorkCompleted_permission(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_assignment_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_close_check(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_WORK WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_WORK WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_processing(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_processing_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // 第五十八批：工作推进按 xcreatorPerson 校归属（无会话 401）。
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_WORK SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_projection(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_refer(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_relative_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_relative_manage_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_WORK WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_WORK WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_single_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_id_single_manage_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_work_actor(&pool.0, session, &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_WORK WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_WORK WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_WORK WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("work not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("work not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn work_u2_v3_retract(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(wi): Json<U2V3RetractWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = u4_require_session(session)?;
    if wi.retractTaskList.is_empty() {
        return Ok(Json(ActionResult::error("retractTaskList is required")));
    }
    let client = shared::db::acquire(&pool).await?;
    // 1) 所有任务存在（x_task 真源）且属于同一个 work。
    //    旧实现查 pp_c_task / pp_c_work（032 遗留表），而新栈 work_start / task_complete
    //    只写 x_work / x_task；桌面「我发起的 → 撤回」因此恒返回 task not found。
    let rows = client
        .query(
            "SELECT work FROM x_task WHERE id = ANY($1) AND deleted_at IS NULL",
            &[&wi.retractTaskList],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if rows.len() != wi.retractTaskList.len() {
        return Ok(Json(ActionResult::error("task not found")));
    }
    let works: std::collections::HashSet<String> = rows
        .iter()
        .map(|r| r.get::<_, Option<String>>("work").unwrap_or_default())
        .collect();
    if works.len() != 1 {
        return Ok(Json(ActionResult::error(
            "tasks must belong to the same work",
        )));
    }
    let work = rows
        .iter()
        .find_map(|r| r.get::<_, Option<String>>("work"))
        .unwrap_or_default();
    drop(client);
    // 2) 事务：锁 work → 归属门（发起人或 admin）→ 状态机 → 撤回。
    let mut tx_client = shared::db::acquire(&pool).await?;
    let tx = tx_client
        .transaction()
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let work_row = tx
        .query_opt(
            "SELECT creator, work_status FROM x_work WHERE id = $1 FOR UPDATE",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(work_row) = work_row else {
        return Ok(Json(ActionResult::error("work not found")));
    };
    let creator: Option<String> = work_row.get("creator");
    crate::require_actor_opt(&pool.0, &sess, creator.as_deref()).await?;
    let work_status: String = work_row
        .get::<_, Option<String>>("work_status")
        .unwrap_or_default();
    processplatform_service_processing::work_actions::validate_work_action(
        processplatform_service_processing::work_actions::WorkAction::Retract,
        &work_status,
    )?;
    tx.execute(
        "UPDATE x_work SET work_status = $1, end_time = NOW() WHERE id = $2",
        &[&"retracted", &work],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let cancelled = tx
        .execute(
            "UPDATE x_task SET task_status = $1, end_time = NOW() \
             WHERE work = $2 AND task_status IN ('active','pending','processing')",
            &[&"cancelled", &work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.execute(
        "INSERT INTO x_record (id, work_id, record_type, content, creator, create_time) \
         VALUES ($1, $2, $3, $4, $5, NOW())",
        &[
            &uuid::Uuid::new_v4().to_string(),
            &work,
            &"retract",
            &format!("v3 retract: {} task(s) cancelled", cancelled),
            &sess.person_unique,
        ],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;
    Ok(Json(ActionResult::success(serde_json::json!({
        "retracted": cancelled as i64, "job": work,
    }))))
}
#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2V3RetractWi {
    #[serde(default)]
    pub retractTaskList: Vec<String>,
}
