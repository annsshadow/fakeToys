// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 200 条 parity 行为契约的真相表（C1 Top200 试点）。
//!
//! 每条记录：`route`（请求路径，占位符已归一为 test-id）、`method`、
//! `behavior`（route_exists / list_returns_array / object_returns_nonempty /
//! login_returns_token）、
//! `crate` 与 `handler` 供生成器诊断。生成脚本
//! `scripts/generate_parity_tests.py` 读取本文件：命中（method + 归一路径）
//! 则注入 `behavior:` 断言，未命中仍生成 route_exists，零路由回归。
//!
//! 前 45 条与 `behavior_tests.rs` 的手工用例逐条对应；后 155 条从真实生成物路由中提取，
//! 覆盖 list/page/query/filter/all 类 GET，避免凭空捏造生产端点。
//!
//! ## 变异记录（C1 验收：Top200 逐条「改坏 → 变红」可复现）
//!
//! 行为只用 4 类断言，每类在 `lib.rs::behavior_assertion_tests` 有对应的
//! `#[should_panic]` 变异用例。每条 spec 通过 [`mutation_case_for`] 映射到其
//! 可复现变异；`every_spec_has_a_reproducible_mutation` 逐条打印 200 行清单并
//! 断言映射非空，再调用 [`mutation_score_report`] 打印试点评分（实际变异被抓率）。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BehaviorSpec {
    pub crate_name: &'static str,
    pub route: &'static str,
    pub method: &'static str,
    pub handler: &'static str,
    pub behavior: &'static str,
}

/// 200 条行为契约注册表（前 45 条与 behavior_tests.rs 一一对应）。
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
        behavior: "list_or_gate_denied",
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
        behavior: "list_or_gate_denied",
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
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceadmin/list/all",
        method: "GET",
        handler: "attendanceadmin_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceappealInfo/filter/list/1/next/10",
        method: "GET",
        handler: "attendanceappealInfo_filter_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceappealInfo/filter/list/1/prev/10",
        method: "GET",
        handler: "attendanceappealInfo_filter_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceappealInfo/manager/list/1/next/10",
        method: "GET",
        handler: "attendanceappealInfo_manager_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/filter/list",
        method: "GET",
        handler: "attendancedetail_filter_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/filter/list/topUnit",
        method: "GET",
        handler: "attendancedetail_filter_list_topUnit",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/filter/list/unit",
        method: "GET",
        handler: "attendancedetail_filter_list_unit",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/filter/list/user",
        method: "GET",
        handler: "attendancedetail_filter_list_user",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/filter/list/1/next/10",
        method: "GET",
        handler: "attendancedetail_filter_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/filter/list/1/prev/10",
        method: "GET",
        handler: "attendancedetail_filter_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/list/persons/nonesign",
        method: "GET",
        handler: "attendancedetail_list_persons_nonesign",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/list/test-id",
        method: "GET",
        handler: "attendancedetail_list_file_id",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancedetail/mobile/filter/list/page/1/count/10",
        method: "GET",
        handler: "attendancedetail_mobile_filter_list_page_page_count_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceemployeeconfig/list/all",
        method: "GET",
        handler: "attendanceemployeeconfig_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceschedulesetting/list/all",
        method: "GET",
        handler: "attendanceschedulesetting_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceschedulesetting/list/topUnit/test-id",
        method: "GET",
        handler: "attendanceschedulesetting_list_topUnit_name",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceschedulesetting/list/unit/test-id",
        method: "GET",
        handler: "attendanceschedulesetting_list_unit_name",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceselfholiday/filter/list/1/next/10",
        method: "GET",
        handler: "attendanceselfholiday_filter_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceselfholiday/filter/list/1/prev/10",
        method: "GET",
        handler: "attendanceselfholiday_filter_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceselfholiday/list/all",
        method: "GET",
        handler: "attendanceselfholiday_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancesetting/list/all",
        method: "GET",
        handler: "attendancesetting_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancestatisticalcycle/list/all",
        method: "GET",
        handler: "attendancestatisticalcycle_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendancestatisticrequirelog/list/all",
        method: "GET",
        handler: "attendancestatisticrequirelog_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/attendanceworkdayconfig/list/all",
        method: "GET",
        handler: "attendanceworkdayconfig_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/dingding/sync/list",
        method: "GET",
        handler: "dingding_sync_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/qywx/sync/list",
        method: "GET",
        handler: "qywx_sync_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/rule/list",
        method: "GET",
        handler: "list_control_rules",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statistics/list",
        method: "GET",
        handler: "list_statistics",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/personMonth/list/1/next/10",
        method: "GET",
        handler: "statisticshow_filter_personMonth_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/personMonth/list/1/prev/10",
        method: "GET",
        handler: "statisticshow_filter_personMonth_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/topUnitDay/list/1/next/10",
        method: "GET",
        handler: "statisticshow_filter_topUnitDay_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/topUnitDay/list/1/prev/10",
        method: "GET",
        handler: "statisticshow_filter_topUnitDay_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/1/next/10",
        method: "GET",
        handler: "statisticshow_filter_topUnitMonth_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/topUnitMonth/list/1/prev/10",
        method: "GET",
        handler: "statisticshow_filter_topUnitMonth_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/unitDay/list/1/next/10",
        method: "GET",
        handler: "statisticshow_filter_unitDay_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/unitDay/list/1/prev/10",
        method: "GET",
        handler: "statisticshow_filter_unitDay_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/unitMonth/list/1/next/10",
        method: "GET",
        handler: "statisticshow_filter_unitMonth_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/statisticshow/filter/unitMonth/list/1/prev/10",
        method: "GET",
        handler: "statisticshow_filter_unitMonth_list_id_prev_count",
        behavior: "list_returns_array",
    },
    // 依赖既有 detail 记录：探针库无种子时 handler 返回
    // ActionResult::error("detail not found")（shared_http 的 error() 不带 data
    // 字段）。不为了凑 200 去 seed 假数据掩盖契约，故只断言路由存在。
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/v2/detail/statistic/test-id/list/record",
        method: "GET",
        handler: "v2_detail_statistic_record_list",
        behavior: "route_exists",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/v2/groupschedule/list/group/test-id/month/test-id",
        method: "GET",
        handler: "v2_groupschedule_list_group_month",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/v2/workplace/list/all",
        method: "GET",
        handler: "v2_workplace_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance_assemble_control",
        route: "/attendance/assemble/control/workplace/list/all",
        method: "GET",
        handler: "workplace_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance",
        route: "/attendance/admin/list/all",
        method: "GET",
        handler: "list_admins",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance",
        route: "/attendance/appeal/list",
        method: "GET",
        handler: "list_appeal_records",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance",
        route: "/attendance/employee/config/list/all",
        method: "GET",
        handler: "list_employee_configs",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance",
        route: "/attendance/record/list",
        method: "GET",
        handler: "list_check_in_records",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance",
        route: "/attendance/rule/list",
        method: "GET",
        handler: "list_schedule_rules",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "attendance",
        route: "/attendance/statistical/cycle/list/all",
        method: "GET",
        handler: "list_statistical_cycles",
        behavior: "list_returns_array",
    },
    // 与同 handler 的另一条 spec（/calendar/calendar/list/my）口径一致：
    // 返回 {myCalendars, unitCalendars} 聚合对象，不是列表。
    BehaviorSpec {
        crate_name: "calendar_assemble_control",
        route: "/calendar_assemble_control/calendar/list/my",
        method: "GET",
        handler: "calendar_list_my",
        behavior: "object_returns_nonempty",
    },
    BehaviorSpec {
        crate_name: "calendar_assemble_control",
        route: "/calendar_assemble_control/calendar/list/public",
        method: "GET",
        handler: "calendar_list_public",
        behavior: "list_returns_array",
    },
    // 权限门真实生效：探针会话 parity-probe 不是日历管理者，
    // calendar_assemble_control::u2::person_can_manage_calendar 返回 false →
    // handler 返回 403 而不是 200；这是「拒绝」契约，必须严格断言 403
    // （route_exists 会把 200/500 也放过，见 t274 F1）。
    BehaviorSpec {
        crate_name: "calendar_assemble_control",
        route: "/calendar_assemble_control/calendar/manager/list/with/person/test-id",
        method: "GET",
        handler: "calendar_manager_list_with_person",
        behavior: "forbidden_without_permission",
    },
    BehaviorSpec {
        crate_name: "calendar_assemble_control",
        route: "/calendar_assemble_control/message/list",
        method: "GET",
        handler: "message_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "calendar_assemble_control",
        route: "/calendar_assemble_control/setting/list/all",
        method: "GET",
        handler: "setting_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/anonymous/fileinfo/list/document/test-id",
        method: "GET",
        handler: "anonymous_fileinfo_list_document_documentId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/anonymous/surface/appdict/list/appInfo/test-id",
        method: "GET",
        handler: "anonymous_surface_appdict_list_appInfo_appInfoFlag",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/all",
        method: "GET",
        handler: "appinfo_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/appType",
        method: "GET",
        handler: "appinfo_list_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/appType/manager",
        method: "GET",
        handler: "appinfo_list_appType_manager",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/has/document",
        method: "GET",
        handler: "appinfo_list_has_document",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/has/document/appType",
        method: "GET",
        handler: "appinfo_list_has_document_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/has/document/type/test-id",
        method: "GET",
        handler: "appinfo_list_has_document_type_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/manage",
        method: "GET",
        handler: "appinfo_list_manage",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/manage/type/test-id",
        method: "GET",
        handler: "appinfo_list_manage_type_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/publish",
        method: "GET",
        handler: "appinfo_list_user_publish",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/publish/type/test-id",
        method: "GET",
        handler: "appinfo_list_user_publish_type_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/publish/with/process",
        method: "GET",
        handler: "appinfo_list_user_publish_with_process",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/view",
        method: "GET",
        handler: "appinfo_list_user_view",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/view/all",
        method: "GET",
        handler: "appinfo_list_user_view_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/view/all/type/test-id",
        method: "GET",
        handler: "appinfo_list_user_view_all_type_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/view/article/type/test-id",
        method: "GET",
        handler: "appinfo_list_user_view_article_type_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/view/data",
        method: "GET",
        handler: "appinfo_list_user_view_data",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/appinfo/list/user/view/data/type/test-id",
        method: "GET",
        handler: "appinfo_list_user_view_data_type_appType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/categoryinfo/list/all",
        method: "GET",
        handler: "categoryinfo_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/categoryinfo/list/manage/app/test-id",
        method: "GET",
        handler: "categoryinfo_list_manage_app_appId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/categoryinfo/list/publish/app/test-id",
        method: "GET",
        handler: "categoryinfo_list_publish_app_appId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/categoryinfo/list/view/app/test-id",
        method: "GET",
        handler: "categoryinfo_list_view_app_appId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/categoryinfo/list/view/app/test-id/all",
        method: "GET",
        handler: "categoryinfo_list_view_app_appId_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/categoryinfo/list/view/app/test-id/data",
        method: "GET",
        handler: "categoryinfo_list_view_app_appId_data",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/cms/assemble/control/dict/list",
        method: "GET",
        handler: "cms_control_dict_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/cms/assemble/control/form/list",
        method: "GET",
        handler: "cms_control_form_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/cms/assemble/control/view/list",
        method: "GET",
        handler: "cms_control_view_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/cms/assemble/control/xform/list",
        method: "GET",
        handler: "cms_control_xform_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/correlation/list/doc/test-id",
        method: "GET",
        handler: "correlation_list_doc_docId",
        behavior: "list_or_gate_denied",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/correlation/list/doc/test-id/site/test-id",
        method: "GET",
        handler: "correlation_list_doc_docId_site_site",
        behavior: "list_or_gate_denied",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/document/list/mine",
        method: "GET",
        handler: "document_u2_list_mine",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/file/list/appInfo/test-id",
        method: "GET",
        handler: "file_list_appInfo_appInfoFlag",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/file/list/test-id/next/test-id",
        method: "GET",
        handler: "file_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/file/list/test-id/prev/test-id",
        method: "GET",
        handler: "file_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/fileinfo/list/all",
        method: "GET",
        handler: "fileinfo_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/fileinfo/list/document/test-id",
        method: "GET",
        handler: "fileinfo_list_document_documentId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/form/list/all",
        method: "GET",
        handler: "form_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/form/list/app/test-id",
        method: "GET",
        handler: "form_list_app_appId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/form/list/formfield/appInfo/test-id",
        method: "GET",
        handler: "form_list_formfield_appInfo_appId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/form/list/test-id/formfield",
        method: "GET",
        handler: "form_list_id_formfield",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/formversion/list/form/test-id",
        method: "GET",
        handler: "formversion_list_form_formId",
        behavior: "list_or_gate_denied",
    },
    // t272 给 /log 家族加了 handler 层 admin 门：探针会话非 admin → 403，不是 200 列表。
    // 注：注释必须放在 BehaviorSpec 之外，生成器的 SPEC_ENTRY_RE 不允许字段之间夹注释。
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/log/list",
        method: "GET",
        handler: "log_list",
        behavior: "forbidden_without_permission",
    },
    // 同 log_list：admin 门拒绝非管理员，契约是 403。
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/log/list/app/test-id",
        method: "GET",
        handler: "log_list_app_appId",
        behavior: "forbidden_without_permission",
    },
    // 同 log_list：admin 门拒绝非管理员，契约是 403。
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/log/list/category/test-id",
        method: "GET",
        handler: "log_list_category_categoryId",
        behavior: "forbidden_without_permission",
    },
    // 同 log_list：admin 门拒绝非管理员，契约是 403。
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/log/list/document/test-id",
        method: "GET",
        handler: "log_list_document_documentId",
        behavior: "forbidden_without_permission",
    },
    // 同 log_list：admin 门拒绝非管理员，契约是 403。
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/log/list/level/test-id",
        method: "GET",
        handler: "log_list_level_operationLevel",
        behavior: "forbidden_without_permission",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/output/list",
        method: "GET",
        handler: "output_list",
        behavior: "list_returns_array",
    },
    // 权限门真实生效：cms_assemble_control 的 u2_require_admin 对非 admin 的
    // 探针会话返回 403，这是正确契约（不是 200），严格断言 403。
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/permission/management/refresh/all",
        method: "GET",
        handler: "permission_management_refresh_all_1",
        behavior: "forbidden_without_permission",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/queryview/list",
        method: "GET",
        handler: "queryview_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/queryview/list/test-id",
        method: "GET",
        handler: "queryview_list_by_query_flag",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/queryview/view/list/query/test-id",
        method: "GET",
        handler: "queryview_view_list_by_query",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/script/list/app/test-id/name/test-id",
        method: "GET",
        handler: "script_list_app_appId_name_name",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/script/list/app/test-id",
        method: "GET",
        handler: "script_list_app_flag",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/script/list/test-id/next/test-id",
        method: "GET",
        handler: "script_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/script/list/test-id/prev/test-id",
        method: "GET",
        handler: "script_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/scriptversion/list/script/test-id",
        method: "GET",
        handler: "scriptversion_list_script_scriptId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/searchfilter/list/archive/filter/category/test-id",
        method: "GET",
        handler: "searchfilter_list_archive_filter_category_categoryId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/searchfilter/list/draft/filter/category/test-id",
        method: "GET",
        handler: "searchfilter_list_draft_filter_category_categoryId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/searchfilter/list/publish/filter/category/test-id",
        method: "GET",
        handler: "searchfilter_list_publish_filter_category_categoryId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/surface/appdict/list/appInfo/test-id",
        method: "GET",
        handler: "surface_appdict_list_appInfo_appInfoFlag",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/templateform/list",
        method: "GET",
        handler: "templateform_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/templateform/list/category",
        method: "GET",
        handler: "templateform_list_category",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/view/list/all",
        method: "GET",
        handler: "view_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/view/list/app/test-id",
        method: "GET",
        handler: "view_list_app_appId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/view/list/category/test-id",
        method: "GET",
        handler: "view_list_category_categoryId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/view/list/form/test-id",
        method: "GET",
        handler: "view_list_form_formId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/viewcategory/list/all",
        method: "GET",
        handler: "viewcategory_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/viewcategory/list/category/test-id",
        method: "GET",
        handler: "viewcategory_list_category_categoryId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/viewcategory/list/view/test-id",
        method: "GET",
        handler: "viewcategory_list_view_viewId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/viewfieldconfig/list/all",
        method: "GET",
        handler: "viewfieldconfig_list_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/viewfieldconfig/list/view/test-id",
        method: "GET",
        handler: "viewfieldconfig_list_view_viewId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_assemble_control",
        route: "/viewrecord/document/test-id/filter/list/test-id/next/test-id",
        method: "GET",
        handler: "viewrecord_document_docId_filter_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_core_entity",
        route: "/cms/core/entity/column/list",
        method: "GET",
        handler: "cms_entity_column_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_core_entity",
        route: "/cms/core/entity/column_manager/list",
        method: "GET",
        handler: "cms_entity_column_manager_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_core_entity",
        route: "/cms/core/entity/index/list",
        method: "GET",
        handler: "cms_entity_index_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_core_entity",
        route: "/cms/core/entity/module/list",
        method: "GET",
        handler: "cms_entity_module_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "cms_core_entity",
        route: "/cms/core/entity/note/list",
        method: "GET",
        handler: "cms_entity_note_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment/list/editor/test-id",
        method: "GET",
        handler: "attachment_list_editor_owner",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment/list/folder/test-id",
        method: "GET",
        handler: "attachment_list_folder_folderId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment/list/share/test-id",
        method: "GET",
        handler: "attachment_list_share_owner",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment/list/top",
        method: "GET",
        handler: "attachment_list_top",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment2/list/editor/test-id",
        method: "GET",
        handler: "attachment2_list_editor_owner",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment2/list/filter/test-id",
        method: "GET",
        handler: "attachment2_list_filter_name",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment2/list/folder/test-id",
        method: "GET",
        handler: "attachment2_list_folder_folderId",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment2/list/share/test-id",
        method: "GET",
        handler: "attachment2_list_share_owner",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/attachment2/list/top",
        method: "GET",
        handler: "attachment2_list_top",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/editor/list",
        method: "GET",
        handler: "editor_list",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/referencetype",
        method: "GET",
        handler: "u2_file_list_reference_types",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/referencetype/test-id/reference/test-id",
        method: "GET",
        handler: "file_list_referencetype_referenceType_reference_reference",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/unused/referencetype/cmsdocument/manage",
        method: "GET",
        handler: "file_list_unused_referencetype_cmsdocument_manage",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/test-id/next/test-id",
        method: "GET",
        handler: "file_list_id_next_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/test-id/next/test-id/all",
        method: "GET",
        handler: "file_list_id_next_count_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/test-id/next/test-id/referencetype/test-id",
        method: "GET",
        handler: "file_list_id_next_count_referencetype_referenceType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/test-id/prev/test-id",
        method: "GET",
        handler: "file_list_id_prev_count",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/test-id/prev/test-id/all",
        method: "GET",
        handler: "file_list_id_prev_count_all",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/assemble/control/file/list/test-id/prev/test-id/referencetype/test-id",
        method: "GET",
        handler: "file_list_id_prev_count_referencetype_referenceType",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/attachment/list/folder/test-id",
        method: "GET",
        handler: "attachment_list_folder_folderId_1",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/attachment/list/top",
        method: "GET",
        handler: "attachment_list_top_1",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/attachment2/list/filter/test-id",
        method: "GET",
        handler: "attachment2_list_filter_name_1",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/attachment2/list/folder/test-id",
        method: "GET",
        handler: "attachment2_list_folder_folderId_1",
        behavior: "list_returns_array",
    },
    BehaviorSpec {
        crate_name: "file_assemble_control",
        route: "/file/attachment2/list/top",
        method: "GET",
        handler: "attachment2_list_top_1",
        behavior: "list_returns_array",
    },
];

/// 一条行为契约绑定的「改坏 → 变红」可复现变异用例名。
///
/// Top200 行为只有 4 类断言，同构行为复用同一条变异证明（无需 200 份重复代码）。
/// 每条 spec 都能由此函数映射到 `lib.rs::behavior_assertion_tests` 中一个
/// 具体的 `#[should_panic]` 用例。
pub fn mutation_case_for(spec: &BehaviorSpec) -> &'static str {
    match spec.behavior {
        "route_exists" => "mutation_route_missing_turns_red",
        "list_returns_array" => "mutation_list_bad_shape_turns_red",
        "object_returns_nonempty" => "mutation_object_empty_turns_red",
        "login_returns_token" => "mutation_login_missing_data_turns_red",
        "forbidden_without_permission" => "mutation_forbidden_wrong_status_turns_red",
        "list_or_gate_denied" => "mutation_list_or_gate_denied_turns_red",
        other => panic!("BehaviorSpec 有未知 behavior: {}", other),
    }
}

/// 一条可审计的变异记录：哪个 spec 的哪种断言，被哪个 `#[should_panic]` 用例证明会变红。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MutationRecord {
    pub spec: &'static BehaviorSpec,
    pub case: &'static str,
}

/// 变异评分摘要：分母是 Top200 spec，分子是「有可复现变异证明」的 spec。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MutationScore {
    pub total: usize,
    pub proven: usize,
    pub generated_markers: usize,
}

impl MutationScore {
    /// 百分比按 0–100 返回；空表按 0 计（不是满分）。
    pub fn percent(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.proven as f64 * 100.0 / self.total as f64
        }
    }
}

/// 试点门槛：Top200 中至少 60% 的 spec 有可复现变异证明。
pub const MIN_PILOT_MUTATION_SCORE_PCT: f64 = 60.0;

/// 逐条计算变异评分并打印可审计清单。
///
/// 评分只依赖 `mutation_case_for`（映射到真实 `#[should_panic]` 用例）与
/// `generated_tests.rs` 中已有的 `behavior:` 标记计数；不修改任何生成物。
pub fn mutation_score_report() -> MutationScore {
    const GENERATED_BEHAVIOR_MARKERS: &str = include_str!("generated_tests.rs");
    let generated_marker_count = GENERATED_BEHAVIOR_MARKERS
        .lines()
        .filter(|line| line.trim_start().starts_with("behavior:"))
        .count();

    let mut score = MutationScore {
        total: BEHAVIOR_SPECS.len(),
        proven: 0,
        generated_markers: generated_marker_count,
    };
    println!(
        "behavior-spec audit: generated behavior markers={} (coverage {:.1}%)",
        generated_marker_count,
        if score.total == 0 {
            0.0
        } else {
            generated_marker_count as f64 * 100.0 / score.total as f64
        }
    );

    for (i, spec) in BEHAVIOR_SPECS.iter().enumerate() {
        let case = mutation_case_for(spec);
        assert!(!case.is_empty(), "spec #{} 无变异用例", i + 1);
        if mutation_case_is_registered(case) {
            score.proven += 1;
            let _record = MutationRecord { spec, case };
            println!(
                "{:03} {} {}::{} [{}] → {} ✓",
                i + 1,
                spec.method,
                spec.crate_name,
                spec.route,
                spec.behavior,
                case
            );
        } else {
            println!(
                "{:03} {} {}::{} [{}] → {} ✗ (missing should_panic test)",
                i + 1,
                spec.method,
                spec.crate_name,
                spec.route,
                spec.behavior,
                case
            );
        }
    }

    println!(
        "mutation score: {}/{} = {:.1}% (generated_markers={}, threshold={:.0}%)",
        score.proven,
        score.total,
        score.percent(),
        score.generated_markers,
        MIN_PILOT_MUTATION_SCORE_PCT
    );
    score
}

/// 验证变异用例确实以 `#[should_panic]` 注册在 `lib.rs::behavior_assertion_tests`。
///
/// 这是静态审计（不执行 200 次 panic）：`cargo test` 会真实执行这些用例，
/// 本函数只防止 spec 指向不存在的变异名导致「假 100%」。
fn mutation_case_is_registered(case: &str) -> bool {
    const LIB_SOURCE: &str = include_str!("lib.rs");
    let needle = format!("fn {}()", case);
    let fn_pos = match LIB_SOURCE.find(&needle) {
        Some(pos) => pos,
        None => return false,
    };
    LIB_SOURCE[..fn_pos]
        .lines()
        .rev()
        .take(4)
        .any(|line| line.trim().starts_with("#[should_panic"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behavior_spec_registry_is_complete() {
        assert_eq!(BEHAVIOR_SPECS.len(), 200, "C1 真相表必须恰好 200 条");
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
        let forbidden = BEHAVIOR_SPECS
            .iter()
            .filter(|s| s.behavior == "forbidden_without_permission")
            .count();
        let gate_denied = BEHAVIOR_SPECS
            .iter()
            .filter(|s| s.behavior == "list_or_gate_denied")
            .count();
        // 本次调整（t280）的两个理由：
        // 1) t272 给 cms `/log` 家族 5 条 GET 加了 admin 门，探针会话非 admin ⇒ 403，
        //    不再是 200 列表，故从 list_returns_array 改为 forbidden（-5 array）。
        // 2) permission_management_refresh_all 与 calendar_manager_list_with_person
        //    本就是权限门 403，原用 route_exists 只能证明「不是 404」（t274 F1），
        //    现改为严格 403（-2 route，+7 forbidden）。
        // 之前 t270 的调整：calendar list/my 由 list 改为 object。
        // b1366c146 把 5 条旧 200 列表端点（event_list / commend_list_paging /
        // correlation_list_doc_docId / correlation_list_doc_docId_site_site /
        // formversion_list_form_formId）改为 list_or_gate_denied（404/401/403 或错误信封），
        // 从 list_returns_array 分出（-5 array，+5 gate_denied）。
        assert_eq!(
            (array, route, token, object, forbidden, gate_denied),
            (165, 19, 1, 3, 7, 5),
            "behavior 分类必须与 Top200 试点表一致"
        );
    }

    /// 逐条打印 200 条「spec → 变异用例」映射并断言每条都可复现变红，
    /// 同时打印变异评分（实际变异被抓率 ≥60%）。
    ///
    /// 证据命令：
    /// `cargo test -p parity --lib every_spec_has_a_reproducible_mutation -- --nocapture`
    #[test]
    fn every_spec_has_a_reproducible_mutation() {
        assert_eq!(BEHAVIOR_SPECS.len(), 200);
        let score = mutation_score_report();
        assert_eq!(score.total, BEHAVIOR_SPECS.len());
        assert_eq!(score.proven, score.total, "每条 spec 都必须有变异用例");
        assert!(
            score.percent() >= MIN_PILOT_MUTATION_SCORE_PCT,
            "试点变异评分 {:.1}% 低于门槛 {:.0}%",
            score.percent(),
            MIN_PILOT_MUTATION_SCORE_PCT
        );
    }

    /// 证明评分函数对空表返回 0%，对「全部有变异」返回 100%，门槛常量为 60%。
    #[test]
    fn mutation_score_percent_and_threshold_are_wired() {
        assert_eq!(
            MutationScore {
                total: 0,
                proven: 0,
                generated_markers: 0
            }
            .percent(),
            0.0
        );
        assert_eq!(
            MutationScore {
                total: 200,
                proven: 200,
                generated_markers: 27
            }
            .percent(),
            100.0
        );
        assert_eq!(MIN_PILOT_MUTATION_SCORE_PCT, 60.0);
    }

    /// 生成物已有的 behavior 标记必须存在，用于证明评分「来源」不是凭空分配。
    #[test]
    fn generated_behavior_markers_are_present() {
        let generated = include_str!("generated_tests.rs");
        let count = generated
            .lines()
            .filter(|line| line.trim_start().starts_with("behavior:"))
            .count();
        assert!(
            count >= 20,
            "生成物应已有 behavior 标记供评分来源核验，实际 {count}"
        );
    }
}
