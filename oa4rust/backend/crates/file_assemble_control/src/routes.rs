// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    extract::Extension,
    routing::{delete, get, post, put},
    Router,
};
use deadpool_postgres::Pool;

use crate::{
    anonymous_file_id_download,
    anonymous_file_id_download_stream,
    attachment2_exist_file_fileMd5,
    attachment2_id,
    attachment2_id_binary_base64,
    attachment2_id_download,
    attachment2_id_download_image_width_width_height_height,
    attachment2_id_download_stream,
    attachment2_id_image_scale_scale_binary_base64,
    attachment2_id_image_width_width_height_height_binary_base64,
    attachment2_id_office_preview_type_type,
    attachment2_list_editor_owner,
    attachment2_list_filter_name,
    attachment2_list_folder_folderId,
    attachment2_list_share_owner,
    attachment2_list_top,
    attachment2_user_capacity,
    attachment_id,
    attachment_id_binary_base64,
    attachment_id_download,
    attachment_id_download_stream,
    attachment_id_image_scale_scale_binary_base64,
    attachment_id_image_width_width_height_height_binary_base64,
    attachment_id_update,
    attachment_id_update_callback_callback,
    attachment_list_editor_owner,
    attachment_list_folder_folderId,
    attachment_list_share_owner,
    attachment_list_top,
    complex_folder_id,
    complex_top,
    // plan002 U2：端点全量闭合新增/补注册的 handler
    config_is_file_manager,
    config_system_config,
    create_file,
    create_file_entity,
    delete_file,
    delete_file_entity,
    editor_list,
    file_clean_unused_referencetype_cmsdocument_manage,
    file_copy_attachment_attachmentId_referencetype_referenceType_reference_reference_scale_scale,
    file_id_binary_base64,
    file_id_download,
    file_id_download_stream,
    file_list_id_next_count,
    file_list_id_next_count_all,
    file_list_id_next_count_referencetype_referenceType,
    file_list_id_prev_count,
    file_list_id_prev_count_all,
    file_list_id_prev_count_referencetype_referenceType,
    file_list_referencetype_referenceType_reference_reference,
    file_list_unused_referencetype_cmsdocument_manage,
    file_upload_with_url,
    folder2_batch_download,
    folder2_id,
    folder2_id_download,
    folder2_list_id,
    folder2_list_top,
    folder_id,
    folder_list_id,
    folder_list_top,
    get_file,
    list_files,
    recycle_empty,
    recycle_id,
    recycle_id_delete,
    recycle_id_resume,
    recycle_list,
    share_download_share_shareId_file_fileId,
    share_id,
    share_list,
    share_list_att_share_shareId_folder_folderId,
    share_list_folder_share_shareId_folder_folderId,
    share_list_my,
    share_list_to_me,
    share_share_shareId_file_fileId_folder_folderId,
    share_shield_id,
    u2_attachment2_delete,
    u2_attachment2_list_type_page_size_size,
    u2_attachment2_update,
    u2_attachment_delete,
    u2_attachment_update_content,
    u2_attachment_update_content_callback,
    u2_config_save_system_config,
    u2_file_delete_by_id,
    u2_file_delete_by_reference,
    u2_file_list_reference_types,
    u2_file_upload_callback,
    u2_file_upload_multipart,
    u2_file_upload_octet_stream,
    u2_folder_create,
    u2_folder_delete,
    u2_folder_rename,
    u2_share_create,
    u2_share_delete,
    u2_share_get,
    u2_share_password_verify,
    u2_share_save_to_folder,
    u2_share_shield,
    update_control_config,
    update_file_entity,
    upload_file,
};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/file/assemble/control/file/list/{id}", get(list_files))
        .route("/file/assemble/control/file/{id}", get(get_file))
        .route("/file/assemble/control/file/upload", post(upload_file))
        .route("/file/assemble/control/file/create", post(create_file))
        .route("/file/assemble/control/file/delete/{id}", post(delete_file))
        .route("/file/core/entity/file/create", post(create_file_entity))
        .route("/file/core/entity/file/update/{id}", post(update_file_entity))
        .route("/file/core/entity/file/delete/{id}", post(delete_file_entity))
        .route("/file/{id}/download/stream", get(file_id_download_stream))
        .route("/attachment/download/{attid}/stream", get(attachment_id_download_stream))
        .route("/anonymous/file/{id}/download/stream", get(anonymous_file_id_download_stream))
        .route("/file/assemble/control/attachment2/{id}/office/preview/type/{type}", get(attachment2_id_office_preview_type_type))
                .route("/file/anonymous/file/{id}/download", get(anonymous_file_id_download))
        .route("/file/attachment/list/folder/{folderId}", get(attachment_list_folder_folderId))
        .route("/file/attachment/list/top", get(attachment_list_top))
        .route("/file/attachment/{id}", get(attachment_id))
        .route("/file/attachment/{id}/binary/base64", get(attachment_id_binary_base64))
        .route("/file/attachment/{id}/download", get(attachment_id_download))
        .route("/file/attachment/{id}/image/scale/{scale}/binary/base64", get(attachment_id_image_scale_scale_binary_base64))
        .route("/file/attachment/{id}/image/width/{width}/height/{height}/binary/base64", get(attachment_id_image_width_width_height_height_binary_base64))
        .route("/file/attachment2/exist/file/{fileMd5}", get(attachment2_exist_file_fileMd5))
        .route("/file/attachment2/list/filter/{name}", get(attachment2_list_filter_name))
        .route("/file/attachment2/list/folder/{folderId}", get(attachment2_list_folder_folderId))
        .route("/file/attachment2/list/top", get(attachment2_list_top))
        .route("/file/attachment2/{id}", get(attachment2_id))
        .route("/file/attachment2/{id}/binary/base64", get(attachment2_id_binary_base64))
        .route("/file/attachment2/{id}/download", get(attachment2_id_download))
        .route("/file/attachment2/{id}/download/image/width/{width}/height/{height}", get(attachment2_id_download_image_width_width_height_height))
        .route("/file/attachment2/{id}/download/stream", get(attachment2_id_download_stream))
        .route("/file/attachment2/{id}/image/scale/{scale}/binary/base64", get(attachment2_id_image_scale_scale_binary_base64))
        .route("/file/attachment2/{id}/image/width/{width}/height/{height}/binary/base64", get(attachment2_id_image_width_width_height_height_binary_base64))
        .route("/file/complex/folder/{id}", get(complex_folder_id))
        .route("/file/complex/top", get(complex_top))
        .route("/file/editor/list", get(editor_list))
        .route("/file/clean/unused/referencetype/cmsdocument/manage", get(file_clean_unused_referencetype_cmsdocument_manage))
        .route("/file/copy/attachment/{p0}/referencetype/{p1}/reference/{p2}/scale/{p3}", get(file_copy_attachment_attachmentId_referencetype_referenceType_reference_reference_scale_scale))
        .route("/file/list/referencetype", get(u2_file_list_reference_types))
        .route("/file/list/referencetype/{p0}/reference/{p1}", get(file_list_referencetype_referenceType_reference_reference))
        .route("/file/list/unused/referencetype/cmsdocument/manage", get(file_list_unused_referencetype_cmsdocument_manage))
        .route("/file/list/{p0}/next/{p1}/all", get(file_list_id_next_count_all))
        .route("/file/list/{p0}/next/{p1}/referencetype/{p2}", get(file_list_id_next_count_referencetype_referenceType))
        .route("/file/list/{p0}/prev/{p1}/all", get(file_list_id_prev_count_all))
        .route("/file/list/{p0}/prev/{p1}/referencetype/{p2}", get(file_list_id_prev_count_referencetype_referenceType))
        .route("/file/{p0}/binary/base64", get(file_id_binary_base64))
        .route("/file/folder/list/top", get(folder_list_top))
        .route("/file/folder/{id}", get(folder_id))
        .route("/file/folder2/batch/download", get(folder2_batch_download))
        .route("/file/folder2/list/top", get(folder2_list_top))
        .route("/file/folder2/list/{id}", get(folder2_list_id))
        .route("/file/folder2/{id}", get(folder2_id))
        .route("/file/folder2/{id}/download", get(folder2_id_download))
        .route("/file/recycle/{id}", get(recycle_id))
        .route("/file/share/download/share/{shareId}/file/{fileId}", get(share_download_share_shareId_file_fileId))
        .route("/file/share/list/att/share/{shareId}/folder/{folderId}", get(share_list_att_share_shareId_folder_folderId))
        .route("/file/share/list/folder/share/{shareId}/folder/{folderId}", get(share_list_folder_share_shareId_folder_folderId))
        .route("/file/share/share/shareId/file/fileId/folder/folderId", get(share_share_shareId_file_fileId_folder_folderId))
        .route("/file/share/shield/id", get(share_shield_id))
        .route("/file/share/{id}", get(share_id))
        .route("/attachment2/upload/folder/{folderId}", post(crate::attachment2_upload_folder_folderId))
        .route("/attachment/update/{id}", post(crate::attachment_id_update))
        .route("/attachment/update/callback/callback/{id}", post(crate::attachment_id_update_callback_callback))
        .route("/attachment/upload/folder/{folderId}", post(crate::attachment_upload_folder_folderId))
        .route("/attachment/upload/folder/callback/callback/{folderId}", post(crate::attachment_upload_folder_callback_callback_legacy))
        .route("/attachment/upload/folder/{folderId}/callback/{callback}", post(crate::attachment_upload_folder_folderId_callback_callback))
        .route("/file/upload/referencetype/reference/reference/scale/scale/{referenceType}", post(crate::file_upload_referencetype_referenceType_reference_reference_scale_scale))
        .route("/file/upload/referencetype/reference/reference/scale/scale/callback/callback/{referenceType}", post(crate::file_upload_referencetype_referenceType_reference_reference_scale_scale_callback_callback))
        .route("/recycle/delete/{id}", post(crate::recycle_id_delete))
        .route("/recycle/resume/{id}", post(crate::recycle_id_resume))
        .route("/share/list/my2/{shareType}/{fileType}", get(crate::share_list_my2_shareType_fileType))
        .route("/share/list/to/me2/{fileType}", get(crate::share_list_to_me2_fileType))
        .route("/attachment/update/{id}", put(attachment_id_update))
        .route("/attachment/update/callback/callback/{id}", put(attachment_id_update_callback_callback))
        .route("/file/assemble/control/file/delete/{id}", delete(delete_file))
        .route("/file/core/entity/file/delete/{id}", delete(delete_file_entity))
        .route("/recycle/delete/{id}", delete(recycle_id_delete))
        .route("/file/assemble/control/update/control/config", put(update_control_config))
        .route("/file/core/entity/file/update/{id}", put(update_file_entity))
        // ══════ plan002 U2：o2server 端点全量闭合（真实 o2server 路径） ══════
        // anonymous/file 族
        .route("/anonymous/file/{id}/download", get(anonymous_file_id_download).post(anonymous_file_id_download))
        .route("/anonymous/file/{id}/download/stream", post(anonymous_file_id_download_stream))
        // attachment 族
        .route("/attachment/list/top", get(attachment_list_top))
        .route("/attachment/list/editor/{owner}", get(attachment_list_editor_owner))
        .route("/attachment/list/folder/{folderId}", get(attachment_list_folder_folderId))
        .route("/attachment/list/share/{owner}", get(attachment_list_share_owner))
        .route("/attachment/{id}", get(attachment_id).put(attachment_id_update).delete(u2_attachment_delete))
        .route("/attachment/{id}/binary/base64", get(attachment_id_binary_base64))
        .route("/attachment/{id}/download", get(attachment_id_download).post(attachment_id_download))
        .route("/attachment/{id}/download/stream", get(attachment_id_download_stream).post(attachment_id_download_stream))
        .route("/attachment/{id}/image/scale/{scale}/binary/base64", get(attachment_id_image_scale_scale_binary_base64))
        .route("/attachment/{id}/image/width/{width}/height/{height}/binary/base64", get(attachment_id_image_width_width_height_height_binary_base64))
        .route("/attachment/{id}/update", put(u2_attachment_update_content))
        .route("/attachment/{id}/update/callback/{callback}", post(u2_attachment_update_content_callback))
        // attachment2 族
        .route("/attachment2/exist/file/{fileMd5}", get(attachment2_exist_file_fileMd5))
        .route("/attachment2/list/top", get(attachment2_list_top))
        .route("/attachment2/list/editor/{owner}", get(attachment2_list_editor_owner))
        .route("/attachment2/list/filter/{name}", get(attachment2_list_filter_name))
        .route("/attachment2/list/folder/{folderId}", get(attachment2_list_folder_folderId))
        .route("/attachment2/list/share/{owner}", get(attachment2_list_share_owner))
        .route("/attachment2/list/type/{page}/size/{size}", post(u2_attachment2_list_type_page_size_size))
        .route("/attachment2/user/capacity", get(attachment2_user_capacity))
        .route("/attachment2/{id}", get(attachment2_id).put(u2_attachment2_update).delete(u2_attachment2_delete))
        .route("/attachment2/{id}/binary/base64", get(attachment2_id_binary_base64))
        .route("/attachment2/{id}/download", get(attachment2_id_download).post(attachment2_id_download))
        .route("/attachment2/{id}/download/image/width/{width}/height/{height}", get(attachment2_id_download_image_width_width_height_height))
        .route("/attachment2/{id}/download/stream", get(attachment2_id_download_stream).post(attachment2_id_download_stream))
        .route("/attachment2/{id}/image/scale/{scale}/binary/base64", get(attachment2_id_image_scale_scale_binary_base64))
        .route("/attachment2/{id}/image/width/{width}/height/{height}/binary/base64", get(attachment2_id_image_width_width_height_height_binary_base64))
        .route("/attachment2/{id}/office/preview/type/{type}", get(attachment2_id_office_preview_type_type))
        // complex / config / editor 族
        .route("/complex/folder/{id}", get(complex_folder_id))
        .route("/complex/top", get(complex_top))
        .route("/config", post(u2_config_save_system_config))
        .route("/config/is/file/manager", get(config_is_file_manager))
        .route("/config/system/config", get(config_system_config))
        .route("/config/system", get(config_system_config))
        .route("/editor/list", get(editor_list))
        // folder / folder2 族（folder2 CRUD 复用 folder 实现，同一 FILE_FOLDER 表）
        .route("/folder", post(u2_folder_create))
        .route("/folder/list/top", get(folder_list_top))
        .route("/folder/list/{id}", get(folder_list_id))
        .route("/folder/{id}", get(folder_id).put(u2_folder_rename).delete(u2_folder_delete))
        .route("/folder2", post(u2_folder_create))
        .route("/folder2/batch/download", get(folder2_batch_download))
        .route("/folder2/list/top", get(folder2_list_top))
        .route("/folder2/list/{id}", get(folder2_list_id))
        .route("/folder2/{id}", get(folder2_id).put(u2_folder_rename).delete(u2_folder_delete))
        .route("/folder2/{id}/download", get(folder2_id_download))
        // recycle 族
        .route("/recycle/empty", delete(recycle_empty))
        .route("/recycle/list", get(recycle_list))
        .route("/recycle/{id}", get(recycle_id))
        .route("/recycle/{id}/delete", delete(recycle_id_delete))
        .route("/recycle/{id}/resume", post(recycle_id_resume))
        // share 族
        .route("/share", post(u2_share_create))
        .route("/share/download/share/{shareId}/file/{fileId}", get(share_download_share_shareId_file_fileId))
        .route("/share/list", get(share_list))
        .route("/share/list/my", get(share_list_my))
        .route("/share/list/to/me", get(share_list_to_me))
        .route("/share/list/att/share/{shareId}/folder/{folderId}", get(share_list_att_share_shareId_folder_folderId))
        .route("/share/list/folder/share/{shareId}/folder/{folderId}", get(share_list_folder_share_shareId_folder_folderId))
        .route("/share/share/{shareId}/file/{fileId}/folder/{folderId}", post(u2_share_save_to_folder))
        .route("/share/shield/{id}", get(u2_share_shield))
        .route("/share/{id}", get(u2_share_get).delete(u2_share_delete))
        .route("/file/share/password/verify", post(u2_share_password_verify))
        // file 族（裸 GET /file/{id} 已被 cms_assemble_control 占用 —— 裁决见 lib.rs；
        // 本族统一挂在模块前缀 /file/assemble/control/file 下）
        .route("/file/assemble/control/file/list/referencetype", get(u2_file_list_reference_types))
        .route("/file/assemble/control/file/list/referencetype/{referenceType}/reference/{reference}", get(file_list_referencetype_referenceType_reference_reference))
        .route("/file/assemble/control/file/list/unused/referencetype/cmsdocument/manage", get(file_list_unused_referencetype_cmsdocument_manage))
        .route("/file/assemble/control/file/list/{id}/next/{count}", get(file_list_id_next_count))
        .route("/file/assemble/control/file/list/{id}/next/{count}/all", get(file_list_id_next_count_all))
        .route("/file/assemble/control/file/list/{id}/next/{count}/referencetype/{referenceType}", get(file_list_id_next_count_referencetype_referenceType))
        .route("/file/assemble/control/file/list/{id}/prev/{count}", get(file_list_id_prev_count))
        .route("/file/assemble/control/file/list/{id}/prev/{count}/all", get(file_list_id_prev_count_all))
        .route("/file/assemble/control/file/list/{id}/prev/{count}/referencetype/{referenceType}", get(file_list_id_prev_count_referencetype_referenceType))
        .route("/file/assemble/control/file/clean/unused/referencetype/cmsdocument/manage", delete(file_clean_unused_referencetype_cmsdocument_manage))
        .route("/file/assemble/control/file/copy/attachment/{attachmentId}/referencetype/{referenceType}/reference/{reference}/scale/{scale}", get(file_copy_attachment_attachmentId_referencetype_referenceType_reference_reference_scale_scale))
        .route("/file/assemble/control/file/referencetype/{referenceType}/reference/{reference}", delete(u2_file_delete_by_reference))
        .route("/file/assemble/control/file/upload/referencetype/{referenceType}/reference/{reference}/scale/{scale}", post(u2_file_upload_octet_stream).put(u2_file_upload_multipart))
        .route("/file/assemble/control/file/upload/referencetype/{referenceType}/reference/{reference}/scale/{scale}/callback/{callback}", post(u2_file_upload_callback))
        .route("/file/assemble/control/file/upload/with/url", post(file_upload_with_url))
        .route("/file/assemble/control/file/{id}/binary/base64", get(file_id_binary_base64))
        .route("/file/assemble/control/file/{id}/download", get(file_id_download).post(file_id_download))
        .route("/file/assemble/control/file/{id}/download/stream", post(file_id_download_stream))
        .route("/file/assemble/control/file/{id}", delete(u2_file_delete_by_id))
        // round4-b77 接线修复：4 把 control-config handler（get/list_storage_pools/
        // update_control_config/list_control_categories）取 Extension<Arc<dyn ControlPool>>，
        // 但 router 从未提供该扩展 ⇒ extraction 先于 handler 失败（四条路全 500 死态）。
        // 现随 router 补齐 ControlPool 扩展（Pool 本身 impl ControlPool）；写面
        // update_control_config 同批收 admin 门（lib.rs），读面三把随之复活。
        .layer(Extension(
            std::sync::Arc::new(pool.clone()) as std::sync::Arc<dyn crate::ControlPool>,
        ))
        .layer(Extension(pool))
}
