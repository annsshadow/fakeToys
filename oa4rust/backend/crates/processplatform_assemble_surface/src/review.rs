// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::count_row::CountRow;
use crate::dto::idtime::IdTimeRow;
use crate::dto::review::{FilterValueRow, ReviewFilterData, ReviewPage, ReviewRow};

#[allow(non_snake_case)]
pub async fn review_count_application(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one("SELECT COUNT(*) FROM PP_C_REVIEW WHERE 1=1", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub(crate) async fn review_count_person_credential_core(
    pool: Extension<Pool>,
    credential: String,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one(
            "SELECT COUNT(*) FROM PP_C_REVIEW WHERE xperson = $1",
            &[&credential],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn review_count_person_credential(
    pool: Extension<Pool>,
    axum::extract::Path(credential): axum::extract::Path<String>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    review_count_person_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn review_count_person_credential_p2(
    pool: Extension<Pool>,
    axum::extract::Path((_s0, credential)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    review_count_person_credential_core(pool, credential).await
}

#[allow(non_snake_case)]
pub async fn review_create_work(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t440：干净路径此前只 SELECT 一行就返回成功。真实实现（INSERT INTO x_review，
    // 带 admin 门）在 service_processing 同族端点上，直接委托；返回形状随真实实现（Value）。
    processplatform_service_processing::u2::review_create_work(
        pool,
        session,
        axum::extract::Json(body),
    )
    .await
}

#[allow(non_snake_case)]
pub async fn review_create_workcompleted(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(body): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t440：同上，委托真实实现。
    processplatform_service_processing::u2::review_create_workcompleted(
        pool,
        session,
        axum::extract::Json(body),
    )
    .await
}

#[allow(non_snake_case)]
pub async fn review_filter_attribute(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let data = Value::Object(serde_json::Map::from_iter([
        (
            "applicationList".to_string(),
            filter_attr_options(&client, "PP_C_REVIEW", "xapplication", "xapplicationName").await?,
        ),
        (
            "processList".to_string(),
            filter_attr_options(&client, "PP_C_REVIEW", "xprocess", "xprocessName").await?,
        ),
        (
            "creatorPersonList".to_string(),
            filter_attr_options(&client, "PP_C_REVIEW", "xcreatorPerson", "xcreatorPerson").await?,
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn review_filter_create_entry(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("review not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn review_filter_entry(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let data = Value::Object(serde_json::Map::from_iter([
        (
            "applicationList".to_string(),
            filter_attr_options(&client, "PP_C_REVIEW", "xapplication", "xapplicationName").await?,
        ),
        (
            "processList".to_string(),
            filter_attr_options(&client, "PP_C_REVIEW", "xprocess", "xprocessName").await?,
        ),
        (
            "creatorPersonList".to_string(),
            filter_attr_options(&client, "PP_C_REVIEW", "xcreatorPerson", "xcreatorPerson").await?,
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn review_list_job_job(
    pool: Extension<Pool>,
    axum::extract::Path(job): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE xjob = $1 ORDER BY \"xcreateTime\" DESC",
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
pub async fn review_v2_count(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<CountRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one("SELECT COUNT(*) FROM PP_C_REVIEW WHERE 1=1", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(CountRow::from_row(&row))))
}

#[allow(non_snake_case)]
pub async fn review_v2_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE 1=1 ORDER BY \"xcreateTime\" DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub(crate) async fn review_v2_list_create_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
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
pub async fn review_v2_list_create_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    review_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn review_v2_list_create_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    review_v2_list_create_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn review_v2_list_create_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_REVIEW WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn review_v2_list_create_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_REVIEW WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub(crate) async fn review_v2_list_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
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
pub async fn review_v2_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    review_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn review_v2_list_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    review_v2_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub(crate) async fn review_v2_list_paging_page_size_size_manage_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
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
pub async fn review_v2_list_paging_page_size_size_manage(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    review_v2_list_paging_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn review_v2_list_paging_page_size_size_manage_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, _size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    review_v2_list_paging_page_size_size_manage_core(pool, page, _size).await
}

#[allow(non_snake_case)]
pub async fn review_v2_list_id_next_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_REVIEW WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE (\"xcreateTime\" < $1 OR (\"xcreateTime\" = $1 AND xid < $2)) ORDER BY \"xcreateTime\" DESC, xid DESC LIMIT $3",
            &[&anchor_time, &id, &limit],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<IdTimeRow> = rows.iter().map(IdTimeRow::from_row).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(data, count, 0)))
}

#[allow(non_snake_case)]
pub async fn review_v2_list_id_prev_count(
    pool: Extension<Pool>,
    axum::extract::Path((id, _count)): axum::extract::Path<(String, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let limit = if _count <= 0 { 0i64 } else { _count };
    let anchor = client
        .query_opt(
            "SELECT \"xcreateTime\" FROM PP_C_REVIEW WHERE xid = $1",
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
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE (\"xcreateTime\" > $1 OR (\"xcreateTime\" = $1 AND xid > $2)) ORDER BY \"xcreateTime\" ASC, xid ASC LIMIT $3",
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
pub async fn review_v2_search(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("review not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn review_workorworkcompleted_workOrWorkCompleted(
    pool: Extension<Pool>,
    axum::extract::Path(workOrWorkCompleted): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE xid = $1",
            &[&workOrWorkCompleted],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("review not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn review_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("review not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn review_id_application_applicationFlag_manage(
    pool: Extension<Pool>,
    axum::extract::Path((id, _applicationFlag)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("review not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn review_id_application_applicationFlag_manage_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path((id, _applicationFlag)): axum::extract::Path<(String, String)>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_actor(&pool.0, session, "PP_C_REVIEW", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_REVIEW WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("review not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_REVIEW WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_REVIEW WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("review not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("review not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn review_u2_v2_search(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(wi): Json<U2ReviewSearchWi>,
) -> Result<Json<ActionResult<ReviewPage<ReviewRow>>>, AppError> {
    // V2Search：query 为空直接抛 ExceptionEmptyQuery
    let query = wi.query.unwrap_or_default();
    if query.trim().is_empty() {
        return Ok(Json(ActionResult::error("query is empty")));
    }
    // IDOR：非 manager 不允许检索他人数据（getPerson 同语义）
    let admin = u2_is_admin(&pool, &session).await?;
    let person = if admin {
        wi.person.filter(|p| !p.trim().is_empty())
    } else {
        Some(session.person_unique.clone())
    };

    let size = match wi.size {
        Some(s) => u2_adjust_size(s)?,
        None => 20, // DEFAULT_PAGESIZE = 20
    };
    let page = wi.page.map(u2_adjust_page).unwrap_or(1);
    let (size, offset) = shared::response::page_window(page, size)?;

    let mut fs = U2FilterSql::default();
    if let Some(p) = &person {
        fs.push_eq("xperson", p);
    }
    fs.push_key_ilike(&["xtitle", "xserial"], &query);

    let client = shared::db::acquire(&pool).await?;
    let count_sql = format!(
        "SELECT COUNT(*)::bigint FROM \"pp_c_review\" WHERE {}",
        fs.where_sql()
    );
    let total: i64 = client
        .query_one(&count_sql, &fs.bind(&[]))
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let list_sql = format!(
        "SELECT {U2_REVIEW_SEARCH_COLS} FROM \"pp_c_review\" WHERE {} \
         ORDER BY \"xcreateTime\" DESC NULLS LAST, \"id\" DESC LIMIT ${} OFFSET ${}",
        fs.where_sql(),
        fs.params.len() + 1,
        fs.params.len() + 2,
    );
    let rows = client
        .query(
            &list_sql,
            &fs.bind(&[&size as &(dyn ToSql + Sync), &offset]),
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<ReviewRow> = rows.iter().map(ReviewRow::from_row).collect();
    let size = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        ReviewPage { count: total, data },
        total,
        size,
    )))
}

#[allow(non_snake_case)]
pub async fn review_u2_filter_create_entry(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<ReviewFilterData<FilterValueRow>>>, AppError> {
    // ActionFilterCreateEntry：以 (xperson = me AND xcreatorPerson = me) 为作用域
    let me = &session.person_unique;
    let client = shared::db::acquire(&pool).await?;
    async fn distinct_list(
        client: &deadpool_postgres::Client,
        col: &str,
        me: &str,
    ) -> Result<Vec<FilterValueRow>, AppError> {
        let sql = format!(
            "SELECT DISTINCT {col} AS value FROM \"pp_c_review\" \
             WHERE xperson = $1 AND \"xcreatorPerson\" = $1 AND {col} IS NOT NULL AND {col} <> '' \
             ORDER BY 1"
        );
        let rows = client
            .query(&sql, &[&me])
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        Ok(rows
            .iter()
            .map(|r| FilterValueRow::from_value(r.get("value")))
            .collect())
    }
    let application_list = distinct_list(&client, "xapplication", me).await?;
    let process_list = distinct_list(&client, "xprocess", me).await?;
    let month_sql = "SELECT DISTINCT SUBSTRING(\"xstartTime\" FROM 1 FOR 7) AS value \
                     FROM \"pp_c_review\" WHERE xperson = $1 AND \"xcreatorPerson\" = $1 \
                     AND \"xstartTime\" IS NOT NULL ORDER BY 1";
    let month_rows = client
        .query(month_sql, &[&me])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let start_month_list: Vec<FilterValueRow> = month_rows
        .iter()
        .map(|r| FilterValueRow::from_value(r.get("value")))
        .collect();
    let data = ReviewFilterData {
        application_list,
        process_list,
        start_time_month_list: start_month_list,
    };
    Ok(Json(ActionResult::success(data)))
}
