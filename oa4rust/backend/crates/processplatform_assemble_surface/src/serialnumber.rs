// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use crate::dto::idtime::IdTimeRow;

#[allow(non_snake_case)]
pub async fn serialnumber_generate_process_processId_name_name_serial(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path(process_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // #445：遗留 GET 别名路径里没有 `name` 段，与 POST 契约路径同属「生成序号」语义。
    // 委托到同一实现，按已登记的 (process, name) 行事务内自增，避免只读查询伪装成生成接口。
    serialnumber_u2_generate(
        pool,
        session,
        axum::extract::Path((process_id, "name".to_string())),
    )
    .await
}

#[allow(non_snake_case)]
pub async fn serialnumber_list_application_applicationFlag(
    pool: Extension<Pool>,
    axum::extract::Path(applicationFlag): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_SERIALNUMBER WHERE xapplication = $1 ORDER BY \"xcreateTime\" DESC",
            &[&applicationFlag],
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
pub(crate) async fn serialnumber_list_paging_page_size_size_core(
    pool: Extension<Pool>,
    page: i64,
    size: i64,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_SERIALNUMBER WHERE 1=1 ORDER BY \"xcreateTime\" DESC LIMIT $1::bigint OFFSET $2::bigint",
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
pub async fn serialnumber_list_paging_page_size_size(
    pool: Extension<Pool>,
    axum::extract::Path((page, size)): axum::extract::Path<(i64, i64)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    serialnumber_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn serialnumber_list_paging_page_size_size_p3(
    pool: Extension<Pool>,
    axum::extract::Path((page, size, _s2)): axum::extract::Path<(i64, i64, String)>,
) -> Result<Json<ActionResult<Vec<IdTimeRow>>>, AppError> {
    serialnumber_list_paging_page_size_size_core(pool, page, size).await
}

#[allow(non_snake_case)]
pub async fn serialnumber_id(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_SERIALNUMBER WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("serialnumber not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn serialnumber_id_mockdeletetoget(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_SERIALNUMBER", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute("DELETE FROM PP_C_SERIALNUMBER WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("serialnumber not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_SERIALNUMBER WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = client
        .execute("DELETE FROM PP_C_SERIALNUMBER WHERE xid = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("serialnumber not found")));
    }

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("serialnumber not found"))),
    }
}

#[allow(non_snake_case)]
pub async fn serialnumber_id_mockputtopost(
    pool: Extension<Pool>,
    axum::extract::Path(id): axum::extract::Path<String>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<IdTimeRow>>, AppError> {
    u4_require_ppc_person(&pool.0, session, "PP_C_SERIALNUMBER", &id).await?;
    let client = shared::db::acquire(&pool).await?;
    let result = client
        .execute(
            "UPDATE PP_C_SERIALNUMBER SET \"xupdateTime\" = NOW() WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("serialnumber not found")));
    }

    let row = client
        .query_opt(
            "SELECT xid, \"xcreateTime\", \"xupdateTime\" FROM PP_C_SERIALNUMBER WHERE xid = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = IdTimeRow::from_row(&row);
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::error("serialnumber not found"))),
    }
}

/// 流水号初始值必须能无损绑定 PostgreSQL int4 列。
pub fn checked_serial_i32(serial: i64) -> Result<i32, AppError> {
    i32::try_from(serial).map_err(|_| {
        AppError::BadRequest("serial must fit PostgreSQL integer (int4) range".to_string())
    })
}

#[allow(non_snake_case)]
pub async fn serialnumber_u2_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(wi): Json<U2SerialNumberCreateWi>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let process = wi.process.clone().unwrap_or_default();
    let serial = wi.serial;
    if process.trim().is_empty() || serial.is_none() {
        return Ok(Json(ActionResult::error("process and serial are required")));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let serial_value = checked_serial_i32(serial.unwrap())?;
    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "INSERT INTO \"pp_c_serialnumber\" (id, xid, xname, xprocess, xapplication, \
             \"xserial\", creator_person, \"xcreateTime\", \"xupdateTime\") \
             VALUES ($1, $1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[
                &id,
                &wi.name,
                &wi.process,
                &wi.application,
                &serial_value,
                &session.person_unique,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data = serde_json::to_value(crate::dto::id_row::IdRow { id })
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn serialnumber_u2_generate(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Path((process_id, name)): axum::extract::Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    u2_require_admin(&pool, &session).await?;
    let mut client = shared::db::acquire(&pool).await?;
    let tx = client.transaction().await?;
    // 行级锁内自增，保证并发取号不重号（委托 processing service 的原子语义等价实现）
    let row = tx
        .query_opt(
            "UPDATE \"pp_c_serialnumber\" SET \"xserial\" = COALESCE(\"xserial\", 0) + 1, \
             \"xupdateTime\" = NOW() WHERE xprocess = $1 AND xname = $2 RETURNING \"xserial\"",
            &[&process_id, &name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        None => Err(AppError::NotFound),
        Some(row) => {
            let next: i32 = row.get("xserial");
            tx.commit().await?;
            Ok(Json(ActionResult::success(Value::Number(next.into()))))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue780_serialnumber_create_validates_int4() {
        assert_eq!(checked_serial_i32(1).unwrap(), 1);
        assert_eq!(checked_serial_i32(100).unwrap(), 100);
        assert_eq!(checked_serial_i32(i32::MAX as i64).unwrap(), i32::MAX);
        assert!(checked_serial_i32(i32::MAX as i64 + 1).is_err());
        assert!(checked_serial_i32(i64::MIN).is_err());
    }
}

#[derive(Debug, Default, Deserialize)]
#[allow(non_snake_case)]
pub struct U2SerialNumberCreateWi {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub process: Option<String>,
    #[serde(default)]
    pub serial: Option<i64>,
    #[serde(default)]
    pub application: Option<String>,
}
