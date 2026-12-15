// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

pub(crate) async fn u2_att_load_blob_row(
    pool: &Pool,
    where_clause: &str,
    p1: &str,
    p2: Option<&str>,
) -> Result<Option<U2AttBlobRow>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let sql =
        format!("SELECT \"xname\", \"xstorage\" FROM \"pp_c_attachment\" WHERE {where_clause}");
    let row = match p2 {
        Some(p2v) => client.query_opt(&sql, &[&p1, &p2v]).await,
        None => client.query_opt(&sql, &[&p1]).await,
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(row.map(|r| U2AttBlobRow {
        name: r.get("xname"),
        key: r.get("xstorage"),
    }))
}
