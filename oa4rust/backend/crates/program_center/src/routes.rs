// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{delete, get, post, put},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    adminlogin_logout,
    agent_create,
    agent_delete_flag,
    agent_flag_file,
    agent_list_all,
    agent_save,
    andfx_pull_sync,
    application_create,
    application_delete,
    application_get_by_id,
    application_list,
    application_save,
    applications,
    apppack_android_repack,
    apppack_android_start,
    apppack_file_download,
    apppack_file_last,
    apppack_info_list,
    apppack_logo_get,
    apppack_publish,
    apppack_server_connect,
    appstyle_current_update,
    appstyle_image_application_top,
    appstyle_image_application_top_erase,
    appstyle_image_launch_logo,
    appstyle_image_launch_logo_erase,
    appstyle_image_login_avatar,
    appstyle_image_login_avatar_erase,
    appstyle_image_menu_logo_blur,
    appstyle_image_menu_logo_blur_erase,
    appstyle_image_menu_logo_focus,
    appstyle_image_menu_logo_focus_erase,
    appstyle_image_process_default,
    appstyle_image_process_default_erase,
    appstyle_image_setup_about_logo,
    appstyle_image_setup_about_logo_erase,
    appstyle_index_portal,
    authentication_who,
    bar_create_mass_from_count,
    bar_select1_field_field_value_value_count_count,
    bar_select2_count_count,
    bar_select3_field_field_value_value_count_count,
    bar_select4_field_field_value_value_count_count,
    cachedispatch_dispatch,
    captcha_id_validate_answer_answer,
    captcha_list,
    captcha_v2_create_width_width_height_height,
    center_applications,
    center_regist_applications,
    center_regist_applications_update,
    center_version,
    code_create_mobile_mobile,
    code_list,
    code_list_paging_page_size_size,
    code_validate_mobile_mobile_answer_answer,
    code_validate_mobile_mobile_answer_answer_cascade,
    collect_add,
    collect_code_mobile_mobile,
    collect_connect,
    collect_controllebbs,
    collect_create,
    collect_delete,
    collect_disconnect,
    collect_list,
    collect_login,
    collect_mobile_check_connect,
    collect_name_name_exist,
    collect_person,
    collect_resetpassword,
    collect_save,
    collect_sync_area,
    collect_updateUnit,
    collect_urlMapping,
    collect_validate,
    collect_validate_codeanswer,
    collect_validate_direct,
    collect_validate_password,
    command_execute,
    command_list_node,
    config_centerserver,
    config_change_password,
    config_collect,
    config_license,
    config_list,
    config_list_application,
    config_list_dump_data,
    config_list_dump_data_current_node,
    config_list_entity,
    config_open,
    config_open_get_disable_export_enable,
    config_open_run_time_config,
    config_person,
    config_portal,
    config_proxy,
    config_save,
    config_ternary_management,
    config_token,
    current_style,
    datastructure_fileds_all,
    datastructure_tables_all,
    deploy_id,
    deploy_list_paging_page_size_size,
    deploy_server_o2,
    deploy_server_resource,
    deploy_web_resource_as_new_asNew,
    designer_search,
    dict_create,
    dict_data_delete_path,
    dict_data_save_put,
    dict_delete_id,
    dict_dictFlag_data,
    dict_dictFlag_data_post,
    dict_dictFlag_path_data,
    dict_dictFlag_path_data_mockdeletetoget,
    dict_dictFlag_path_data_mockputtopost,
    dict_id,
    dict_list,
    dict_list_paging_page_size_size,
    dingding_get_callback_aes,
    dingding_pull_sync,
    dingding_request_pull_sync,
    dingding_sync_organization_callback,
    dingding_sync_organization_register_callback_enable,
    distribute_assemble_source_source,
    distribute_webserver_assemble_source_source,
    foo_create_mass_from_count,
    input_compare,
    input_cover,
    input_create,
    input_prepare_cover,
    input_prepare_create,
    invoke_create,
    invoke_delete,
    invoke_flag,
    invoke_flag_execute,
    invoke_flag_execute_get,
    invoke_flag_file,
    invoke_list,
    invoke_list_category,
    invoke_list_with_category_category,
    invoke_save,
    invoke_token,
    jest_center_list,
    jest_clear_cache_source,
    jest_list,
    jest_version,
    market_cloud_unit_is_vip,
    market_flag,
    market_flag_cover_pic,
    market_flag_install_log,
    market_flag_install_or_update,
    market_flag_installed_version,
    market_flag_uninstall,
    market_id_download,
    market_install_offline,
    market_list_category,
    market_list_install_log_paging_page_size_size,
    market_list_paging_page_size_size,
    market_list_paging_page_size_size_category_category,
    market_list_top_three,
    module_compare_upload,
    module_id_compare,
    module_list,
    module_list_category,
    module_output,
    module_output_flag_file,
    module_output_list_structure,
    module_output_structure,
    module_remove_structure_id,
    module_write_flag,
    modules_all,
    mpweixin_check,
    mpweixin_media_add_forever,
    mpweixin_menu_add,
    mpweixin_menu_create_to_weixin,
    mpweixin_menu_delete_id,
    mpweixin_menu_list_weixin,
    mpweixin_menu_subscribe,
    mpweixin_menu_update_id,
    mpweixin_message_template_send,
    output_flag_select_file,
    output_list,
    prompterrorlog_count_exceptionclass,
    prompterrorlog_count_loggername,
    prompterrorlog_id,
    prompterrorlog_list_id_next_count,
    prompterrorlog_list_id_next_count_date_date,
    prompterrorlog_list_id_next_count_exceptionclass_exceptionClass,
    prompterrorlog_list_id_next_count_loggername_loggerName,
    prompterrorlog_list_id_prev_count,
    prompterrorlog_list_id_prev_count_date_date,
    prompterrorlog_list_id_prev_count_exceptionclass_exceptionClass,
    prompterrorlog_list_id_prev_count_loggername_loggerName,
    qiyeweixin_get_callback_aes,
    qiyeweixin_pull_sync,
    qiyeweixin_send_getprivateinfo_message,
    schedule_list_schedule,
    schedule_list_schedulelocal,
    schedule_list_schedulelog_application_application,
    schedule_report,
    schedule_schedule_fire,
    script_create,
    script_delete_id,
    script_flag,
    script_list,
    script_list_paging_page_size_size,
    script_save_flag,
    script_update_id,
    // plan002 U2 鏂板绔偣锛圝ava 瀵归綈缂哄彛锛?
    storagemappings_list,
    tokenthreshold_update,
    u3_agent_file_flag,
    u3_agent_flag_disable,
    u3_agent_flag_enable,
    u3_agent_flag_execute,
    // plan002 U2 终扫闭合（U3 批次）
    u3_agent_get_flag,
    u3_agent_update_flag,
    u3_appstyle_application_top_erase_get,
    u3_appstyle_current_update_get,
    u3_appstyle_image_application_top_put,
    u3_appstyle_image_launch_logo_put,
    u3_appstyle_image_login_avatar_put,
    u3_appstyle_image_menu_logo_blur_put,
    u3_appstyle_image_menu_logo_focus_put,
    u3_appstyle_image_process_default_put,
    u3_appstyle_image_setup_about_logo_put,
    u3_appstyle_menu_logo_blur_erase_get,
    u3_appstyle_menu_logo_focus_erase_get,
    u3_appstyle_process_default_erase_get,
    u3_appstyle_put,
    u3_appstyle_setup_about_logo_erase_get,
    u3_bar_create_mass_from_count,
    u3_bar_select1_field_value_count,
    u3_bar_select2_count,
    u3_bar_select3_field_value_count,
    u3_bar_select4_field_value_count,
    u3_collect_controllermobile_get,
    u3_collect_delete_name_mobile_code,
    u3_collect_resetpassword_put,
    u3_collect_update,
    u3_collect_urlmapping_put,
    u3_config_change_password_post,
    u3_config_collect_put,
    u3_config_dump,
    u3_config_open_post,
    u3_config_open_run_time_post,
    u3_config_portal_put,
    u3_config_proxy_put,
    u3_config_ternary_management_post,
    u3_deploy_server_resource_post,
    u3_dict_update_id,
    u3_distribute_source_get,
    u3_distribute_webserver_source_get,
    u3_foo_create_mass_from_count,
    u3_invoke_execute,
    u3_invoke_execute_with_token,
    u3_invoke_file_put,
    u3_invoke_list_all,
    u3_invoke_list_by_category,
    u3_jest_clear_cache_source,
    u3_market_cover_pic_flag,
    u3_market_get_flag,
    u3_market_install_log_flag,
    u3_market_install_log_paging_post,
    u3_market_list_paging_category,
    u3_market_list_paging_post,
    u3_module_compare_upload_put,
    u3_module_list_put,
    u3_module_output_put,
    u3_module_output_structure_latest,
    u3_mpweixin_check_post,
    u3_mpweixin_menu_latest,
    u3_mpweixin_template_send_post,
    u3_output_select_put,
    u3_prompterrorlog_create,
    u3_qiyeweixin_create,
    u3_qiyeweixin_request_pull_sync_post,
    u3_schedule_fire_post,
    u3_script_name_imported,
    u3_script_save_name,
    u3_unexpectederrorlog_create,
    u3_welink_pull_sync,
    u3_welink_request_pull_sync_post,
    unexpectederrorlog_id,
    unexpectederrorlog_list_id_next_count,
    unexpectederrorlog_list_id_next_count_date_date,
    unexpectederrorlog_list_id_prev_count,
    unexpectederrorlog_list_id_prev_count_date_date,
    validation_meta,
    validation_scripting_benchmark,
    validation_timeout_timeout,
    warnlog_create,
    warnlog_id,
    warnlog_list_next_count,
    warnlog_list_next_count_date_date,
    warnlog_list_prev_count,
    warnlog_list_prev_count_date_date,
    warnlog_view_system_log_tag_tag,
    zhengwudingding_pull_sync,
    zhengwudingding_regist_callback,
    zhengwudingding_sync_organization_callback,
};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/program/applications", get(applications))
        .route("/program/appstyle/current/style", get(current_style))
        .route("/program/datastructure/modules/all", get(modules_all))
        .route("/program/application/create", post(application_create))
        .route("/program/application/{id}", get(application_get_by_id))
        .route("/program/application/{id}", delete(application_delete))
        .route("/program/application/save/{id}", post(application_save))
        .route("/program/application/list", get(application_list))
        .route("/program/application/delete/{id}", delete(application_delete))
        .route("/program/application/delete/{id}", post(application_delete))
        .route("/program/agent/create", post(agent_create))
        .route("/program/agent/save/{id}", post(agent_save))
                .route("/program/collect/list", get(collect_list))
        .route("/program/collect/add", post(collect_add))
        .route("/program/collect/create", post(collect_create))
        .route("/program/collect/save/{id}", put(collect_save))
        .route("/program/collect/save/{id}", post(collect_save))
        .route("/program/collect/delete/{id}", delete(collect_delete))
        .route("/program/collect/delete/{id}", post(collect_delete))
        .route("/program/agent/flag/file", get(agent_flag_file))
        .route("/program/andfx/pull/sync", get(andfx_pull_sync))
        .route("/program/appstyle/current/update", post(appstyle_current_update))
        .route("/program/appstyle/image/application/top", get(appstyle_image_application_top))
        .route("/program/appstyle/image/application/top", put(u3_appstyle_image_application_top_put))
        .route("/program/appstyle/image/application/top/erase", delete(appstyle_image_application_top_erase))
        .route("/program/appstyle/image/application/top/erase", get(u3_appstyle_application_top_erase_get))
        .route("/program/appstyle/image/launch/logo", get(appstyle_image_launch_logo))
        .route("/program/appstyle/image/launch/logo", put(u3_appstyle_image_launch_logo_put))
        .route("/program/appstyle/image/launch/logo/erase", delete(appstyle_image_launch_logo_erase))
        .route("/program/appstyle/image/launch/logo/erase", get(crate::u2_appstyle_launch_logo_erase_get))
        .route("/program/appstyle/image/login/avatar", get(appstyle_image_login_avatar))
        .route("/program/appstyle/image/login/avatar", put(u3_appstyle_image_login_avatar_put))
        .route("/program/appstyle/image/login/avatar/erase", delete(appstyle_image_login_avatar_erase))
        .route("/program/appstyle/image/login/avatar/erase", get(crate::u2_appstyle_login_avatar_erase_get))
        .route("/program/appstyle/image/menu/logo/blur", get(appstyle_image_menu_logo_blur))
        .route("/program/appstyle/image/menu/logo/blur", put(u3_appstyle_image_menu_logo_blur_put))
        .route("/program/appstyle/image/menu/logo/blur/erase", delete(appstyle_image_menu_logo_blur_erase))
        .route("/program/appstyle/image/menu/logo/blur/erase", get(u3_appstyle_menu_logo_blur_erase_get))
        .route("/program/appstyle/image/menu/logo/focus", get(appstyle_image_menu_logo_focus))
        .route("/program/appstyle/image/menu/logo/focus", put(u3_appstyle_image_menu_logo_focus_put))
        .route("/program/appstyle/image/menu/logo/focus/erase", delete(appstyle_image_menu_logo_focus_erase))
        .route("/program/appstyle/image/menu/logo/focus/erase", get(u3_appstyle_menu_logo_focus_erase_get))
        .route("/program/appstyle/image/process/default", get(appstyle_image_process_default))
        .route("/program/appstyle/image/process/default", put(u3_appstyle_image_process_default_put))
        .route("/program/appstyle/image/process/default/erase", delete(appstyle_image_process_default_erase))
        .route("/program/appstyle/image/process/default/erase", get(u3_appstyle_process_default_erase_get))
        .route("/program/appstyle/image/setup/about/logo", get(appstyle_image_setup_about_logo))
        .route("/program/appstyle/image/setup/about/logo", put(u3_appstyle_image_setup_about_logo_put))
        .route("/program/appstyle/image/setup/about/logo/erase", delete(appstyle_image_setup_about_logo_erase))
        .route("/program/appstyle/image/setup/about/logo/erase", get(u3_appstyle_setup_about_logo_erase_get))
        .route("/program/appstyle/index/portal", get(appstyle_index_portal))
        .route("/program/bar/create/mass/from/count", post(bar_create_mass_from_count))
        .route("/program/bar/select1/field/field/value/value/count/count", get(bar_select1_field_field_value_value_count_count))
        .route("/program/bar/select2/count/count", get(bar_select2_count_count))
        .route("/program/bar/select3/field/field/value/value/count/count", get(bar_select3_field_field_value_value_count_count))
        .route("/program/bar/select4/field/field/value/value/count/count", get(bar_select4_field_field_value_value_count_count))
        .route("/program/captcha/list", get(captcha_list))

        .route("/program/center/applications", get(center_applications))
        .route("/program/center/version", get(center_version))

        .route("/program/code/list", get(code_list))
        .route("/program/code/list/paging/page/size/size", get(code_list_paging_page_size_size))
        .route("/program/collect/connect", get(collect_connect))
        .route("/program/collect/controllebbs", get(collect_controllebbs))
        .route("/program/collect/disconnect", get(collect_disconnect))
        .route("/program/collect/login", get(collect_login))
        .route("/program/collect/mobile/check/connect", get(collect_mobile_check_connect))
        .route("/program/collect/person", get(collect_person))
        .route("/program/collect/resetpassword", get(collect_resetpassword))
        .route("/program/collect/sync/area", get(collect_sync_area))
        .route("/program/collect/updateUnit", post(collect_updateUnit))
        .route("/program/collect/urlMapping", get(collect_urlMapping))
        .route("/program/collect/validate", get(collect_validate))
        .route("/program/collect/validate/codeanswer", get(collect_validate_codeanswer))
        .route("/program/collect/validate/codeanswer", put(collect_validate_codeanswer))
        .route("/program/collect/validate/direct", get(collect_validate_direct))
        .route("/program/collect/validate/direct", put(collect_validate_direct))
        .route("/program/collect/validate/password", get(collect_validate_password))
        .route("/program/collect/validate/password", put(collect_validate_password))
        .route("/program/command/execute", get(command_execute))
        .route("/program/command/execute", post(command_execute))
        .route("/program/command/list/node", get(command_list_node))
        .route("/program/config/centerserver", get(config_centerserver))
        .route("/program/config/centerserver", put(crate::u2_config_centerserver_put))
        .route("/program/config/change/password", get(config_change_password))
        .route("/program/config/collect", get(config_collect))
        .route("/program/config/license", get(config_license))
        .route("/program/config/list", get(config_list))
        .route("/program/config/list/application", get(config_list_application))
        .route("/program/config/list/dump/data", get(config_list_dump_data))
        .route("/program/config/list/dump/data/current/node", get(config_list_dump_data_current_node))
        .route("/program/config/list/entity", get(config_list_entity))
        .route("/program/config/open", get(config_open))
        .route("/program/config/open/run/time/config", get(config_open_run_time_config))
        .route("/program/config/person", get(config_person))
        .route("/program/config/person", put(crate::u2_config_person_put))
        .route("/program/config/portal", get(config_portal))
        .route("/program/config/proxy", get(config_proxy))
        .route("/program/config/save", post(config_save))
        .route("/program/config/ternary/management", get(config_ternary_management))
        .route("/program/config/token", get(config_token))
        .route("/program/config/token", put(crate::u2_config_token_put))
        .route("/program/datastructure/fileds/all", get(datastructure_fileds_all))
        .route("/program/datastructure/tables/all", get(datastructure_tables_all))

        .route("/program/deploy/server/o2", get(deploy_server_o2))
        .route("/program/deploy/server/o2", post(deploy_server_o2))
        .route("/program/deploy/server/resource", get(deploy_server_resource))

        .route("/program/designer/search", get(designer_search))
        .route("/program/designer/search", post(designer_search))
        .route("/program/dict/list", get(dict_list))

        .route("/program/dict/{dictFlag}/data", post(dict_dictFlag_data_post))
        .route("/program/dict/dictFlag/path/data/mockdeletetoget", delete(dict_dictFlag_path_data_mockdeletetoget))
        .route("/program/dict/dictFlag/path/data/mockputtopost", post(dict_dictFlag_path_data_mockputtopost))
        .route("/program/dingding/get/callback/aes", get(dingding_get_callback_aes))
        .route("/program/dingding/pull/sync", get(dingding_pull_sync))
        .route("/program/dingding/request/pull/sync", get(dingding_request_pull_sync))
        .route("/program/dingding/request/pull/sync", post(dingding_request_pull_sync))
        .route("/program/dingding/sync/organization/callback", get(dingding_sync_organization_callback))
        .route("/program/dingding/sync/organization/callback", post(dingding_sync_organization_callback))
        .route("/program/distribute/assemble/source/source", get(distribute_assemble_source_source))
        .route("/program/distribute/webserver/assemble/source/source", get(distribute_webserver_assemble_source_source))
        .route("/program/foo/create/mass/from/count", post(foo_create_mass_from_count))
        .route("/program/input/compare", post(input_compare))
        .route("/program/input/compare", put(input_compare))
        .route("/program/input/cover", post(input_cover))
        .route("/program/input/cover", put(input_cover))
        .route("/program/input/create", post(input_create))
        .route("/program/input/create", put(input_create))
        .route("/program/input/prepare/cover", post(input_prepare_cover))
        .route("/program/input/prepare/cover", put(input_prepare_cover))
        .route("/program/input/prepare/create", post(input_prepare_create))
        .route("/program/input/prepare/create", put(input_prepare_create))
        .route("/program/invoke/list/category", get(invoke_list_category))
        .route("/program/invoke/list/with/category/category", get(invoke_list_with_category_category))
        .route("/program/invoke/token", get(invoke_token))
        .route("/program/invoke/token", post(invoke_token))
        .route("/program/invoke/flag", get(invoke_flag))
        .route("/program/invoke/flag/execute", get(invoke_flag_execute))
        .route("/program/invoke/flag/file", get(invoke_flag_file))
        // plan002 U2 残余：invoke CRUD（o2server v9 原生路径）
        .route("/program/invoke", post(crate::u2_invoke_create))
        .route("/program/invoke", get(u3_invoke_list_all))
        .route("/program/invoke/{flag}", get(crate::u2_invoke_get).put(crate::u2_invoke_update).delete(crate::u2_invoke_delete))
        // ── invoke 斜杠路径家族（补齐 KNOWN_BACKEND_GAPS，查 x_program_invoke 074）──
        .route("/program/invoke/list", get(invoke_list))
        .route("/program/invoke/create", post(invoke_create))
        .route("/program/invoke/save/{id}", put(invoke_save))
        .route("/program/invoke/save/{id}", post(invoke_save))
        .route("/program/invoke/delete/{id}", delete(invoke_delete))
        .route("/program/invoke/delete/{id}", post(invoke_delete))
        .route("/program/jest/clear/cache/source", get(jest_clear_cache_source))
        .route("/program/jest/list", get(jest_list))
        .route("/program/jest/version", get(jest_version))
        .route("/program/market/cloud/unit/is/vip", get(market_cloud_unit_is_vip))
        .route("/program/market/install/offline", get(market_install_offline))
        .route("/program/market/install/offline", post(market_install_offline))
        .route("/program/market/list/category", get(market_list_category))
        .route("/program/market/list/install/log/paging/page/size/size", get(market_list_install_log_paging_page_size_size))
        .route("/program/market/list/paging/page/size/size", get(market_list_paging_page_size_size))
        .route("/program/market/list/paging/page/size/size/category/category", get(market_list_paging_page_size_size_category_category))
        .route("/program/market/list/top/three", get(market_list_top_three))
        .route("/program/market/flag", get(market_flag))
        .route("/program/market/flag/cover/pic", get(market_flag_cover_pic))
        .route("/program/market/flag/install/log", get(market_flag_install_log))
        .route("/program/market/flag/install/or/update", post(market_flag_install_or_update))
        .route("/program/market/flag/install/or/update", get(market_flag_install_or_update))
        .route("/program/market/flag/install/or/update", put(market_flag_install_or_update))
        .route("/program/market/flag/installed/version", get(market_flag_installed_version))
        .route("/program/market/flag/uninstall", get(market_flag_uninstall))
        .route("/program/module/compare/upload", post(module_compare_upload))
        .route("/program/module/compare/upload", put(u3_module_compare_upload_put))
        .route("/program/module/list", get(module_list))
        .route("/program/module/list", put(u3_module_list_put))
        .route("/program/module/list/category", get(module_list_category))
        .route("/program/module/output", post(module_output))
        .route("/program/module/output", put(u3_module_output_put))
        .route("/program/module/output/structure", post(module_output_structure))
        .route("/program/module/output/structure", get(u3_module_output_structure_latest))




        .route("/program/mpweixin/check", get(mpweixin_check))
        .route("/program/mpweixin/check", post(u3_mpweixin_check_post))
        .route("/program/mpweixin/media/add/forever", post(mpweixin_media_add_forever))
        .route("/program/mpweixin/menu/add", post(mpweixin_menu_add))
        .route("/program/mpweixin/menu/create/to/weixin", post(mpweixin_menu_create_to_weixin))
        .route("/program/mpweixin/menu/subscribe", get(mpweixin_menu_subscribe))
        .route("/program/mpweixin/message/template/send", get(mpweixin_message_template_send))
        .route("/program/mpweixin/message/template/send", post(u3_mpweixin_template_send_post))
        .route("/program/output/list", post(output_list))
        .route("/program/output/list", get(output_list))


        .route("/program/prompterrorlog/count/exceptionclass", get(prompterrorlog_count_exceptionclass))
        .route("/program/prompterrorlog/count/loggername", get(prompterrorlog_count_loggername))
        .route("/program/qiyeweixin/get/callback/aes", get(qiyeweixin_get_callback_aes))
        .route("/program/qiyeweixin/pull/sync", get(qiyeweixin_pull_sync))
        .route("/program/qiyeweixin/send/getprivateinfo/message", get(qiyeweixin_send_getprivateinfo_message))
        .route("/program/qiyeweixin/send/getprivateinfo/message", post(qiyeweixin_send_getprivateinfo_message))
        .route("/program/schedule/list/schedule", get(schedule_list_schedule))
        .route("/program/schedule/list/schedulelocal", get(schedule_list_schedulelocal))
        .route("/program/schedule/report", get(schedule_report))
        .route("/program/schedule/report", post(schedule_report))
        .route("/program/schedule/schedule/fire", get(schedule_schedule_fire))
        .route("/program/script/list", get(script_list))

        .route("/program/tokenthreshold/update", post(tokenthreshold_update))
        .route("/program/validation/meta", get(validation_meta))
        .route("/program/validation/scripting/benchmark", get(validation_scripting_benchmark))
        .route("/program/zhengwudingding/pull/sync", get(zhengwudingding_pull_sync))
        .route("/program/zhengwudingding/regist/callback", get(zhengwudingding_regist_callback))
        .route("/program/zhengwudingding/sync/organization/callback", get(zhengwudingding_sync_organization_callback))
        .route("/program/zhengwudingding/sync/organization/callback", post(zhengwudingding_sync_organization_callback))
        // 鈹€鈹€ plan002 U2 鏂板绔偣锛圝ava 瀵归綈缂哄彛锛夆攢鈹€
        .route("/program/storagemappings", get(storagemappings_list))
        .route("/program/adminlogin", delete(adminlogin_logout))
        .route("/program/authentication", get(authentication_who))
        .route("/program/cachedispatch", put(cachedispatch_dispatch))
        .route("/program/warnlog", post(warnlog_create))
        .route("/program/warnlog/{id}", get(warnlog_id))
        .route("/program/warnlog/list/{id}/next/{count}", get(warnlog_list_next_count))
        .route("/program/warnlog/list/{id}/next/{count}/date/{date}", get(warnlog_list_next_count_date_date))
        .route("/program/warnlog/list/{id}/prev/{count}", get(warnlog_list_prev_count))
        .route("/program/warnlog/list/{id}/prev/{count}/date/{date}", get(warnlog_list_prev_count_date_date))
        .route("/program/warnlog/view/system/log/tag/{tag}", get(warnlog_view_system_log_tag_tag))
        .route("/program/agent", get(agent_list_all))
        .route("/program/agent", post(agent_create))
        .route("/program/agent/{flag}", delete(agent_delete_flag).get(u3_agent_get_flag).put(u3_agent_update_flag))
        .route("/program/apppack/pack/info", get(apppack_info_list))
        .route("/program/apppack/pack/info/file/last", get(apppack_file_last))
        .route("/program/apppack/pack/info/file/download/{id}", get(apppack_file_download))
        .route("/program/apppack/pack/info/logo", get(apppack_logo_get))
        .route("/program/apppack/pack/info/android/repack", get(apppack_android_repack))
        .route("/program/apppack/pack/info/android/start", post(apppack_android_start))
        .route("/program/apppack/pack/info/file/publish", post(apppack_publish))
        .route("/program/apppack/server/connect", get(apppack_server_connect))
        .route("/program/apppackanony/pack/info/file/last", get(apppack_file_last))
        .route("/program/apppackanony/pack/info/file/download/{id}", get(apppack_file_download))
        .route("/program/dict", post(dict_create))
        .route("/program/dict/{dictFlag}/{path}/data", post(dict_data_save_put).put(dict_data_save_put).delete(dict_data_delete_path).get(dict_dictFlag_path_data))
        .route("/program/dict/{dictFlag}/data", get(dict_dictFlag_data))
        .route("/program/dict/{id}", delete(dict_delete_id).get(dict_id).put(u3_dict_update_id))
        .route("/program/script", post(script_create))
        .route("/program/script/{flag}", post(script_save_flag).put(script_update_id).delete(script_delete_id).get(script_flag))
        .route("/program/mpweixin/menu/list/weixin", get(mpweixin_menu_list_weixin))
        .route("/program/module/output/list/structure", get(module_output_list_structure))
        .route("/program/jest/center/list", get(jest_center_list))
        // 鈹€鈹€ U2 鏂规硶閾捐ˉ榻愶紙鍚屼竴璺緞琛?o2server 渚у姩璇嶏級鈹€鈹€
        .route("/program/center/regist/applications", get(center_regist_applications))
        .route("/program/center/regist/applications", put(center_regist_applications_update))
        .route("/program/agent/save/{id}", put(agent_save))
        .route("/program/application/save/{id}", put(application_save))
        .route("/program/appstyle/current/update", put(appstyle_current_update))
        .route("/program/appstyle/current/update", get(u3_appstyle_current_update_get))
        .route("/program/collect/updateUnit", put(collect_updateUnit))
        .route("/program/config/save", put(config_save))

        .route("/program/tokenthreshold/update", put(tokenthreshold_update))
        // ─── plan002 U2 终扫闭合（U3 批次）：参数化路由与动词补齐 ───
        .route("/program/agent/{flag}/disable", get(u3_agent_flag_disable))
        .route("/program/agent/{flag}/enable", get(u3_agent_flag_enable))
        .route("/program/agent/{flag}/execute", get(u3_agent_flag_execute))
        .route("/program/agent/{flag}/file", put(u3_agent_file_flag))
        .route("/program/appstyle", put(u3_appstyle_put))
        .route("/program/bar/create/mass/{from}/{count}", get(u3_bar_create_mass_from_count))
        .route("/program/foo/create/mass/{from}/{count}", get(u3_foo_create_mass_from_count))
        .route("/program/bar/select1/field/{field}/value/{value}/count/{count}", get(u3_bar_select1_field_value_count))
        .route("/program/bar/select2/count/{count}", get(u3_bar_select2_count))
        .route("/program/bar/select3/field/{field}/value/{value}/count/{count}", get(u3_bar_select3_field_value_count))
        .route("/program/bar/select4/field/{field}/value/{value}/count/{count}", get(u3_bar_select4_field_value_count))
        .route("/program/captcha/v2/create/width/{width}/height/{height}", post(captcha_v2_create_width_width_height_height))
        .route("/program/captcha/{id}/validate/answer/{answer}", get(captcha_id_validate_answer_answer))
        .route("/program/code/create/mobile/{mobile}", post(code_create_mobile_mobile))
        .route("/program/code/validate/mobile/{mobile}/answer/{answer}", get(code_validate_mobile_mobile_answer_answer))
        .route("/program/code/validate/mobile/{mobile}/answer/{answer}/cascade", get(code_validate_mobile_mobile_answer_answer_cascade))
        .route("/program/code/list/paging/{page}/size/{size}", post(code_list_paging_page_size_size))
        .route("/program/collect", get(collect_list))
        .route("/program/collect", post(collect_add))
        .route("/program/collect", put(u3_collect_update))
        .route("/program/collect/name/{name}/mobile/{mobile}/code/{code}", delete(u3_collect_delete_name_mobile_code))
        .route("/program/collect/code/mobile/{id}", get(collect_code_mobile_mobile))
        .route("/program/collect/controllermobile/name/{name}/mobile/{mobile}", get(u3_collect_controllermobile_get))
        .route("/program/collect/name/{name}/exist", get(collect_name_name_exist))
        .route("/program/collect/resetpassword", put(u3_collect_resetpassword_put))
        .route("/program/collect/urlMapping", put(u3_collect_urlmapping_put))
        .route("/program/config", get(u3_config_dump))
        .route("/program/config-open/get/disable/export/enable", get(config_open_get_disable_export_enable))
        .route("/program/config/change/password", post(u3_config_change_password_post))
        .route("/program/config/open", post(u3_config_open_post))
        .route("/program/config/open/run/time/config", post(u3_config_open_run_time_post))
        .route("/program/config/ternary/management", post(u3_config_ternary_management_post))
        .route("/program/config/collect", put(u3_config_collect_put))
        .route("/program/config/portal", put(u3_config_portal_put))
        .route("/program/config/proxy", put(u3_config_proxy_put))
        .route("/program/deploy/list/paging/{page}/size/{size}", post(deploy_list_paging_page_size_size))
        .route("/program/deploy/server/resource", post(u3_deploy_server_resource_post))
        .route("/program/deploy/web/resource/as/new/{asNew}", post(deploy_web_resource_as_new_asNew))
        .route("/program/dict/{dictFlag}/{path}/data/mockdeletetoget", get(dict_dictFlag_path_data_mockdeletetoget))
        .route("/program/dict/{dictFlag}/{path}/data/mockputtopost", post(dict_dictFlag_path_data_mockputtopost))
        .route("/program/dict/list/paging/{page}/size/{size}", post(dict_list_paging_page_size_size))
        .route("/program/dingding/sync/organization/register/callback/{enable}", get(dingding_sync_organization_register_callback_enable))
        .route("/program/distribute/assemble/source/{source}", get(u3_distribute_source_get))
        .route("/program/distribute/webserver/assemble/source/{source}", get(u3_distribute_webserver_source_get))
        .route("/program/invoke/{flag}/execute/get", get(invoke_flag_execute_get))
        .route("/program/invoke/{flag}/execute", post(u3_invoke_execute))
        .route("/program/invoke/{flag}/client/{client}/token/{token}/execute", post(u3_invoke_execute_with_token))
        .route("/program/invoke/{flag}/file", put(u3_invoke_file_put))
        .route("/program/invoke/list/with/category/{category}", get(u3_invoke_list_by_category))
        .route("/program/jest/clear/cache/{source}", get(u3_jest_clear_cache_source))
        .route("/program/market/{flag}", get(u3_market_get_flag))
        .route("/program/market/{flag}/cover/pic", get(u3_market_cover_pic_flag))
        .route("/program/market/{flag}/download", get(market_id_download))
        .route("/program/market/{flag}/install/log", get(u3_market_install_log_flag))
        .route("/program/market/{flag}/install/or/update", get(market_flag_install_or_update).put(market_flag_install_or_update))
        .route("/program/market/{flag}/installed/version", get(market_flag_installed_version))
        .route("/program/market/{flag}/uninstall", get(market_flag_uninstall))
        .route("/program/market/list/install/log/paging/{page}/size/{size}", post(u3_market_install_log_paging_post))
        .route("/program/market/list/paging/{page}/size/{size}", post(u3_market_list_paging_post))
        .route("/program/market/list/paging/{page}/size/{size}/category/{category}", get(u3_market_list_paging_category))
        .route("/program/module/output/{id}/file", get(module_output_flag_file))
        .route("/program/module/remove/structure/{id}", delete(module_remove_structure_id))
        .route("/program/module/write/{id}", put(module_write_flag))
        .route("/program/module/{id}/compare", get(module_id_compare))
        .route("/program/mpweixin/menu/update/{id}", post(mpweixin_menu_update_id))
        .route("/program/mpweixin/menu/delete/{id}", delete(mpweixin_menu_delete_id))
        .route("/program/mpweixin/menu/create/to/weixin", get(u3_mpweixin_menu_latest))
        .route("/program/output/{flag}/select/file", get(output_flag_select_file))
        .route("/program/output/{flag}/select", put(u3_output_select_put))
        .route("/program/prompterrorlog", post(u3_prompterrorlog_create))
        .route("/program/prompterrorlog/{id}", get(prompterrorlog_id))
        .route("/program/prompterrorlog/list/{id}/next/{count}", get(prompterrorlog_list_id_next_count))
        .route("/program/prompterrorlog/list/{id}/next/{count}/date/{date}", get(prompterrorlog_list_id_next_count_date_date))
        .route("/program/prompterrorlog/list/{id}/next/{count}/exceptionclass/{exceptionClass}", get(prompterrorlog_list_id_next_count_exceptionclass_exceptionClass))
        .route("/program/prompterrorlog/list/{id}/next/{count}/loggername/{loggerName}", get(prompterrorlog_list_id_next_count_loggername_loggerName))
        .route("/program/prompterrorlog/list/{id}/prev/{count}", get(prompterrorlog_list_id_prev_count))
        .route("/program/prompterrorlog/list/{id}/prev/{count}/date/{date}", get(prompterrorlog_list_id_prev_count_date_date))
        .route("/program/prompterrorlog/list/{id}/prev/{count}/exceptionclass/{exceptionClass}", get(prompterrorlog_list_id_prev_count_exceptionclass_exceptionClass))
        .route("/program/prompterrorlog/list/{id}/prev/{count}/loggername/{loggerName}", get(prompterrorlog_list_id_prev_count_loggername_loggerName))
        .route("/program/qiyeweixin", get(qiyeweixin_get_callback_aes))
        .route("/program/qiyeweixin", post(u3_qiyeweixin_create))
        .route("/program/qiyeweixin/request/pull/sync", post(u3_qiyeweixin_request_pull_sync_post))
        .route("/program/schedule/schedule/fire", post(u3_schedule_fire_post))
        .route("/program/schedule/list/schedulelog/application/{application}", get(schedule_list_schedulelog_application_application))
        .route("/program/script/list/paging/{page}/size/{size}", post(script_list_paging_page_size_size))
        .route("/program/script/name/{name}", post(u3_script_save_name))
        .route("/program/script/name/{name}/imported", get(u3_script_name_imported))
        .route("/program/unexpectederrorlog", post(u3_unexpectederrorlog_create))
        .route("/program/unexpectederrorlog/{id}", get(unexpectederrorlog_id))
        .route("/program/unexpectederrorlog/list/{id}/next/{count}", get(unexpectederrorlog_list_id_next_count))
        .route("/program/unexpectederrorlog/list/{id}/next/{count}/date/{date}", get(unexpectederrorlog_list_id_next_count_date_date))
        .route("/program/unexpectederrorlog/list/{id}/prev/{count}", get(unexpectederrorlog_list_id_prev_count))
        .route("/program/unexpectederrorlog/list/{id}/prev/{count}/date/{date}", get(unexpectederrorlog_list_id_prev_count_date_date))
        .route("/program/validation/timeout/{timeout}", get(validation_timeout_timeout))
        .route("/program/welink/pull/sync", get(u3_welink_pull_sync))
        .route("/program/welink/request/pull/sync", post(u3_welink_request_pull_sync_post))
        .route("/program/deploy/{id}", get(deploy_id))
.layer(Extension(pool))
}
