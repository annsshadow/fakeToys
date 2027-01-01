// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::count_row::CountRow;
use crate::dto::idtime::IdTimeRow;
use crate::dto::taskcompleted::TaskCompletedListRow;

#[allow(non_snake_case)]
pub(crate) async fn taskcompleted_count_credential_core(
    pool: Extension<Pool>,
    credential: String,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE xperson = $1",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_count_credential(
    pool: Extension<Pool>,
    axum::extract::Path(credential): axum::extract::Path<String>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    taskcompleted_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_count_credential_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    taskcompleted_count_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_filter_attribute(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let data = Value::Object(serde_json::Map::from_iter([
        (
            "applicationList".to_string(),
            filter_attr_options(
                &client,
                "PP_C_TASKCOMPLETED",
                "xapplication",
                "xapplicationName",
            )
            .await?,
        ),
        (
            "processList".to_string(),
            filter_attr_options(&client, "PP_C_TASKCOMPLETED", "xprocess", "xprocessName").await?,
        ),
        (
            "creatorPersonList".to_string(),
            filter_attr_options(
                &client,
                "PP_C_TASKCOMPLETED",
                "xcreatorPerson",
                "xcreatorPerson",
            )
            .await?,
        ),
        (
            "personList".to_string(),
            filter_attr_options(&client, "PP_C_TASKCOMPLETED", "xperson", "xperson").await?,
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_filter_attribute_filter(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_count_application(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t100：计数按会话人，admin 不特赦（与 t62 同口径）。
    let sess = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE xperson = $1",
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
pub(crate) async fn taskcompleted_list_count_application_applicationFlag_process_core(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    applicationFlag: String,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t100：core 里的 touch 写操作自带会话+归属门，不能靠调用方兜底。
    u4_require_ppc_person(&pool.0, session, "PP_C_TASKCOMPLETED", &applicationFlag).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_TASKCOMPLETED SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("taskcompleted not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_count_application_applicationFlag_process(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    taskcompleted_list_count_application_applicationFlag_process_core(
        pool,
        session,
        applicationFlag,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_count_application_applicationFlag_process_p2(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((_s0, applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    taskcompleted_list_count_application_applicationFlag_process_core(
        pool,
        session,
        applicationFlag,
    )
    .await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_date_date_hour_hour_manage(
    pool: Extension<Pool>,
    axum::extract::Path((date, _hour)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub(crate) async fn taskcompleted_list_filter_page_size_size_manage_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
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
pub async fn taskcompleted_list_filter_page_size_size_manage(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    taskcompleted_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_filter_page_size_size_manage_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    taskcompleted_list_filter_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_job_job(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xjob = $1 ORDER BY \"xcreateTime\" DESC",
            &[&job],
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
pub(crate) async fn taskcompleted_list_my_filter_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    person: String,
) -> Result<Json<ActionResult<Vec<TaskCompletedListRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xtitle, \"xstartTime\", \"xcompletedTime\", \"xcreatorPerson\", \"xcreatorIdentity\", \"xcreatorUnit\", xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, \"xactivityUnique\", \"xcreateTime\", \"xupdateTime\", task_status, job_id FROM PP_C_TASKCOMPLETED WHERE xperson = $3 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<TaskCompletedListRow> = rows.iter().map(TaskCompletedListRow::from_row).collect();

    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE xperson = $1",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_my_filter_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<TaskCompletedListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    taskcompleted_list_my_filter_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_my_filter_page_size_size_p3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<TaskCompletedListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    taskcompleted_list_my_filter_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub(crate) async fn taskcompleted_list_my_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
    person: String,
) -> Result<Json<ActionResult<Vec<TaskCompletedListRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, xjob, xtitle, \"xstartTime\", \"xcompletedTime\", \"xcreatorPerson\", \"xcreatorIdentity\", \"xcreatorUnit\", xapplication, \"xapplicationName\", \"xapplicationAlias\", xprocess, \"xprocessName\", xserial, xperson, \"xactivityUnique\", \"xcreateTime\", \"xupdateTime\", task_status, job_id FROM PP_C_TASKCOMPLETED WHERE xperson = $3 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
            &[&size, &offset, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<TaskCompletedListRow> = rows.iter().map(TaskCompletedListRow::from_row).collect();

    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE xperson = $1",
            &[&person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_my_paging_page_size_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<TaskCompletedListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    taskcompleted_list_my_paging_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_my_paging_page_size_size_p3(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<TaskCompletedListRow>>>, AppError> {
    let sess = u4_require_session(session)?;
    taskcompleted_list_my_paging_page_size_size_core(pool, page, size, sess.person_unique).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_prev_manual_flag(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(flag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let work_id = u4_resolve_work_for_taskcompleted(&client, &flag)
        .await?
        .unwrap_or_else(|| flag.clone());
    u4_work_read_access(&pool.0, &client, &session, &work_id).await?;
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(anchor_row) = anchor else {
        let empty: Vec<IdTimeRow> = Vec::new();
        return Ok(Json(ActionResult::legacy_success(empty, 0, 0)));
    };
    let anchor_time: Option<String> = anchor_row.get("xcreateTime");
    let limit: i64 = 20;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
            &[&anchor_time, &flag, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    data.reverse();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_work_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    // t136：无会话在任何 db 调用之前 401（离线可证）；非归属 403（不做存在性泄露）。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &work).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&work],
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
pub async fn taskcompleted_list_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xwork = $1 ORDER BY \"xcreateTime\" DESC",
            &[&workOrWorkCompleted],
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
pub async fn taskcompleted_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_id_next_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1 AND xapplication = $2",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit, &applicationFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_id_next_count_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_id_next_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1 AND xprocess = $2",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) AND xprocess = $4 ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit, &processFlag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub async fn taskcompleted_list_id_prev_count_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, applicationFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1 AND xapplication = $2",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) AND xapplication = $4 ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub async fn taskcompleted_list_id_prev_count_filter(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub async fn taskcompleted_list_id_prev_count_process_processFlag(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count, processFlag)): axum::extract::Path<(String, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1 AND xprocess = $2",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) AND xprocess = $4 ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub async fn taskcompleted_press_work_work(
    pool: Extension<Pool>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&work],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one("SELECT COUNT(*) FROM PP_C_TASKCOMPLETED WHERE 1=1", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub(crate) async fn taskcompleted_v2_list_create_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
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
pub async fn taskcompleted_v2_list_create_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    taskcompleted_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_list_create_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    taskcompleted_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_list_create_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_list_create_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub(crate) async fn taskcompleted_v2_list_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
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
pub async fn taskcompleted_v2_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    taskcompleted_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_list_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    taskcompleted_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn taskcompleted_v2_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub async fn taskcompleted_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t100：已办详情按行上 xperson 校归属（无会话 401，他人 403）。
    u4_require_ppc_person(&pool.0, session, "PP_C_TASKCOMPLETED", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id_manage_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_TASKCOMPLETED", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_TASKCOMPLETED WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("taskcompleted not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_TASKCOMPLETED WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("taskcompleted not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id_opinion_manage(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t100：已办详情按行上 xperson 校归属（无会话 401，他人 403）。
    u4_require_ppc_person(&pool.0, session, "PP_C_TASKCOMPLETED", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id_opinion_manage_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // 第五十八批：已办意见改写按 xperson 校归属（无会话 401）。
    u4_require_ppc_person(&pool.0, session, "PP_C_WORKCOMPLETED", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_TASKCOMPLETED SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("taskcompleted not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id_reference(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t100：已办详情按行上 xperson 校归属（无会话 401，他人 403）。
    u4_require_ppc_person(&pool.0, session, "PP_C_TASKCOMPLETED", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn taskcompleted_id_reference_control(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    // t100：已办详情按行上 xperson 校归属（无会话 401，他人 403）。
    u4_require_ppc_person(&pool.0, session, "PP_C_TASKCOMPLETED", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_TASKCOMPLETED WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("taskcompleted not found"))),
    }
}
