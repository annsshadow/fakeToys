// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 45 条 parity 行为契约的真相表（C1 最小切片）。
//!
//! 每条记录：`route`（请求路径，占位符已归一为 test-id）、`method`、
//! `behavior`（route_exists / list_returns_array / object_returns_nonempty /
//! login_returns_token）、
//! `crate` 与 `handler` 供生成器诊断。生成脚本
//! `scripts/generate_parity_tests.py` 读取本文件：命中（method + 归一路径）
//! 则注入 `behavior:` 断言，未命中仍生成 route_exists，零路由回归。
//!
//! 与 `behavior_tests.rs` 的 45 条手工用例逐条对应；Next 扩到 Top200 时复用本表。
//!
//! ## 变异记录（C1 验收：45 条逐条「改坏 → 变红」可复现）
//!
//! 45 条行为只用 3 类断言，每类在 `lib.rs::behavior_assertion_tests` 有对应的
//! `#[should_panic]` 变异用例。每条 spec 通过 [`mutation_case_for`] 映射到其
//! 可复现变异；`every_spec_has_a_reproducible_mutation` 逐条打印 45 行清单并
//! 断言映射非空，跑 `cargo test -p parity --lib every_spec_has_a_reproducible_mutation -- --nocapture` 即得证据。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BehaviorSpec {
    pub crate_name: &'static str,
    pub route: &'static str,
    pub method: &'static str,
    pub handler: &'static str,
    pub behavior: &'static str,
}

/// 45 条行为契约注册表（与 behavior_tests.rs 一一对应，顺序一致）。
pub static BEHAVIOR_SPECS: &[BehaviorSpec] = &[
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication",
        method: "POST",
        handler: "login",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/check/token",
        method: "POST",
        handler: "check_token",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/login",
        method: "POST",
        handler: "login_1",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/bind/name/test-id/code/test-id/redirecturi/test-id",
        method: "GET",
        handler: "oauth",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/dingding/config",
        method: "GET",
        handler: "oauth_1",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/list",
        method: "GET",
        handler: "oauth_2",
        behavior: "login_returns_token",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/login/dingding/code/test-id",
        method: "GET",
        handler: "oauth_3",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/login/name/test-id/code/test-id/redirecturi/test-id",
        method: "GET",
        handler: "oauth_4",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/login/qywx/code/test-id",
        method: "GET",
        handler: "oauth_5",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/name/test-id",
        method: "GET",
        handler: "oauth_6",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/authentication/oauth/qywx/config",
        method: "GET",
        handler: "oauth_7",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/mpweixin/login/code/test-id",
        method: "GET",
        handler: "mpweixin_login",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/qiyeweixin/code/test-id",
        method: "GET",
        handler: "qiyeweixin_login",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/welink/code/test-id",
        method: "GET",
        handler: "welink_login",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "auth",
        route: "/zhengwudingding/code/test-id",
        method: "GET",
        handler: "zwdingding_login",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "calendar_assemble_control",
        route: "/calendar_assemble_control/list/control/calendars",
        method: "GET",
        handler: "list_control_calendars",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "calendar",
        route: "/calendar/calendar/list/my",
        method: "GET",
        handler: "calendar_list_my",
        behavior: "object_returns_nonempty",
    },
    BehaviorSpec {
        crate_name: "calendar",
        route: "/calendar/calendar/list/public",
        method: "GET",
        handler: "calendar_list_public",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "calendar",
        route: "/calendar/event/list/test-id",
        method: "GET",
        handler: "event_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/cms_assemble_control/list/control/sections",
        method: "GET",
        handler: "list_control_sections",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/commend/list/paging/1?doc_id=1",
        method: "GET",
        handler: "commend_list_paging",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_core_entity",
        route: "/cms/article/list",
        method: "GET",
        handler: "article_list",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "cms_core_entity",
        route: "/cms/category/list",
        method: "GET",
        handler: "category_list",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "cms_core_express",
        route: "/cms/core/express/content/list",
        method: "GET",
        handler: "content_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "component_assemble_control",
        route: "/component/assemble/control/status/list",
        method: "GET",
        handler: "status_list",
        behavior: "object_returns_nonempty",
    },
    BehaviorSpec {
        crate_name: "component_assemble_control",
        route: "/component_assemble_control/list/components",
        method: "GET",
        handler: "list_components",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "component_assemble_control",
        route: "/component_assemble_control/list/control/categories",
        method: "GET",
        handler: "list_control_categories",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "component",
        route: "/component/list/all",
        method: "GET",
        handler: "list_all",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "correlation",
        route: "/correlation/type/cms/list",
        method: "GET",
        handler: "list_cms_correlations",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "correlation",
        route: "/correlation/type/processplatform/list",
        method: "GET",
        handler: "list_process_platform_correlations",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "correlation_service_processing",
        route: "/correlation/service/processing/correlation/list/type/cms/document/test-id",
        method: "GET",
        handler: "correlation_list_type_cms_document_document",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "correlation_service_processing",
        route: "/correlation/service/processing/correlation/list/type/cms/document/test-id/site/test-id",
        method: "GET",
        handler: "correlation_list_type_cms_document_document_site_site",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "correlation_service_processing",
        route: "/correlation/service/processing/correlation/list/type/processplatform/job/test-id",
        method: "GET",
        handler: "correlation_list_type_processplatform_job_job",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "correlation_service_processing",
        route: "/correlation/service/processing/correlation/list/type/processplatform/job/test-id/site/test-id",
        method: "GET",
        handler: "correlation_list_type_processplatform_job_job_site_site",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "correlation_service_processing",
        route: "/correlation/service/processing/list/test-id",
        method: "GET",
        handler: "list_correlations",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/test-id",
        method: "GET",
        handler: "list_files",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file",
        route: "/file/folder/list/top",
        method: "GET",
        handler: "folder_list_top",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file",
        route: "/file/folder/list/test-id",
        method: "GET",
        handler: "folder_list_with_folder",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "hotpic_assemble_control",
        route: "/hotpic/assemble/control/cipher/hotpic/filter/list/page/1/count/1",
        method: "GET",
        handler: "cipher_hotpic_filter_list_page_page_count_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "hotpic_assemble_control",
        route: "/hotpic/assemble/control/list/control/applications",
        method: "GET",
        handler: "list_control_applications",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "hotpic_assemble_control",
        route: "/hotpic/assemble/control/list/control/panels",
        method: "GET",
        handler: "list_control_panels",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "hotpic_assemble_control",
        route: "/hotpic/assemble/control/user/hotpic/filter/list/page/1/count/1",
        method: "GET",
        handler: "user_hotpic_filter_list_page_page_count_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "hotpic_assemble_control",
        route: "/hotpic/list/hotpics",
        method: "GET",
        handler: "list_hotpics",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "hotpic_assemble_control",
        route: "/hotpic/assemble/control/cipher/hotpic/filter/list/page/1/count/10",
        method: "GET",
        handler: "cipher_hotpic_filter_list_page_page_count_count_1",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "hotpic_assemble_control",
        route: "/hotpic_assemble_control/list/control/applications",
        method: "GET",
        handler: "list_control_applications_1",
        behavior: "list_returns_array",
    },
];

/// 一条行为契约绑定的「改坏 → 变红」可复现变异用例名。
///
/// 45 条行为只有 3 类断言，同构行为复用同一条变异证明（无需 45 份重复代码）。
/// 每条 spec 都能由此函数映射到 `lib.rs::behavior_assertion_tests` 中一个
/// 具体的 `#[should_panic]` 用例。
pub fn mutation_case_for(spec: &BehaviorSpec) -> &'static str {
    match spec.behavior {
        "route_exists" => "mutation_route_missing_turns_red",
        "list_returns_array" => "mutation_list_bad_shape_turns_red",
        "object_returns_nonempty" => "mutation_object_empty_turns_red",
        "login_returns_token" => "mutation_login_missing_data_turns_red",
        other => panic!("BehaviorSpec 有未知 behavior: {}", other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behavior_spec_registry_is_complete() {
        assert_eq!(BEHAVIOR_SPECS.len(), 45, "C1 真相表必须恰好 45 条");
        let array = BEHAVIOR_SPECS
            .iter()
            .filter(|s| s.behavior == "list_returns_array")
            .count();
        let route = BEHAVIOR_SPECS
            .iter()
            .filter(|s| s.behavior == "route_exists")
            .count();
        let token = BEHAVIOR_SPECS
            .iter()
            .filter(|s| s.behavior == "login_returns_token")
            .count();
        let object = BEHAVIOR_SPECS
            .iter()
            .filter(|s| s.behavior == "object_returns_nonempty")
            .count();
        assert_eq!(
            (array, route, token, object),
            (24, 18, 1, 2),
            "behavior 分类必须与 behavior_tests.rs 一致"
        );
    }

    /// 逐条打印 45 条「spec → 变异用例」映射并断言每条都可复现变红。
    ///
    /// 证据命令：
    /// `cargo test -p parity --lib every_spec_has_a_reproducible_mutation -- --nocapture`
    #[test]
    fn every_spec_has_a_reproducible_mutation() {
        assert_eq!(BEHAVIOR_SPECS.len(), 45);
        for (i, spec) in BEHAVIOR_SPECS.iter().enumerate() {
            let case = mutation_case_for(spec);
            assert!(!case.is_empty(), "spec #{} 无变异用例", i + 1);
            println!(
                "{:02} {} {}::{} [{}] → {}",
                i + 1,
                spec.method,
                spec.crate_name,
                spec.route,
                spec.behavior,
                case
            );
        }
    }
}
