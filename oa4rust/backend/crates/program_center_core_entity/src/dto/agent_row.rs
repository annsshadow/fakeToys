// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cte_agent 的 8 键行 DTO
//! （id/name/type/alias/description/validated/enable/cron）。
//!
//! 对应 handlers/agent.rs 中 agent_list / agent_create / agent_update 三处
//! 逐字相同的 Map::from_iter 手写映射（agent_delete 是 {id} 回执）。
//!
//! 数据源是 SeaORM `Model`：没有手写 SELECT 投影。
//!
//! `type` 不是实体列，是恒为 `"agent"` 的常量（三个 handler 都是
//! `Value::String("agent".to_string())`），由 `from_model` 原样填。
//!
//! NULL 语义：文本字段非 Option `String` → 默认 `""`；`validated` / `enable` 是 `bool` → 默认 `false`；
//! `deleted_at` 只在 WHERE 用，不进 DTO。

use crate::entities::cte_agent::Model;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub agent_type: String,
    pub alias: String,
    pub description: String,
    pub validated: bool,
    pub enable: bool,
    pub cron: String,
}

impl AgentRow {
    /// `type` 是 legacy 响应里的固定类型标签（不是列）。
    pub(crate) const TYPE_LABEL: &'static str = "agent";

    pub(crate) fn from_model(m: &Model) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            agent_type: Self::TYPE_LABEL.to_string(),
            alias: m.alias.clone(),
            description: m.description.clone(),
            validated: m.validated,
            enable: m.enable,
            cron: m.cron.clone(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract_support::{
        assert_one_from_model_per_handler, entity_columns, from_model_fields, json_keys, set,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("agent_row.rs");
    const H_SRC: &str = include_str!("../handlers/agent.rs");
    const E_SRC: &str = include_str!("../entities/cte_agent.rs");
    const FUNCS: [(&str, &str); 3] = [
        ("agent_list", "m"),
        ("agent_create", "&model"),
        ("agent_update", "&updated"),
    ];
    const KEYS: [&str; 8] = [
        "alias",
        "cron",
        "description",
        "enable",
        "id",
        "name",
        "type",
        "validated",
    ];
    /// `type` 是常量标签，不是模型字段，所以只比 7 个模型字段。
    const FIELDS: [&str; 7] = [
        "alias",
        "cron",
        "description",
        "enable",
        "id",
        "name",
        "validated",
    ];

    #[test]
    fn dto_contract_agent_keys() {
        assert_eq!(json_keys(&AgentRow::default()), set(&KEYS));
    }

    #[test]
    fn dto_contract_agent_from_model_fields() {
        assert_eq!(from_model_fields(DTO_SRC), set(&FIELDS));
        // type 必须是常量标签（不是从模型里读的列）。
        assert!(DTO_SRC.contains("agent_type: Self::TYPE_LABEL.to_string()"));
    }

    #[test]
    fn dto_contract_agent_covers_entity_columns() {
        assert_eq!(set(&FIELDS), entity_columns(E_SRC));
    }

    #[test]
    fn dto_contract_agent_null_semantics() {
        // Default 下 type 是 ""（结构体默认值）；from_model 恒填 "agent"。
        assert_eq!(
            serde_json::to_value(AgentRow::default()).expect("可序列化"),
            serde_json::json!({"id": "", "name": "", "type": "", "alias": "", "description": "", "validated": false, "enable": false, "cron": ""})
        );
    }

    #[test]
    fn dto_contract_agent_handlers_use_dto() {
        assert_one_from_model_per_handler(H_SRC, &FUNCS, "AgentRow");
    }
}
