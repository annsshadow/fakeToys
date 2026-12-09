// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{delete, get, post, put},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    anonymous_document_filter_list_id_next_count,
    anonymous_document_filter_list_id_next_count_mockputtopost,
    anonymous_document_filter_list_page_size_size,
    anonymous_document_filter_list_page_size_size_mockputtopost, anonymous_document_id_view,
    anonymous_fileinfo_download_document_id, anonymous_fileinfo_download_document_id_stream,
    anonymous_fileinfo_list_document_documentId, anonymous_form_id, anonymous_form_v2_id,
    anonymous_form_v2_id_mobile, anonymous_form_v2_lookup_document_docId,
    anonymous_form_v2_lookup_document_docId_mobile,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data,
    anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data,
    anonymous_surface_appdict_list_appInfo_appInfoFlag, appconfig_u2_get, appconfig_u2_update,
    appinfo_alias_alias, appinfo_appId_icon_size_size, appinfo_erase_app_id,
    appinfo_erase_app_id_mockdeletetoget, appinfo_filter_list_id_next_count,
    appinfo_filter_list_id_next_count_mockputtopost, appinfo_filter_list_id_prev_count,
    appinfo_filter_list_id_prev_count_mockputtopost, appinfo_flag, appinfo_get_user_publish_appId,
    appinfo_id, appinfo_id_control, appinfo_id_mockdeletetoget, appinfo_list_all,
    appinfo_list_appType, appinfo_list_appType_manager, appinfo_list_has_document,
    appinfo_list_has_document_appType, appinfo_list_has_document_type_appType, appinfo_list_manage,
    appinfo_list_manage_type_appType, appinfo_list_user_publish,
    appinfo_list_user_publish_type_appType, appinfo_list_user_publish_with_process,
    appinfo_list_user_view, appinfo_list_user_view_all, appinfo_list_user_view_all_type_appType,
    appinfo_list_user_view_article_type_appType, appinfo_list_user_view_data,
    appinfo_list_user_view_data_type_appType, appinfo_u2_create, appinfo_u2_delete, application_id,
    categoryinfo_alias_alias, categoryinfo_bind_categoryId_view,
    categoryinfo_bind_categoryId_view_mockputtopost, categoryinfo_erase_category_id,
    categoryinfo_erase_category_id_mockdeletetoget, categoryinfo_ext_content_save_u3,
    categoryinfo_filter_list_id_next_count_app_appId,
    categoryinfo_filter_list_id_next_count_app_appId_mockputtopost,
    categoryinfo_filter_list_id_prev_count_app_appId,
    categoryinfo_filter_list_id_prev_count_app_appId_mockputtopost,
    categoryinfo_filter_list_page_size_size, categoryinfo_filter_list_page_size_size_mockputtopost,
    categoryinfo_flag, categoryinfo_id, categoryinfo_id_control,
    categoryinfo_id_execute_projection, categoryinfo_id_mockdeletetoget, categoryinfo_list_all,
    categoryinfo_list_manage_app_appId, categoryinfo_list_objects_u3,
    categoryinfo_list_publish_app_appId, categoryinfo_list_view_app_appId,
    categoryinfo_list_view_app_appId_all, categoryinfo_list_view_app_appId_data,
    categoryinfo_u2_create, categoryinfo_u2_delete, cms_control_dict_list, cms_control_form_list,
    cms_control_view_list, cms_control_xform_list, commend_id, commend_list_paging,
    commend_list_paging_page_size_size, comment_commend_u3, comment_id, comment_id_mockdeletetoget,
    comment_list_id_next_count, comment_list_id_next_count_mockputtopost,
    comment_list_id_prev_count, comment_list_id_prev_count_mockputtopost, comment_u2_create,
    comment_u2_delete, comment_u2_list_page_size_size, comment_uncommend_u3, correlation_create_u3,
    correlation_doc_docId, correlation_list_doc_docId, correlation_list_doc_docId_site_site,
    correlation_u2_doc_delete, correlation_update_u3, data_document_id,
    data_document_id_array_data, data_document_id_create, data_document_id_delete,
    data_document_id_mockdeletetoget, data_document_id_mockputtopost, data_document_id_path0,
    data_document_id_path0_create, data_document_id_path0_delete,
    data_document_id_path0_mockdeletetoget, data_document_id_path0_mockputtopost,
    data_document_id_path0_path1, data_document_id_path0_path1_create,
    data_document_id_path0_path1_delete, data_document_id_path0_path1_mockdeletetoget,
    data_document_id_path0_path1_mockputtopost, data_document_id_path0_path1_path2,
    data_document_id_path0_path1_path2_create, data_document_id_path0_path1_path2_delete,
    data_document_id_path0_path1_path2_mockdeletetoget,
    data_document_id_path0_path1_path2_mockputtopost, data_document_id_path0_path1_path2_path3,
    data_document_id_path0_path1_path2_path3_create,
    data_document_id_path0_path1_path2_path3_delete,
    data_document_id_path0_path1_path2_path3_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_mockputtopost,
    data_document_id_path0_path1_path2_path3_path4,
    data_document_id_path0_path1_path2_path3_path4_create,
    data_document_id_path0_path1_path2_path3_path4_delete,
    data_document_id_path0_path1_path2_path3_path4_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_mockputtopost,
    data_document_id_path0_path1_path2_path3_path4_path5,
    data_document_id_path0_path1_path2_path3_path4_path5_create,
    data_document_id_path0_path1_path2_path3_path4_path5_delete,
    data_document_id_path0_path1_path2_path3_path4_path5_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_path5_mockputtopost,
    data_document_id_path0_path1_path2_path3_path4_path5_path6,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_create,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_delete,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_mockputtopost,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_create,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_delete,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_mockdeletetoget,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_mockputtopost,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_update,
    data_document_id_path0_path1_path2_path3_path4_path5_path6_update,
    data_document_id_path0_path1_path2_path3_path4_path5_update,
    data_document_id_path0_path1_path2_path3_path4_update,
    data_document_id_path0_path1_path2_path3_update, data_document_id_path0_path1_path2_update,
    data_document_id_path0_path1_update, data_document_id_path0_update, data_document_id_update,
    dict_create, dict_delete, dict_save,
    document_achive_u3, document_batch_delete_mock_u3, document_batch_delete_u3,
    document_batch_modify_mock_u3, document_batch_modify_u3, document_batch_name_status_u3,
    document_batch_status_u3, document_cipher_filter_list_page_size_size,
    document_cipher_filter_list_page_size_size_mockputtopost,
    document_cipher_id_persist_view_record, document_cipher_permission_read_u3,
    document_cipher_publish_workflow_mock_u3, document_cipher_publish_workflow_u3,
    document_control_u3, document_draft_next_u3, document_filter_next_u3,
    document_filter_paging_manager_u3, document_filter_paging_u3, document_filter_prev_u3,
    document_id_view_count, document_list_document_data_u3, document_notify_u3,
    document_permission_read_u3, document_persons_u3, document_publish_content_mock_u3,
    document_publish_content_u3, document_publish_html_u3, document_search,
    document_u2_category_change, document_u2_commend, document_u2_create, document_u2_delete,
    document_u2_document_data, document_u2_fields, document_u2_filter_count, document_u2_get,
    document_u2_list_document, document_u2_list_mine, document_u2_publish, document_u2_publish_cancel,
    document_u2_publish_cancel_review, document_u2_publish_review, document_u2_review_audit,
    document_u2_top, document_u2_un_top, document_u2_uncommend, document_u2_update,
    export_app_info_app_info_flag,
    file_copy_u3, file_delete_u3, file_download_with_app_u3, file_flag,
    file_flag_appInfo_appInfoFlag_content, file_flag_mockdeletetoget, file_id, file_id_content,
    file_id_download, file_id_upload, file_list_appInfo_appInfoFlag, file_list_id_next_count,
    file_list_id_prev_count, file_u2_create, file_u2_update, file_update_u3,
    fileinfo_batch_download_doc_docId_site_site, fileinfo_binary_base64_u3,
    fileinfo_download_document_id, fileinfo_download_document_id_stream,
    fileinfo_download_transfer_flag_flag, fileinfo_edit_id_doc_docId,
    fileinfo_edit_id_doc_docId_mockputtopost, fileinfo_id,
    fileinfo_id_doc_docId_change_seqnumber_seqNumber, fileinfo_id_document_documentId,
    fileinfo_id_mockdeletetoget, fileinfo_id_online_info, fileinfo_id_preview_pdf,
    fileinfo_list_all, fileinfo_list_document_documentId, fileinfo_u2_copy_to_doc,
    fileinfo_u2_delete, fileinfo_u2_filter, fileinfo_u2_replace_to_doc,
    fileinfo_update_document_docId_attachment_id,
    fileinfo_update_document_docId_attachment_id_callback_callback, fileinfo_update_id_content,
    fileinfo_upload_doc_docId_save_as_flag, fileinfo_upload_document_docId,
    fileinfo_upload_document_docId_callback_callback, fileinfo_upload_with_url_u3, form_create,
    form_delete, form_filter_list_id_next_count_app_appId,
    form_filter_list_id_next_count_app_appId_mockputtopost,
    form_filter_list_id_prev_count_app_appId,
    form_filter_list_id_prev_count_app_appId_mockputtopost, form_get_with_appinfo_u3, form_id,
    form_id_mockdeletetoget, form_id_mockputtopost, form_list_all, form_list_app_appId,
    form_list_formfield_appInfo_appId, form_list_id_formfield, form_save, form_u2_create,
    form_u2_delete, form_u2_update, form_v2_id, form_v2_id_mobile, form_v2_lookup_document_docId,
    form_v2_lookup_document_docId_mobile, formversion_id, formversion_list_form_formId,
    get_control_config, image_encode_base64, image_encode_base64_size_size,
    image_resize_id_id_width_width_height_height, import_app_info_app_info_flag, input_compare,
    input_compare_mockputtopost, input_cover, input_cover_mockputtopost, input_create,
    input_create_mockputtopost, input_prepare_cover, input_prepare_cover_mockputtopost,
    input_prepare_create, input_prepare_create_mockputtopost, list_control_sections,
    log_id, log_list,
    log_list_app_appId, log_list_category_categoryId, log_list_document_documentId,
    log_list_level_operationLevel, output_appInfoFlag_select,
    output_appInfoFlag_select_mockputtopost, output_list, permission_appInfo_id_manageable,
    permission_appInfo_id_managers, permission_appInfo_id_publishers,
    permission_appInfo_id_viewers, permission_categoryInfo_id_manageable,
    permission_category_id_managers, permission_category_id_publishers,
    permission_category_id_viewers, permission_management_refresh_all,
    permission_management_refresh_category_categoryId, permission_save_manager_app_u3,
    permission_save_manager_category_u3, permission_save_publisher_app_u3,
    permission_save_publisher_category_u3, permission_save_viewer_app_u3,
    permission_save_viewer_category_u3, permission_u2_app_info, permission_u2_category_info,
    queryview_flag_definition, queryview_search, review_v2_search_u3, script_id, script_id_mockdeletetoget,
    script_id_mockputtopost, script_list_app_appId_name_name, script_list_app_flag,
    script_list_id_next_count, script_list_id_prev_count, script_list_paging_page_size_size,
    script_load_u3, script_post_nested_u3, script_u2_create, script_u2_delete,
    script_u2_list_manager, script_u2_update, script_uniqueName_app_flag_imported,
    scriptversion_id, scriptversion_list_script_scriptId,
    searchfilter_list_archive_filter_category_categoryId,
    searchfilter_list_draft_filter_category_categoryId,
    searchfilter_list_publish_filter_category_categoryId,
    surface_appdict_appDictFlag_appInfo_appInfoFlag,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_delete,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_post,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_put,
    surface_appdict_appDictFlag_appInfo_appInfoFlag_update,
    surface_appdict_list_appInfo_appInfoFlag, templateform_create, templateform_delete,
    templateform_id, templateform_id_mockdeletetoget, templateform_list,
    templateform_list_category, templateform_list_category_mockputtopost, templateform_save,
    templateform_u2_create, templateform_u2_delete, update_control_config, uuid_random,
    view_create, view_delete, view_id, view_id_mockdeletetoget, view_id_mockputtopost,
    view_list_all, view_list_app_appId, view_list_category_categoryId, view_list_form_formId,
    view_save, view_u2_create, view_u2_delete, view_u2_update, view_viewdata_list_id_next_count,
    viewcategory_id, viewcategory_id_mockdeletetoget, viewcategory_list_all,
    viewcategory_list_category_categoryId, viewcategory_list_view_viewId, viewcategory_u2_create,
    viewcategory_u2_delete, viewfieldconfig_id, viewfieldconfig_id_mockdeletetoget,
    viewfieldconfig_id_mockputtopost, viewfieldconfig_list_all, viewfieldconfig_list_view_viewId,
    viewfieldconfig_u2_create, viewfieldconfig_u2_delete, viewfieldconfig_u2_update,
    viewrecord_by_person_u3, viewrecord_document_docId_filter_list_id_next_count,
    viewrecord_document_docId_has_view, viewrecord_list_install_log_paging_page_size_size,
    viewrecord_unread_u3, xform_create, xform_delete, xform_save,
};
use crate::queryview_u4::{
    queryview_bundle, queryview_bundle_latest, queryview_bundle_v2, queryview_execute,
    queryview_execute_body, queryview_execute_v2, queryview_execute_v2_body, queryview_excel,
    queryview_flag_list, queryview_import_model_list, queryview_list,
    queryview_list_by_query_flag, queryview_stat, queryview_statement, queryview_table_list,
    queryview_table_row, queryview_view_detail, queryview_view_list_by_query,
    queryview_view_list_paging,
};

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    // ── Rust 自有扩展端点（非 o2server 口径，保留作向后兼容）：
    //   /cms_assemble_control/get|update/control/config、/list/control/sections（控制面配置）
    //   /commend/list/paging/{docId}（按文档查 commend）、/queryview/*、/application/{id}、
    //   /cms_assemble_control/document/search、GET /fileinfo/{id}、/appinfo/flag、
    //   /categoryinfo/flag、/file/flag、GET /correlation/doc/{docId}
    Router::new()
        .route("/cms_assemble_control/get/control/config", get(get_control_config))
        .route("/cms_assemble_control/list/control/sections", get(list_control_sections))
        .route("/cms_assemble_control/update/control/config", get(update_control_config))
        .route("/document/{id}/view/count", get(document_id_view_count))
        .route("/commend/list/paging/{docId}", get(commend_list_paging))
        .route("/queryview/flag/{view_flag}/definition/{query_flag}", get(queryview_flag_definition))
        .route("/queryview/search", post(queryview_search))
        // ── queryview 运行时端点（u4，归属门禁见 queryview_u4.rs）：补齐前端 queryViewApi ──
        .route("/queryview/list", get(queryview_list))
        .route("/queryview/list/{query_flag}", get(queryview_list_by_query_flag))
        .route("/queryview/view/list/query/{query_flag}", get(queryview_view_list_by_query))
        .route("/queryview/view/list/paging/{page}/{size}", post(queryview_view_list_paging))
        .route("/queryview/view/{id}", get(queryview_view_detail))
        .route("/queryview/flag/{view_flag}", get(queryview_flag_list))
        .route("/queryview/execute/{view}/{id}", get(queryview_execute))
        .route("/queryview/execute/v2/{view}/{id}/{page}/{size}", get(queryview_execute_v2))
        .route("/queryview/execute/{view}", post(queryview_execute_body))
        .route("/queryview/execute/v2/{view}", post(queryview_execute_v2_body))
        .route("/queryview/bundle/{view}/{id}", get(queryview_bundle))
        .route("/queryview/bundle/{view}", get(queryview_bundle_latest))
        .route("/queryview/bundle/v2/{view}", post(queryview_bundle_v2))
        .route("/queryview/excel/{view}", get(queryview_excel))
        .route("/queryview/stat", post(queryview_stat))
        .route("/queryview/statement", post(queryview_statement))
        .route("/queryview/table/list/paging/{page}/{size}", post(queryview_table_list))
        .route("/queryview/table/row/{flag}/{row_id}", get(queryview_table_row))
        .route("/queryview/importmodel/list/{query}/{flag}", post(queryview_import_model_list))
        .route("/application/{id}", get(application_id))
        .route("/cms_assemble_control/document/search", get(document_search))
        .route("/anonymous/document/{id}/view", get(anonymous_document_id_view))
        // ── cms/assemble/control/* 斜杠路径家族（前端 o2server 口径补齐，查真实表）──
        .route("/cms/assemble/control/dict/list", get(cms_control_dict_list))
        .route("/cms/assemble/control/form/list", get(cms_control_form_list))
        .route("/cms/assemble/control/view/list", get(cms_control_view_list))
        .route("/cms/assemble/control/xform/list", get(cms_control_xform_list))
        // ── dict/form/view/xform 家族 CRUD（通用参数化写，shared::crud 白名单）──
        .route(
            "/cms/assemble/control/dict/create",
            post(dict_create),
        )
        .route("/cms/assemble/control/dict/save/{id}", put(dict_save))
        .route("/cms/assemble/control/dict/save/{id}", post(dict_save))
        .route("/cms/assemble/control/dict/delete/{id}", delete(dict_delete))
        .route("/cms/assemble/control/dict/delete/{id}", post(dict_delete))
        .route(
            "/cms/assemble/control/form/create",
            post(form_create),
        )
        .route("/cms/assemble/control/form/save/{id}", put(form_save))
        .route("/cms/assemble/control/form/save/{id}", post(form_save))
        .route("/cms/assemble/control/form/delete/{id}", delete(form_delete))
        .route("/cms/assemble/control/form/delete/{id}", post(form_delete))
        .route(
            "/cms/assemble/control/view/create",
            post(view_create),
        )
        .route("/cms/assemble/control/view/save/{id}", put(view_save))
        .route("/cms/assemble/control/view/save/{id}", post(view_save))
        .route("/cms/assemble/control/view/delete/{id}", delete(view_delete))
        .route("/cms/assemble/control/view/delete/{id}", post(view_delete))
        .route(
            "/cms/assemble/control/xform/create",
            post(xform_create),
        )
        .route(
            "/cms/assemble/control/xform/save/{id}",
            put(xform_save),
        )
        .route(
            "/cms/assemble/control/xform/save/{id}",
            post(xform_save),
        )
        .route(
            "/cms/assemble/control/xform/delete/{id}",
            delete(xform_delete),
        )
        .route(
            "/cms/assemble/control/xform/delete/{id}",
            post(xform_delete),
        )
        // ── data/document 家族（o2server DataAction 对齐：{path0}..{path7} 通配 + 全动词）──
        .route("/data/document/{id}", get(data_document_id))
        .route("/data/document/{id}", put(data_document_id_update))
        .route("/data/document/{id}", post(data_document_id_create))
        .route("/data/document/{id}", delete(data_document_id_delete))
        .route("/data/document/{id}/array/data", post(data_document_id_array_data))
        .route("/data/document/{id}/mockdeletetoget", get(data_document_id_mockdeletetoget))
        .route("/data/document/{id}/mockputtopost", post(data_document_id_mockputtopost))
        .route("/data/document/{id}/{path0}", get(data_document_id_path0))
        .route("/data/document/{id}/{path0}", put(data_document_id_path0_update))
        .route("/data/document/{id}/{path0}", post(data_document_id_path0_create))
        .route("/data/document/{id}/{path0}", delete(data_document_id_path0_delete))
        .route("/data/document/{id}/{path0}/mockdeletetoget", get(data_document_id_path0_mockdeletetoget))
        .route("/data/document/{id}/{path0}/mockputtopost", post(data_document_id_path0_mockputtopost))
        .route("/data/document/{id}/{path0}/{path1}", get(data_document_id_path0_path1))
        .route("/data/document/{id}/{path0}/{path1}", put(data_document_id_path0_path1_update))
        .route("/data/document/{id}/{path0}/{path1}", post(data_document_id_path0_path1_create))
        .route("/data/document/{id}/{path0}/{path1}", delete(data_document_id_path0_path1_delete))
        .route("/data/document/{id}/{path0}/{path1}/mockdeletetoget", get(data_document_id_path0_path1_mockdeletetoget))
        .route("/data/document/{id}/{path0}/{path1}/mockputtopost", post(data_document_id_path0_path1_mockputtopost))
        .route("/data/document/{id}/{path0}/{path1}/{path2}", get(data_document_id_path0_path1_path2))
        .route("/data/document/{id}/{path0}/{path1}/{path2}", put(data_document_id_path0_path1_path2_update))
        .route("/data/document/{id}/{path0}/{path1}/{path2}", post(data_document_id_path0_path1_path2_create))
        .route("/data/document/{id}/{path0}/{path1}/{path2}", delete(data_document_id_path0_path1_path2_delete))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/mockdeletetoget", get(data_document_id_path0_path1_path2_mockdeletetoget))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/mockputtopost", post(data_document_id_path0_path1_path2_mockputtopost))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}", get(data_document_id_path0_path1_path2_path3))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}", put(data_document_id_path0_path1_path2_path3_update))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}", post(data_document_id_path0_path1_path2_path3_create))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}", delete(data_document_id_path0_path1_path2_path3_delete))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/mockdeletetoget", get(data_document_id_path0_path1_path2_path3_mockdeletetoget))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/mockputtopost", post(data_document_id_path0_path1_path2_path3_mockputtopost))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}", get(data_document_id_path0_path1_path2_path3_path4))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}", put(data_document_id_path0_path1_path2_path3_path4_update))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}", post(data_document_id_path0_path1_path2_path3_path4_create))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}", delete(data_document_id_path0_path1_path2_path3_path4_delete))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/mockdeletetoget", get(data_document_id_path0_path1_path2_path3_path4_mockdeletetoget))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/mockputtopost", post(data_document_id_path0_path1_path2_path3_path4_mockputtopost))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}", get(data_document_id_path0_path1_path2_path3_path4_path5))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}", put(data_document_id_path0_path1_path2_path3_path4_path5_update))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}", post(data_document_id_path0_path1_path2_path3_path4_path5_create))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}", delete(data_document_id_path0_path1_path2_path3_path4_path5_delete))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/mockdeletetoget", get(data_document_id_path0_path1_path2_path3_path4_path5_mockdeletetoget))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/mockputtopost", post(data_document_id_path0_path1_path2_path3_path4_path5_mockputtopost))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}", get(data_document_id_path0_path1_path2_path3_path4_path5_path6))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}", put(data_document_id_path0_path1_path2_path3_path4_path5_path6_update))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}", post(data_document_id_path0_path1_path2_path3_path4_path5_path6_create))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}", delete(data_document_id_path0_path1_path2_path3_path4_path5_path6_delete))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/mockdeletetoget", get(data_document_id_path0_path1_path2_path3_path4_path5_path6_mockdeletetoget))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/mockputtopost", post(data_document_id_path0_path1_path2_path3_path4_path5_path6_mockputtopost))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}", get(data_document_id_path0_path1_path2_path3_path4_path5_path6_path7))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}", put(data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_update))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}", post(data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_create))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}", delete(data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_delete))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/mockdeletetoget", get(data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_mockdeletetoget))
        .route("/data/document/{id}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/mockputtopost", post(data_document_id_path0_path1_path2_path3_path4_path5_path6_path7_mockputtopost))
        .route("/anonymous/fileinfo/download/document/{id}", get(anonymous_fileinfo_download_document_id))
        .route("/fileinfo/download/document/{id}", get(fileinfo_download_document_id))
        .route("/fileinfo/upload/document/{id}", post(fileinfo_upload_document_docId))
        .route("/fileinfo/{id}", get(fileinfo_id))
        .route("/fileinfo/{id}/document/{docId}", get(fileinfo_id_document_documentId))
        .route("/fileinfo/{id}/mockdeletetoget", get(fileinfo_id_mockdeletetoget))
                // ── anonymous/surface/appdict（o2server AppDictAnonymousAction 对齐）──
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data))
        .route("/anonymous/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/data", get(anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data))
                // ── surface/appdict（o2server AppDictAction 对齐：段序修正 + 全动词）──
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}", get(surface_appdict_appDictFlag_appInfo_appInfoFlag))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_update))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/mockputtopost", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_update))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/data/mockputtopost", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/data/mockputtopost", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/data/mockputtopost", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/data/mockputtopost", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/data/mockputtopost", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/data", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/data", put(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_put))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/data", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_post))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/data", delete(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/data/mockdeletetoget", get(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_delete))
        .route("/surface/appdict/{appDictFlag}/appInfo/{appInfoFlag}/{path0}/{path1}/{path2}/{path3}/{path4}/{path5}/{path6}/{path7}/data/mockputtopost", post(surface_appdict_appDictFlag_appInfo_appInfoFlag_path0_path1_path2_path3_path4_path5_path6_path7_data_put))
        .route("/appinfo/list/all", get(appinfo_list_all))
        .route("/appinfo/list/has/document/type/{appType}", get(appinfo_list_has_document_type_appType))
        .route("/appinfo/list/manage", get(appinfo_list_manage))
        .route("/appinfo/list/manage/type/{appType}", get(appinfo_list_manage_type_appType))
        .route("/appinfo/list/user/publish", get(appinfo_list_user_publish))
        .route("/appinfo/list/user/publish/type/{appType}", get(appinfo_list_user_publish_type_appType))
        .route("/appinfo/list/user/publish/with/process", get(appinfo_list_user_publish_with_process))
        .route("/appinfo/list/user/view", get(appinfo_list_user_view))
        .route("/appinfo/list/user/view/all", get(appinfo_list_user_view_all))
        .route("/appinfo/list/user/view/all/type/{appType}", get(appinfo_list_user_view_all_type_appType))
        .route("/appinfo/list/user/view/article/type/{appType}", get(appinfo_list_user_view_article_type_appType))
        .route("/appinfo/list/user/view/data", get(appinfo_list_user_view_data))
        .route("/appinfo/list/user/view/data/type/{appType}", get(appinfo_list_user_view_data_type_appType))
        .route("/appinfo/flag", get(appinfo_flag))
        .route("/appinfo/{id}", get(appinfo_id))
        .route("/categoryinfo/filter/list/{id}/next/{count}/app/{appId}", put(categoryinfo_filter_list_id_next_count_app_appId))
        .route("/categoryinfo/filter/list/{id}/next/{count}/app/{appId}/mockputtopost", post(categoryinfo_filter_list_id_next_count_app_appId_mockputtopost))
        .route("/categoryinfo/filter/list/{id}/prev/{count}/app/{appId}", put(categoryinfo_filter_list_id_prev_count_app_appId))
        .route("/categoryinfo/filter/list/{id}/prev/{count}/app/{appId}/mockputtopost", post(categoryinfo_filter_list_id_prev_count_app_appId_mockputtopost))
        .route("/categoryinfo/list/all", get(categoryinfo_list_all))
        .route("/categoryinfo/list/manage/app/{appId}", get(categoryinfo_list_manage_app_appId))
        .route("/categoryinfo/list/publish/app/{appId}", get(categoryinfo_list_publish_app_appId))
        .route("/categoryinfo/list/view/app/{appId}", get(categoryinfo_list_view_app_appId))
        .route("/categoryinfo/list/view/app/{appId}/all", get(categoryinfo_list_view_app_appId_all))
        .route("/categoryinfo/list/view/app/{appId}/data", get(categoryinfo_list_view_app_appId_data))
        .route("/categoryinfo/flag", get(categoryinfo_flag))
        .route("/categoryinfo/{id}", get(categoryinfo_id))
        .route("/commend/list/paging/{page}/size/{size}", post(commend_list_paging_page_size_size))
        .route("/commend/{id}", get(commend_id))
        .route("/comment/{id}", get(comment_id))
        .route("/correlation/doc/{docId}", get(correlation_doc_docId).post(correlation_create_u3))
        .route("/correlation/list/doc/{docId}", get(correlation_list_doc_docId))
        .route("/correlation/list/doc/{docId}/site/{site}", get(correlation_list_doc_docId_site_site))
        .route("/file/list/appInfo/{appInfoFlag}", get(file_list_appInfo_appInfoFlag))
        .route("/file/flag", get(file_flag))
        .route("/file/{id}", get(file_id))
        .route("/fileinfo/list/all", get(fileinfo_list_all))
        .route("/fileinfo/list/document/{documentId}", get(fileinfo_list_document_documentId))
        .route("/form/list/all", get(form_list_all))
        .route("/form/list/app/{appId}", get(form_list_app_appId))
        .route("/form/list/formfield/appInfo/{appId}", get(form_list_formfield_appInfo_appId))
        .route("/form/list/{id}/formfield", get(form_list_id_formfield))
        .route("/form/{id}", get(form_id))
        .route("/form/v2/{id}", get(form_v2_id))
        .route("/log/list", get(log_list))
        .route("/log/list/app/{appId}", get(log_list_app_appId))
        .route("/log/list/category/{categoryId}", get(log_list_category_categoryId))
        .route("/log/list/document/{documentId}", get(log_list_document_documentId))
        .route("/log/list/level/{operationLevel}", get(log_list_level_operationLevel))
        .route("/log/{id}", get(log_id))
        .route("/output/list", get(output_list))
        .route("/permission/appInfo/{id}/manageable", get(permission_appInfo_id_manageable))
        .route("/permission/appInfo/{id}/managers", get(permission_appInfo_id_managers))
        .route("/permission/appInfo/{id}/publishers", get(permission_appInfo_id_publishers))
        .route("/permission/appInfo/{id}/viewers", get(permission_appInfo_id_viewers))
        .route("/permission/category/{id}/managers", get(permission_category_id_managers))
        .route("/permission/category/{id}/publishers", get(permission_category_id_publishers))
        .route("/permission/category/{id}/viewers", get(permission_category_id_viewers))
        .route("/permission/categoryInfo/{id}/manageable", get(permission_categoryInfo_id_manageable))
        .route("/permission/management/refresh/all", get(permission_management_refresh_all))
        .route("/script/list/app/{appId}/name/{name}", get(script_list_app_appId_name_name))
        .route("/script/list/app/{flag}", get(script_list_app_flag))
        .route("/script/list/paging/{page}/size/{size}", post(script_list_paging_page_size_size))
        .route("/script/{id}", get(script_id))
        .route("/searchfilter/list/archive/filter/category/{categoryId}", get(searchfilter_list_archive_filter_category_categoryId))
        .route("/searchfilter/list/draft/filter/category/{categoryId}", get(searchfilter_list_draft_filter_category_categoryId))
        .route("/searchfilter/list/publish/filter/category/{categoryId}", get(searchfilter_list_publish_filter_category_categoryId))
        .route("/anonymous/surface/appdict/list/appInfo/{appInfoFlag}", get(anonymous_surface_appdict_list_appInfo_appInfoFlag))
        .route("/surface/appdict/list/appInfo/{appInfoFlag}", get(surface_appdict_list_appInfo_appInfoFlag))
        .route("/templateform/list", get(templateform_list))
        .route("/templateform/list/category", get(templateform_list_category))
        .route("/templateform/list/category/mockputtopost", post(templateform_list_category_mockputtopost))
        .route("/templateform/create", post(templateform_create))
        .route("/templateform/save/{id}", put(templateform_save))
        .route("/templateform/save/{id}", post(templateform_save))
        .route("/templateform/delete/{id}", delete(templateform_delete))
        .route("/templateform/delete/{id}", post(templateform_delete))
        .route("/uuid/random", get(uuid_random))
        .route("/view/list/all", get(view_list_all))
        .route("/view/list/app/{appId}", get(view_list_app_appId))
        .route("/view/list/category/{categoryId}", get(view_list_category_categoryId))
        .route("/view/list/form/{formId}", get(view_list_form_formId))
        .route("/view/{id}", get(view_id))
        .route("/viewcategory/list/all", get(viewcategory_list_all))
        .route("/viewcategory/list/category/{categoryId}", get(viewcategory_list_category_categoryId))
        .route("/viewcategory/list/view/{viewId}", get(viewcategory_list_view_viewId))
        .route("/viewcategory/{id}", get(viewcategory_id))
        .route("/viewfieldconfig/list/all", get(viewfieldconfig_list_all))
        .route("/viewfieldconfig/list/view/{viewId}", get(viewfieldconfig_list_view_viewId))
        .route("/viewfieldconfig/{id}", get(viewfieldconfig_id))
        .route("/viewrecord/list/install/log/paging/{page}/size/{size}", post(viewrecord_list_install_log_paging_page_size_size))
        .route("/image/encode/base64", post(image_encode_base64))
        .route("/image/encode/base64/size/{size}", post(image_encode_base64_size_size))
        .route("/image/resize/id/{id}/width/{width}/height/{height}", post(image_resize_id_id_width_width_height_height))
        .route("/input/compare", put(input_compare))
        .route("/input/compare/mockputtopost", post(input_compare_mockputtopost))
        .route("/input/cover", put(input_cover))
        .route("/input/cover/mockputtopost", post(input_cover_mockputtopost))
        .route("/input/create", put(input_create))
        .route("/input/create/mockputtopost", post(input_create_mockputtopost))
        .route("/input/prepare/cover", put(input_prepare_cover))
        .route("/input/prepare/cover/mockputtopost", post(input_prepare_cover_mockputtopost))
        .route("/input/prepare/create", put(input_prepare_create))
        .route("/input/prepare/create/mockputtopost", post(input_prepare_create_mockputtopost))
        .route("/cms_assemble_control/update/control/config", put(update_control_config))
        // ── plan002 U2: o2server 对齐缺口端点 ──
        .route("/document/{id}", get(document_u2_get))
        .route("/document/{id}", delete(document_u2_delete))
        .route("/document", post(document_u2_create))
        .route("/document/{id}/update", post(document_u2_update))
        .route("/document/publish/{id}", put(document_u2_publish))
        .route(
            "/document/publish/{id}/review",
            put(document_u2_publish_review),
        )
        .route(
            "/document/publish/{id}/cancel/review",
            put(document_u2_publish_cancel_review),
        )
        .route("/document/publish/{id}/mockputtopost", post(document_u2_publish))
        .route("/document/publish/{id}/cancel", put(document_u2_publish_cancel))
        .route("/document/publish/{id}/cancel/mockputtopost", post(document_u2_publish_cancel))
        .route("/document/{id}/review/audit", get(document_u2_review_audit))
        .route("/document/{id}/commend", get(document_u2_commend))
        .route("/document/{id}/uncommend", get(document_u2_uncommend))
        .route("/document/{id}/top", get(document_u2_top))
        .route("/document/{id}/unTop", get(document_u2_un_top))
        .route("/document/category/change", put(document_u2_category_change))
        .route("/document/category/change/mockputtopost", post(document_u2_category_change))
        .route("/document/{id}/document/data", get(document_u2_document_data))
        .route("/document/list/document", post(document_u2_list_document))
        .route("/document/list/mine", get(document_u2_list_mine))
        .route("/document/document/fields", get(document_u2_fields))
        .route("/document/filter/count", put(document_u2_filter_count))
        .route("/document/filter/count/mockputtopost", post(document_u2_filter_count))
        .route("/comment", post(comment_u2_create))
        .route("/comment/{id}", delete(comment_u2_delete))
        .route("/comment/list/{page}/size/{size}", put(comment_u2_list_page_size_size))
        .route("/comment/list/{page}/size/{size}/mockputtopost", post(comment_u2_list_page_size_size))
        .route("/correlation/doc/{docId}/delete", post(correlation_u2_doc_delete))
        .route("/file", post(file_u2_create))
        .route("/file/{id}/mockputtopost", post(file_u2_update))
        .route("/fileinfo/{id}", delete(fileinfo_u2_delete))
        .route("/fileinfo/list/filter", post(fileinfo_u2_filter))
        .route("/fileinfo/copy/to/doc/{docId}", post(fileinfo_u2_copy_to_doc))
        .route("/fileinfo/replace/to/doc/{docId}", post(fileinfo_u2_replace_to_doc))
        .route("/form", post(form_u2_create))
        .route("/form/submit", post(crate::form_submit))
        .route("/form/{id}", put(form_u2_update))
        .route("/form/{id}", delete(form_u2_delete))
        .route("/script", post(script_u2_create))
        .route("/script/{id}", put(script_u2_update))
        .route("/script/{id}", delete(script_u2_delete))
        .route("/script/list/manager", post(script_u2_list_manager))
        .route("/templateform", post(templateform_u2_create))
        .route("/templateform/{id}", delete(templateform_u2_delete))
        .route("/view", post(view_u2_create))
        .route("/view/{id}", put(view_u2_update))
        .route("/view/{id}", delete(view_u2_delete))
        .route("/viewcategory", post(viewcategory_u2_create))
        .route("/viewcategory/{id}", delete(viewcategory_u2_delete))
        .route("/viewfieldconfig", post(viewfieldconfig_u2_create))
        .route("/viewfieldconfig/{id}", put(viewfieldconfig_u2_update))
        .route("/viewfieldconfig/{id}", delete(viewfieldconfig_u2_delete))
        .route("/appinfo", post(appinfo_u2_create))
        .route("/appinfo/{id}", delete(appinfo_u2_delete))
        .route("/categoryinfo", post(categoryinfo_u2_create))
        .route("/categoryinfo/{id}", delete(categoryinfo_u2_delete))
        .route("/appinfo/{id}/permission", post(permission_u2_app_info))
        .route("/categoryinfo/{id}/permission", post(permission_u2_category_info))
        .route("/appconfig/{appId}", post(appconfig_u2_update))
        .route("/appconfig/{appId}", get(appconfig_u2_get))
        // ── plan002 U2 收尾重试批次（U3）：o2server canonical 对齐缺口 ──
        .route("/appinfo/erase/app/{id}", delete(appinfo_erase_app_id))
        .route("/appinfo/erase/app/{id}/mockdeletetoget", get(appinfo_erase_app_id_mockdeletetoget))
        .route("/appinfo/alias/{alias}", get(appinfo_alias_alias))
        .route("/appinfo/filter/list/{id}/next/{count}", put(appinfo_filter_list_id_next_count))
        .route("/appinfo/filter/list/{id}/next/{count}/mockputtopost", post(appinfo_filter_list_id_next_count_mockputtopost))
        .route("/appinfo/filter/list/{id}/prev/{count}", put(appinfo_filter_list_id_prev_count))
        .route("/appinfo/filter/list/{id}/prev/{count}/mockputtopost", post(appinfo_filter_list_id_prev_count_mockputtopost))
        .route("/appinfo/get/user/publish/{appId}", get(appinfo_get_user_publish_appId))
        .route("/appinfo/list/appType", get(appinfo_list_appType))
        .route("/appinfo/list/appType/manager", get(appinfo_list_appType_manager))
        .route("/appinfo/list/has/document", get(appinfo_list_has_document))
        .route("/appinfo/list/has/document/appType", get(appinfo_list_has_document_appType))
        .route("/appinfo/{id}/control", get(appinfo_id_control))
        .route("/appinfo/{id}/mockdeletetoget", get(appinfo_id_mockdeletetoget))
        .route("/appinfo/{id}/icon/size/{size}", post(appinfo_appId_icon_size_size))
        .route("/categoryinfo/erase/category/{id}", delete(categoryinfo_erase_category_id))
        .route("/categoryinfo/erase/category/{id}/mockdeletetoget", get(categoryinfo_erase_category_id_mockdeletetoget))
        .route("/categoryinfo/alias/{alias}", get(categoryinfo_alias_alias))
        .route("/categoryinfo/bind/{categoryId}/view", put(categoryinfo_bind_categoryId_view))
        .route("/categoryinfo/bind/{categoryId}/view/mockputtopost", post(categoryinfo_bind_categoryId_view_mockputtopost))
        .route("/categoryinfo/extContent", post(categoryinfo_ext_content_save_u3))
        .route("/categoryinfo/filter/list/{page}/size/{size}", put(categoryinfo_filter_list_page_size_size))
        .route("/categoryinfo/filter/list/{page}/size/{size}/mockputtopost", post(categoryinfo_filter_list_page_size_size_mockputtopost))
        .route("/categoryinfo/list/objects", post(categoryinfo_list_objects_u3))
        .route("/categoryinfo/{id}/control", get(categoryinfo_id_control))
        .route("/categoryinfo/{id}/execute/projection", post(categoryinfo_id_execute_projection))
        .route("/categoryinfo/{id}/mockdeletetoget", get(categoryinfo_id_mockdeletetoget))
        .route("/comment/list/{id}/next/{count}", put(comment_list_id_next_count))
        .route("/comment/list/{id}/next/{count}/mockputtopost", post(comment_list_id_next_count_mockputtopost))
        .route("/comment/list/{id}/prev/{count}", put(comment_list_id_prev_count))
        .route("/comment/list/{id}/prev/{count}/mockputtopost", post(comment_list_id_prev_count_mockputtopost))
        .route("/comment/{id}/commend", get(comment_commend_u3))
        .route("/comment/{id}/uncommend", get(comment_uncommend_u3))
        .route("/comment/{id}/mockdeletetoget", get(comment_id_mockdeletetoget))
        .route("/correlation/update/doc/{docId}", post(correlation_update_u3))
        .route("/docpermission", post(permission_management_refresh_all))
        .route("/review/v2/search", post(review_v2_search_u3))
        .route("/document/achive/{id}", get(document_achive_u3))
        .route("/document/batch/data/modify", put(document_batch_modify_u3))
        .route("/document/batch/data/modify/mockputtopost", post(document_batch_modify_mock_u3))
        .route("/document/batch/status", get(document_batch_status_u3))
        .route("/document/batch/{id}", delete(document_batch_delete_u3))
        .route("/document/batch/{id}/mockdeletetoget", get(document_batch_delete_mock_u3))
        .route("/document/batch/{id}/status", get(document_batch_name_status_u3))
        .route("/document/cipher/publish/content", put(document_cipher_publish_workflow_u3))
        .route("/document/cipher/publish/content/mockputtopost", post(document_cipher_publish_workflow_mock_u3))
        .route("/document/cipher/{id}/permission/read/person/{person}", get(document_cipher_permission_read_u3))
        .route("/document/cipher/{id}/persist/view/record", post(document_cipher_id_persist_view_record))
        .route("/document/cipher/filter/list/{page}/size/{size}", put(document_cipher_filter_list_page_size_size))
        .route("/document/cipher/filter/list/{page}/size/{size}/mockputtopost", post(document_cipher_filter_list_page_size_size_mockputtopost))
        .route("/document/draft/list/{id}/next/{count}", put(document_draft_next_u3))
        .route("/document/draft/list/{id}/next/{count}/mockputtopost", post(document_draft_next_u3))
        .route("/document/filter/list/{id}/next/{count}", put(document_filter_next_u3))
        .route("/document/filter/list/{id}/next/{count}/mockputtopost", post(document_filter_next_u3))
        .route("/document/filter/list/{id}/prev/{count}", put(document_filter_prev_u3))
        .route("/document/filter/list/{id}/prev/{count}/mockputtopost", post(document_filter_prev_u3))
        .route("/document/filter/list/{page}/size/{size}", put(document_filter_paging_u3))
        .route("/document/filter/list/{page}/size/{size}/mockputtopost", post(document_filter_paging_u3))
        .route("/document/filter/list/{page}/size/{size}/manager", post(document_filter_paging_manager_u3))
        .route("/document/list/document/data", post(document_list_document_data_u3))
        .route("/document/publish/content", put(document_publish_content_u3))
        .route("/document/publish/content/mockputtopost", post(document_publish_content_mock_u3))
        .route("/document/{id}/control", get(document_control_u3))
        .route("/document/{id}/mockdeletetoget", get(document_u2_get))
        .route("/document/{id}/notify", post(document_notify_u3))
        .route("/document/{id}/permission/read", get(document_permission_read_u3))
        .route("/document/{id}/persons", get(document_persons_u3))
        .route("/document/{id}/publish/html", post(document_publish_html_u3))
        .route("/document/{id}/view", get(anonymous_document_id_view))
        .route("/file/list/{id}/next/{count}", get(file_list_id_next_count))
        .route("/file/list/{id}/prev/{count}", get(file_list_id_prev_count))
        .route("/file/{id}", delete(file_delete_u3))
        .route("/file/{id}", put(file_update_u3))
        .route("/file/{id}/mockdeletetoget", get(file_flag_mockdeletetoget))
        .route("/file/{id}/upload", post(file_id_upload))
        .route("/file/{id}/content", get(file_id_content))
        .route("/file/{id}/download", get(file_id_download))
        .route("/file/{flag}/appInfo/{appInfoFlag}", get(file_copy_u3))
        .route("/file/{flag}/appInfo/{appInfoFlag}/content", get(file_flag_appInfo_appInfoFlag_content))
        .route("/file/{flag}/appInfo/{appInfoFlag}/download", get(file_download_with_app_u3))
        .route("/fileinfo/batch/download/doc/{docId}/site/{site}", get(fileinfo_batch_download_doc_docId_site_site))
        .route("/fileinfo/download/document/{id}/stream", get(fileinfo_download_document_id_stream))
        .route("/fileinfo/download/transfer/flag/{flag}", get(fileinfo_download_transfer_flag_flag))
        .route("/fileinfo/{id}/binary/base64/{size}", get(fileinfo_binary_base64_u3))
        .route("/fileinfo/{id}/doc/{docId}/change/seqnumber/{seqNumber}", get(fileinfo_id_doc_docId_change_seqnumber_seqNumber))
        .route("/fileinfo/{id}/online/info", get(fileinfo_id_online_info))
        .route("/fileinfo/{id}/preview/pdf", get(fileinfo_id_preview_pdf))
        .route("/fileinfo/edit/{id}/doc/{docId}", put(fileinfo_edit_id_doc_docId))
        .route("/fileinfo/edit/{id}/doc/{docId}/mockputtopost", post(fileinfo_edit_id_doc_docId_mockputtopost))
        .route("/fileinfo/update/document/{docId}/attachment/{id}", post(fileinfo_update_document_docId_attachment_id))
        .route("/fileinfo/update/document/{docId}/attachment/{id}/callback/{callback}", post(fileinfo_update_document_docId_attachment_id_callback_callback))
        .route("/fileinfo/update/{id}/content", post(fileinfo_update_id_content))
        .route("/fileinfo/upload/doc/{docId}/save/as/{flag}", post(fileinfo_upload_doc_docId_save_as_flag))
        .route("/fileinfo/upload/document/{docId}/callback/{callback}", post(fileinfo_upload_document_docId_callback_callback))
        .route("/fileinfo/upload/with/url", post(fileinfo_upload_with_url_u3))
        .route("/form/v2/lookup/document/{docId}", get(form_v2_lookup_document_docId))
        .route("/form/v2/lookup/document/{docId}/mobile", get(form_v2_lookup_document_docId_mobile))
        .route("/form/v2/{id}/mobile", get(form_v2_id_mobile))
        .route("/form/{id}/appinfo/{appFlag}", get(form_get_with_appinfo_u3))
        .route("/form/{id}/mockdeletetoget", get(form_id_mockdeletetoget))
        .route("/form/{id}/mockputtopost", post(form_id_mockputtopost))
        .route("/form/filter/list/{id}/next/{count}/app/{appId}", put(form_filter_list_id_next_count_app_appId))
        .route("/form/filter/list/{id}/next/{count}/app/{appId}/mockputtopost", post(form_filter_list_id_next_count_app_appId_mockputtopost))
        .route("/form/filter/list/{id}/prev/{count}/app/{appId}", put(form_filter_list_id_prev_count_app_appId))
        .route("/form/filter/list/{id}/prev/{count}/app/{appId}/mockputtopost", post(form_filter_list_id_prev_count_app_appId_mockputtopost))
        .route("/formversion/{id}", get(formversion_id))
        .route("/formversion/list/form/{formId}", get(formversion_list_form_formId))
        .route("/scriptversion/{id}", get(scriptversion_id))
        .route("/scriptversion/list/script/{scriptId}", get(scriptversion_list_script_scriptId))
        .route("/output/{appInfoFlag}/select", put(output_appInfoFlag_select))
        .route("/output/{appInfoFlag}/select/mockputtopost", post(output_appInfoFlag_select_mockputtopost))
        .route("/permission/management/refresh/category/{categoryId}", get(permission_management_refresh_category_categoryId))
        .route("/permission/manager/appInfo/{id}", post(permission_save_manager_app_u3))
        .route("/permission/manager/categoryInfo/{id}", post(permission_save_manager_category_u3))
        .route("/permission/publisher/appInfo/{id}", post(permission_save_publisher_app_u3))
        .route("/permission/publisher/categoryInfo/{id}", post(permission_save_publisher_category_u3))
        .route("/permission/viewer/appInfo/{id}", post(permission_save_viewer_app_u3))
        .route("/permission/viewer/categoryInfo/{id}", post(permission_save_viewer_category_u3))
        .route("/script/list/{id}/next/{count}", get(script_list_id_next_count))
        .route("/script/list/{id}/prev/{count}", get(script_list_id_prev_count))
        .route("/script/{uniqueName}/app/{flag}", post(script_post_nested_u3))
        .route("/script/{uniqueName}/app/{flag}/imported", get(script_uniqueName_app_flag_imported))
        .route("/script/{uniqueName}/appInfo/{appFlag}", post(script_load_u3))
        .route("/script/{id}/mockputtopost", post(script_id_mockputtopost))
        .route("/script/{id}/mockdeletetoget", get(script_id_mockdeletetoget))
        .route("/templateform/{id}", get(templateform_id))
        .route("/templateform/{id}/mockdeletetoget", get(templateform_id_mockdeletetoget))
        .route("/templateform/list/category", put(templateform_list_category))
        .route("/view/viewdata/list/{id}/next/{count}", post(view_viewdata_list_id_next_count))
        .route("/view/{id}/mockdeletetoget", get(view_id_mockdeletetoget))
        .route("/view/{id}/mockputtopost", post(view_id_mockputtopost))
        .route("/viewcategory/{id}/mockdeletetoget", get(viewcategory_id_mockdeletetoget))
        .route("/viewfieldconfig/{id}/mockdeletetoget", get(viewfieldconfig_id_mockdeletetoget))
        .route("/viewfieldconfig/{id}/mockputtopost", post(viewfieldconfig_id_mockputtopost))
        .route("/viewrecord/document/{docId}/filter/list/{id}/next/{count}", get(viewrecord_document_docId_filter_list_id_next_count))
        .route("/viewrecord/document/{docId}/has/view", get(viewrecord_document_docId_has_view))
        .route("/viewrecord/person/{person}", get(viewrecord_by_person_u3))
        .route("/viewrecord/unread", put(viewrecord_unread_u3))
        .route("/viewrecord/unread/mockputtopost", post(viewrecord_unread_u3))
        .route("/anonymous/document/filter/list/{id}/next/{count}", put(anonymous_document_filter_list_id_next_count))
        .route("/anonymous/document/filter/list/{id}/next/{count}/mockputtopost", post(anonymous_document_filter_list_id_next_count_mockputtopost))
        .route("/anonymous/document/filter/list/{page}/size/{size}", put(anonymous_document_filter_list_page_size_size))
        .route("/anonymous/document/filter/list/{page}/size/{size}/mockputtopost", post(anonymous_document_filter_list_page_size_size_mockputtopost))
        .route("/anonymous/form/{id}", get(anonymous_form_id))
        .route("/anonymous/form/v2/{id}", get(anonymous_form_v2_id))
        .route("/anonymous/form/v2/{id}/mobile", get(anonymous_form_v2_id_mobile))
        .route("/anonymous/form/v2/lookup/document/{docId}", get(anonymous_form_v2_lookup_document_docId))
        .route("/anonymous/form/v2/lookup/document/{docId}/mobile", get(anonymous_form_v2_lookup_document_docId_mobile))
        .route("/anonymous/fileinfo/list/document/{documentId}", get(anonymous_fileinfo_list_document_documentId))
        .route("/anonymous/fileinfo/{id}/document/{documentId}", get(fileinfo_id_document_documentId))
        .route("/anonymous/fileinfo/download/document/{id}/stream", get(anonymous_fileinfo_download_document_id_stream))
        // ── plan002 U2 收尾：o2server 缺口补齐（export/import appInfo）──
        .route("/export/appInfo/{appInfoFlag}", get(export_app_info_app_info_flag))
        .route("/import/appInfo/{appInfoFlag}", get(import_app_info_app_info_flag))
.layer(Extension(pool))
}

pub fn cms_assemble_control_router(pool: Pool) -> Router {
    router(pool)
}
