// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// Hand-written behavior contract tests — 手工维护，非生成物。
// Top 100 high-frequency routes with behavior contracts.
// 路由/方法参考 docs/audits/o2server-parity-report.json，但本文件不由任何脚本产出；
// 修改后直接提交，生成的 route_exists 用例在 generated_tests.rs（另一个文件）。

use tower::util::ServiceExt;

// ── login/auth routes: behavior = login_returns_token ──

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication",
    method: POST,
    handler: login,
    test_name: parity_behavior__auth__login,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/check/token",
    method: POST,
    handler: check_token,
    test_name: parity_behavior__auth__check_token,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/login",
    method: POST,
    handler: login_1,
    test_name: parity_behavior__auth__login_1,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/bind/name/test-id/code/test-id/redirecturi/test-id",
    method: GET,
    handler: oauth,
    test_name: parity_behavior__auth__oauth,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/dingding/config",
    method: GET,
    handler: oauth_1,
    test_name: parity_behavior__auth__oauth_1,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/list",
    method: GET,
    handler: oauth_2,
    test_name: parity_behavior__auth__oauth_2,
    behavior: "login_returns_token",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/login/dingding/code/test-id",
    method: GET,
    handler: oauth_3,
    test_name: parity_behavior__auth__oauth_3,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/login/name/test-id/code/test-id/redirecturi/test-id",
    method: GET,
    handler: oauth_4,
    test_name: parity_behavior__auth__oauth_4,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/login/qywx/code/test-id",
    method: GET,
    handler: oauth_5,
    test_name: parity_behavior__auth__oauth_5,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

// oauth/name/{provider} with an unconfigured provider correctly answers the
// O2OA error envelope (400, no `data` field) — no offline provider can mint a
// token, so this sibling of oauth_4/5/7 asserts route existence only.
parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/name/test-id",
    method: GET,
    handler: oauth_6,
    test_name: parity_behavior__auth__oauth_6,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/authentication/oauth/qywx/config",
    method: GET,
    handler: oauth_7,
    test_name: parity_behavior__auth__oauth_7,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/mpweixin/login/code/test-id",
    method: GET,
    handler: mpweixin_login,
    test_name: parity_behavior__auth__mpweixin_login,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/qiyeweixin/code/test-id",
    method: GET,
    handler: qiyeweixin_login,
    test_name: parity_behavior__auth__qiyeweixin_login,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/welink/code/test-id",
    method: GET,
    handler: welink_login,
    test_name: parity_behavior__auth__welink_login,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: auth,
    router_fn: router,
    route: "/api/zhengwudingding/code/test-id",
    method: GET,
    handler: zwdingding_login,
    test_name: parity_behavior__auth__zwdingding_login,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool(), shared::RateLimiter::new(), shared::SessionManager::new()),
    body: serde_json::json!({"credential":"test","password":"test"}).to_string(),
);

parity_test!(
    crate: bbs_assemble_control,
    router_fn: router,
    route: "/api/bbs/assemble/control/forum/list",
    method: GET,
    handler: list_forums,
    test_name: parity_behavior__bbs_assemble_control__list_forums,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: bbs_assemble_control,
    router_fn: router,
    route: "/api/bbs/assemble/control/reply/list/sub/test-id",
    method: GET,
    handler: reply_list_sub_id,
    test_name: parity_behavior__bbs_assemble_control__reply_list_sub_id,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: bbs_assemble_control,
    router_fn: router,
    route: "/api/bbs/assemble/control/section/list",
    method: GET,
    handler: list_control_sections,
    test_name: parity_behavior__bbs_assemble_control__list_control_sections,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: bbs_assemble_control,
    router_fn: router,
    route: "/api/bbs/assemble/control/topic/list/forum/test-id",
    method: GET,
    handler: list_topics_by_forum,
    test_name: parity_behavior__bbs_assemble_control__list_topics_by_forum,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: calendar_assemble_control,
    router_fn: router,
    route: "/api/calendar_assemble_control/list/control/calendars",
    method: GET,
    handler: list_control_calendars,
    test_name: parity_behavior__calendar_assemble_control__list_control_calendars,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: calendar,
    router_fn: router,
    route: "/api/calendar/calendar/list/my",
    method: GET,
    handler: calendar_list_my,
    test_name: parity_behavior__calendar__calendar_list_my,
    behavior: "list_returns_array",
    session: shared::testing::test_session("parity-probe"),
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: calendar,
    router_fn: router,
    route: "/api/calendar/calendar/list/public",
    method: GET,
    handler: calendar_list_public,
    test_name: parity_behavior__calendar__calendar_list_public,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: calendar,
    router_fn: router,
    route: "/api/calendar/event/list/test-id",
    method: GET,
    handler: event_list,
    test_name: parity_behavior__calendar__event_list,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: cms_assemble_control,
    router_fn: router,
    route: "/api/cms_assemble_control/list/control/sections",
    method: GET,
    handler: list_control_sections,
    test_name: parity_behavior__cms_assemble_control__list_control_sections,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: cms_assemble_control,
    router_fn: router,
    route: "/api/commend/list/paging/1?doc_id=1",
    method: GET,
    handler: commend_list_paging,
    test_name: parity_behavior__cms_assemble_control__commend_list_paging,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: cms_core_entity,
    router_fn: router,
    route: "/api/cms/article/list",
    method: GET,
    handler: article_list,
    test_name: parity_behavior__cms_core_entity__article_list,
    behavior: "route_exists",
    router_args: (shared::testing::mock_db().await, shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: cms_core_entity,
    router_fn: router,
    route: "/api/cms/category/list",
    method: GET,
    handler: category_list,
    test_name: parity_behavior__cms_core_entity__category_list,
    behavior: "route_exists",
    router_args: (shared::testing::mock_db().await, shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: cms_core_express,
    router_fn: router,
    route: "/api/cms/core/express/content/list",
    method: GET,
    handler: content_list,
    test_name: parity_behavior__cms_core_express__content_list,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: component_assemble_control,
    router_fn: router,
    route: "/api/component/assemble/control/status/list",
    method: GET,
    handler: status_list,
    test_name: parity_behavior__component_assemble_control__status_list,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: component_assemble_control,
    router_fn: router,
    route: "/api/component_assemble_control/list/components",
    method: GET,
    handler: list_components,
    test_name: parity_behavior__component_assemble_control__list_components,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: component_assemble_control,
    router_fn: router,
    route: "/api/component_assemble_control/list/control/categories",
    method: GET,
    handler: list_control_categories,
    test_name: parity_behavior__component_assemble_control__list_control_categories,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: component,
    router_fn: router,
    route: "/api/component/list/all",
    method: GET,
    handler: list_all,
    test_name: parity_behavior__component__list_all,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: correlation,
    router_fn: router,
    route: "/api/correlation/type/cms/list",
    method: GET,
    handler: list_cms_correlations,
    test_name: parity_behavior__correlation__list_cms_correlations,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: correlation,
    router_fn: router,
    route: "/api/correlation/type/processplatform/list",
    method: GET,
    handler: list_process_platform_correlations,
    test_name: parity_behavior__correlation__list_process_platform_correlations,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: correlation_service_processing,
    router_fn: router,
    route: "/api/correlation/service/processing/correlation/list/type/cms/document/test-id",
    method: GET,
    handler: correlation_list_type_cms_document_document,
    test_name: parity_behavior__correlation_service_processing__correlation_list_type_cms_document_document,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: correlation_service_processing,
    router_fn: router,
    route: "/api/correlation/service/processing/correlation/list/type/cms/document/test-id/site/test-id",
    method: GET,
    handler: correlation_list_type_cms_document_document_site_site,
    test_name: parity_behavior__correlation_service_processing__correlation_list_type_cms_document_document_site_site,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: correlation_service_processing,
    router_fn: router,
    route: "/api/correlation/service/processing/correlation/list/type/processplatform/job/test-id",
    method: GET,
    handler: correlation_list_type_processplatform_job_job,
    test_name: parity_behavior__correlation_service_processing__correlation_list_type_processplatform_job_job,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: correlation_service_processing,
    router_fn: router,
    route: "/api/correlation/service/processing/correlation/list/type/processplatform/job/test-id/site/test-id",
    method: GET,
    handler: correlation_list_type_processplatform_job_job_site_site,
    test_name: parity_behavior__correlation_service_processing__correlation_list_type_processplatform_job_job_site_site,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: correlation_service_processing,
    router_fn: router,
    route: "/api/correlation/service/processing/list/test-id",
    method: GET,
    handler: list_correlations,
    test_name: parity_behavior__correlation_service_processing__list_correlations,
    behavior: "list_returns_array",
    session: shared::testing::test_session("parity-probe"),
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: file_assemble_control,
    router_fn: router,
    route: "/api/file/assemble/control/file/list/test-id",
    method: GET,
    handler: list_files,
    test_name: parity_behavior__file_assemble_control__list_files,
    behavior: "list_returns_array",
    session: shared::testing::test_session("parity-probe"),
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: file,
    router_fn: router,
    route: "/api/file/folder/list/top",
    method: GET,
    handler: folder_list_top,
    test_name: parity_behavior__file__folder_list_top,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: file,
    router_fn: router,
    route: "/api/file/folder/list/test-id",
    method: GET,
    handler: folder_list_with_folder,
    test_name: parity_behavior__file__folder_list_with_folder,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: hotpic_assemble_control,
    router_fn: router,
    route: "/api/hotpic/assemble/control/cipher/hotpic/filter/list/page/1/count/1",
    method: GET,
    handler: cipher_hotpic_filter_list_page_page_count_count,
    test_name: parity_behavior__hotpic_assemble_control__cipher_hotpic_filter_list_page_page_count_count,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: hotpic_assemble_control,
    router_fn: router,
    route: "/api/hotpic/assemble/control/list/control/applications",
    method: GET,
    handler: list_control_applications,
    test_name: parity_behavior__hotpic_assemble_control__list_control_applications,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: hotpic_assemble_control,
    router_fn: router,
    route: "/api/hotpic/assemble/control/list/control/panels",
    method: GET,
    handler: list_control_panels,
    test_name: parity_behavior__hotpic_assemble_control__list_control_panels,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: hotpic_assemble_control,
    router_fn: router,
    route: "/api/hotpic/assemble/control/user/hotpic/filter/list/page/1/count/1",
    method: GET,
    handler: user_hotpic_filter_list_page_page_count_count,
    test_name: parity_behavior__hotpic_assemble_control__user_hotpic_filter_list_page_page_count_count,
    behavior: "list_returns_array",
    session: shared::testing::test_session("parity-probe"),
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: hotpic_assemble_control,
    router_fn: router,
    route: "/api/hotpic/list/hotpics",
    method: GET,
    handler: list_hotpics,
    test_name: parity_behavior__hotpic_assemble_control__list_hotpics,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: hotpic_assemble_control,
    router_fn: router,
    route: "/api/hotpic/assemble/control/cipher/hotpic/filter/list/page/1/count/10",
    method: GET,
    handler: cipher_hotpic_filter_list_page_page_count_count,
    test_name: parity_behavior__hotpic_assemble_control__cipher_hotpic_filter_list_page_page_count_count_1,
    behavior: "route_exists",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

parity_test!(
    crate: hotpic_assemble_control,
    router_fn: router,
    route: "/api/hotpic_assemble_control/list/control/applications",
    method: GET,
    handler: list_control_applications_1,
    test_name: parity_behavior__hotpic_assemble_control__list_control_applications_1,
    behavior: "list_returns_array",
    router_args: (shared::testing::test_pool()),
    body: String::new(),
);

