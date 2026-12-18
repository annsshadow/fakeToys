// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `x_data` 工作数据 bundle 的 DTO（`data_work_id` 的响应）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;
use serde_json::Value;

/// `data_work_id` 的响应行 `{data: <对象>}`。
///
/// `x_data.data` 是 JSONB 文本：解析成功且是对象才下发，否则空对象。
/// 与 legacy 完全一致：先 `unwrap_or(Value::Null)`，再
/// `if bundle.is_object() { bundle } else { {} }`。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DataWorkRow {
    pub data: Value,
}

impl Default for DataWorkRow {
    fn default() -> Self {
        Self {
            data: Value::Object(serde_json::Map::new()),
        }
    }
}

impl DataWorkRow {
    /// 对应 `SELECT data::text AS data FROM x_data WHERE scope = 'work' ...`。
    pub(crate) fn from_row(row: &Row) -> Self {
        let bundle = row
            .get::<_, Option<String>>("data")
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or(Value::Null);
        Self {
            data: if bundle.is_object() {
                bundle
            } else {
                Value::Object(serde_json::Map::new())
            },
        }
    }
}

#[cfg(test)]
mod data_work_contract_tests {
    use crate::dto::contract::serialized_keys;

    use super::DataWorkRow;

    #[test]
    fn dto_contract_data_work_shape() {
        assert_eq!(serialized_keys(&DataWorkRow::default()), vec!["data"]);
        assert_eq!(
            serde_json::to_value(DataWorkRow::default()).expect("DTO 必须可序列化"),
            serde_json::json!({"data": {}}),
            "无行/坏 JSON 时必须下发空对象而不是 null"
        );
    }
}
