// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `process_manager_list` 的强类型行 DTO。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 桌面 ProcessManagerApp 列表的一行（来自 `x_process_definition`）。
///
/// 语义与 legacy 一致：`id` / `name` 是必填列（NULL 会让 row.get 直接 panic，
/// 与旧码相同）；其余可空列统一 `unwrap_or_default` 成空串，不是 null。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessManagerRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub status: String,
    pub version: String,
    pub creator: String,
    pub create_time: String,
    pub update_time: String,
}

impl ProcessManagerRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            category: row.get::<_, Option<String>>("category").unwrap_or_default(),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
            version: row.get::<_, Option<String>>("version").unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("update_time")
                .unwrap_or_default(),
        }
    }
}
