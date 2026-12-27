// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Router,
    extract::Extension,
    routing::{delete, get, post, put},
};
use deadpool_postgres::Pool;

use crate::approval_automation::{
    automation_enabled_set, automation_rule_create, automation_rule_delete, automation_rule_update,
    automation_rules_list,
};
use crate::u2;
use crate::{
    cancel_process_instance, cancel_timer, create_process, execute_process, gateway_fork,
    gateway_join, get_process, get_process_instance, list_processes, process_id_complex,
    start_timer, task_claim, task_complete, task_reject, task_transfer, timer::TimerRegistry,
    work_complete, work_id_processing, work_list, work_start, work_v2_id_retract,
    work_v2_id_terminate,
};

pub fn router(pool: Pool) -> Router {
    let timer = TimerRegistry::with_pool(pool.clone());
    let timer_for_router = timer.clone();

    // 启动即恢复：进程重启后内存 registry 为空，必须先从 x_timer_job 读回
    // “未执行且未取消”的 job，再启动 ticker。restore 是 async，这里 spawn 到
    // 当前 runtime；ticker 在 restore 之后才启动，避免恢复与 tick 并发。
    // 此前 router() 从不调用 restore，重启后所有未完成 job 彻底失联。
    {
        let boot_timer = timer.clone();
        let boot_pool = pool.clone();
        tokio::spawn(async move {
            if let Err(e) = boot_timer.restore(&boot_pool).await {
                tracing::error!(error = %e, "timer restore at startup failed");
            }
            boot_timer.start_background();
        });
    }

    // O26-2：维护作业周期触发（与 timer 同模式；仅 loglongdetained / touchdelay）。
    // 首轮延迟一个周期，避免启动瞬间写库。
    crate::maintenance::start_background(pool.clone());

    // t25-C：投递 worker 生产启动点，周期把 x_automation_outbox 的入队投递出去。
    crate::automation_outbox::start_background(pool.clone());

    Router::new()
        .route("/processplatform/service/processing/get/{id}", get(get_process))
        .route("/processplatform/service/processing/create", post(create_process))
        .route("/processplatform/service/processing/list/{category}", get(list_processes))
        .route("/processplatform/service/processing/execute/{id}", post(execute_process))
        .route("/processplatform/service/processing/instance/{executionId}", get(get_process_instance))
        .route("/processplatform/service/processing/cancel/{executionId}", post(cancel_process_instance))
        .route("/work/{id}/processing", put(work_id_processing))
        .route("/work/{id}/terminate", post(work_v2_id_terminate))
        .route("/work/{id}/retract", post(work_v2_id_retract))
        .route("/processplatform/service/processing/work/list", get(work_list))
        .route("/processplatform/service/processing/process/{id}/complex", get(process_id_complex))
        .route("/work/{id}/start", post(work_start))
        .route("/work/{id}/complete", post(work_complete))
        .route("/task/{id}/claim", post(task_claim))
        .route("/task/{id}/complete", post(task_complete))
        .route("/task/{id}/reject", post(task_reject))
        .route("/task/{id}/transfer/{person}", post(task_transfer))
        .route("/gateway/{work_id}/{activity_token}/join", post(gateway_join))
        .route("/processplatform/service/processing/gateway/fork/{gateway_instance_id}", post(gateway_fork))
        .route("/processplatform/service/processing/automation/rules", get(automation_rules_list))
        .route("/processplatform/service/processing/automation/enabled", post(automation_enabled_set))
        .route("/processplatform/service/processing/automation/rule", post(automation_rule_create))
        .route(
            "/processplatform/service/processing/automation/rule/{id}",
            put(automation_rule_update).delete(automation_rule_delete),
        )
        .route("/processplatform/service/processing/timer/start", post(start_timer))
        .route("/processplatform/service/processing/timer/{job_id}/cancel", post(cancel_timer))
        .route("/processplatform/service/processing/applicationdict/{id}", get(crate::applicationdict_id))
        .route("/processplatform/service/processing/attachment/copy/{work}/{workId}", post(crate::attachment_copy_work_workId))
        .route("/processplatform/service/processing/attachment/copy/workcompleted/{workCompletedId}", post(crate::attachment_copy_workcompleted_workCompletedId))
        .route("/processplatform/service/processing/attachment/edit/text/{id}", post(crate::attachment_edit_id_text))
        .route("/processplatform/service/processing/attachment/{id}", get(crate::attachment_id))
        .route("/processplatform/service/processing/attachment/{id}/{work}/{workId}", get(crate::attachment_id_work_workId))
        .route("/processplatform/service/processing/attachment/workcompleted/{id}/{workCompletedId}", get(crate::attachment_id_workcompleted_workCompletedId))
        .route("/processplatform/service/processing/data/{job}/{job}", get(crate::data_job_job))
        .route("/processplatform/service/processing/data/path/{job}/{job}", get(crate::data_job_job_path))
        .route("/processplatform/service/processing/data/delete/{work}/{id}", post(crate::data_delete_work_id))
        .route("/processplatform/service/processing/data/path/delete/{work}/{id}", post(crate::data_work_id_path_delete))
        .route("/processplatform/service/processing/data/workcompleted/{id}", get(crate::data_workcompleted_id))
        .route("/processplatform/service/processing/data/workcompleted/path/{id}", get(crate::data_workcompleted_id_path))
        .route("/processplatform/service/processing/documentversion/{work}/{work}", get(crate::documentversion_work_work))
        .route("/processplatform/service/processing/form/suitable/activity/{activityId}", get(crate::form_suitable_activity_activityId))
        .route("/processplatform/service/processing/{job}/{job}", get(crate::job_job))
        .route("/processplatform/service/processing/v2/{job}/{job}/{person}/{person}/{view}", get(crate::job_v2_job_person_person_view))
        .route("/processplatform/service/processing/v2/projection/{job}/{job}", get(crate::job_v2_job_projection_p2))
        .route("/processplatform/service/processing/readcompleted/{id}", get(crate::readcompleted_id))
        .route("/processplatform/service/processing/record/{id}", get(crate::record_id))
        .route("/processplatform/service/processing/record/{job}/{job}", get(crate::record_job_job))
        .route("/processplatform/service/processing/record/task/processing", post(crate::record_task_processing))
        .route("/processplatform/service/processing/record/processing/{work}", post(crate::record_work_processing))
        .route("/processplatform/service/processing/record/terminate/{work}", get(crate::record_work_terminate))
        .route("/processplatform/service/processing/review/{id}", get(crate::review_id))
        .route("/processplatform/service/processing/service/touch/{work}/{id}", post(crate::service_work_id_touch_p2))
        .route("/processplatform/service/processing/snap/{id}", get(crate::snap_id))
        .route("/processplatform/service/processing/snap/restore/{id}", get(crate::snap_id_restore))
        .route("/processplatform/service/processing/snap/abandoned/{work}/{workId}/{type}", get(crate::snap_work_workId_type_abandoned))
        .route("/processplatform/service/processing/snap/snap/{work}/{workId}/{type}", get(crate::snap_work_workId_type_snap))
        .route("/processplatform/service/processing/snap/suspend/{work}/{workId}/{type}", get(crate::snap_work_workId_type_suspend))
        .route("/processplatform/service/processing/snap/workcompleted/abandonedworkcompleted/{workCompletedId}/{type}", get(crate::snap_workcompleted_workCompletedId_type_abandonedworkcompleted))
        .route("/processplatform/service/processing/snap/workcompleted/snapworkcompleted/{workCompletedId}/{type}", get(crate::snap_workcompleted_workCompletedId_type_snapworkcompleted))
        .route("/processplatform/service/processing/task/list", get(crate::task_list))
        .route("/processplatform/service/processing/task/{id}", get(crate::task_id))
        .route("/processplatform/service/processing/task/pass/expired/{id}", get(crate::task_id_pass_expired))
        .route("/processplatform/service/processing/task/press/{id}", post(crate::task_id_press))
        .route("/processplatform/service/processing/task/processing/{id}", post(crate::task_id_processing))
        .route("/processplatform/service/processing/task/replace/{id}", get(crate::task_id_replace))
        .route("/processplatform/service/processing/task/urge/{id}", get(crate::task_id_urge))
        .route("/processplatform/service/processing/task/will/{id}", post(crate::task_id_will))
        .route("/processplatform/service/processing/task/v2/{id}", get(crate::task_v2_id))
        .route("/processplatform/service/processing/task/v2/pause/{id}", get(crate::task_v2_id_pause))
        .route("/processplatform/service/processing/task/v2/reset/{id}", post(crate::task_v2_id_reset))
        .route("/processplatform/service/processing/task/v2/resume/{id}", post(crate::task_v2_id_resume))
        .route("/processplatform/service/processing/task/v3/add/{id}", post(crate::task_v3_id_add))
        .route("/processplatform/service/processing/taskcompleted/{id}", get(crate::taskcompleted_id))
        .route("/processplatform/service/processing/taskcompleted/press/{id}/{work}/{work}", post(crate::taskcompleted_id_press_work_work))
        .route("/processplatform/service/processing/taskcompleted/task/identity/{next}", get(crate::taskcompleted_next_task_identity))
        .route("/processplatform/service/processing/draft/{work}/{id}", get(crate::work_id_draft))
        .route("/processplatform/service/processing/manual/append/identity/{work}/{id}", get(crate::work_id_manual_append_identity_p2))
        .route("/processplatform/service/processing/projection/{work}/{id}", get(crate::work_id_projection_p2))
        .route("/processplatform/service/processing/series/series/activitytoken/processing/signal/{work}/{id}/{activityToken}", post(crate::work_id_series_series_activitytoken_activityToken_processing_signal))
        .route("/processplatform/service/processing/manual/after/processing/{work}", post(crate::work_manual_after_processing))
        .route("/processplatform/service/processing/process/{work}/{processId}", get(crate::work_process_processId))
        .route("/processplatform/service/processing/process/{work}/{processId}/{name}/{name}/{serial}", get(crate::work_process_processId_name_name_serial))
        .route("/processplatform/service/processing/v2/add/split/{work}/{id}", post(crate::work_v2_id_add_split_p2))
        .route("/processplatform/service/processing/v2/goback/{work}/{id}", get(crate::work_v2_id_goback_p2))
        .route("/processplatform/service/processing/v2/reroute/{work}/{id}", get(crate::work_v2_id_reroute_p2))
        .route("/processplatform/service/processing/v2/rollback/{work}/{id}", get(crate::work_v2_id_rollback_p2))
        .route("/processplatform/service/processing/v3/retract/{work}", get(crate::work_v3_retract))
        .route("/processplatform/service/processing/workcompleted/merge/{flag}", post(crate::workcompleted_flag_merge))
        .route("/processplatform/service/processing/workcompleted/rollback/{flag}", get(crate::workcompleted_flag_rollback))
        .route("/processplatform/service/processing/workcompleted/process/{processFlag}", get(crate::workcompleted_process_processFlag))
        // ── plan002 U2：契约端点（u2 模块，121 端点闭合）────────
        .route("/processplatform/service/processing/applicationdict/{id}", put(u2::dict_edit))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/data", put(u2::dict_set_1).post(u2::dict_set_1).delete(u2::dict_del_1))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/{p1}/data", put(u2::dict_set_2).post(u2::dict_set_2).delete(u2::dict_del_2))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/{p1}/{p2}/data", put(u2::dict_set_3).post(u2::dict_set_3).delete(u2::dict_del_3))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/{p1}/{p2}/{p3}/data", put(u2::dict_set_4).post(u2::dict_set_4).delete(u2::dict_del_4))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/{p1}/{p2}/{p3}/{p4}/data", put(u2::dict_set_5).post(u2::dict_set_5).delete(u2::dict_del_5))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/{p1}/{p2}/{p3}/{p4}/{p5}/data", put(u2::dict_set_6).post(u2::dict_set_6).delete(u2::dict_del_6))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/{p1}/{p2}/{p3}/{p4}/{p5}/{p6}/data", put(u2::dict_set_7).post(u2::dict_set_7).delete(u2::dict_del_7))
        .route("/processplatform/service/processing/applicationdict/{id}/{p0}/{p1}/{p2}/{p3}/{p4}/{p5}/{p6}/{p7}/data", put(u2::dict_set_8).post(u2::dict_set_8).delete(u2::dict_del_8))
        .route("/processplatform/service/processing/data/job/{job}", put(u2::data_job_put))
        .route("/processplatform/service/processing/data/job/{job}/{path}", put(u2::data_job_put_path))
        .route("/processplatform/service/processing/data/work/{id}", post(u2::data_work_create).put(u2::data_work_update))
        .route("/processplatform/service/processing/data/work/{id}/{path}", post(u2::data_work_create_path).put(u2::data_work_update_path))
        .route("/processplatform/service/processing/data/work/{id}/delete", post(u2::data_work_delete))
        .route("/processplatform/service/processing/data/work/{id}/{path}/delete", post(u2::data_work_delete_path))
        .route("/processplatform/service/processing/data/workcompleted/{id}", put(u2::data_wc_update))
        .route("/processplatform/service/processing/data/workcompleted/{id}/{path}", put(u2::data_wc_update_path))
        .route("/processplatform/service/processing/attachment/{id}", delete(u2::att_delete_id).put(u2::att_edit_id))
        .route("/processplatform/service/processing/attachment/{id}/work/{workId}", delete(u2::att_delete_with_work))
        .route("/processplatform/service/processing/attachment/{id}/workcompleted/{workCompletedId}", delete(u2::att_delete_with_workcompleted))
        .route("/processplatform/service/processing/attachment/edit/{id}/text", put(u2::att_edit_text))
        .route("/processplatform/service/processing/attachment/copy/work/{workId}", post(u2::att_copy_to_work))
        .route("/processplatform/service/processing/documentversion/work/{work}", post(u2::documentversion_create))
        .route("/processplatform/service/processing/event/add/update/table", post(crate::event_add_update_table))
        .route("/processplatform/service/processing/job/{job}", delete(u2::job_delete))
        .route("/processplatform/service/processing/job/v2/{job}/projection", get(crate::job_v2_job_projection))
        .route("/processplatform/service/processing/job/v2/{job}/person/{person}/view", get(u2::job_v2_view))
        .route("/processplatform/service/processing/read/work/{workId}", post(u2::read_create_with_work))
        .route("/processplatform/service/processing/read/workcompleted/{workCompletedId}", post(u2::read_create_with_workcompleted))
        .route("/processplatform/service/processing/read/{id}", delete(u2::read_delete))
        .route("/processplatform/service/processing/read/{id}/processing", put(u2::read_processing))
        .route("/processplatform/service/processing/read/{id}/replace", post(u2::read_replace))
        .route("/processplatform/service/processing/read/{id}/reset", post(u2::read_reset))
        .route("/processplatform/service/processing/readcompleted/{id}", delete(u2::readcompleted_delete))
        .route("/processplatform/service/processing/record/job/{job}", post(u2::record_create_with_job))
        .route("/processplatform/service/processing/record/{id}", put(u2::record_edit).delete(u2::record_delete))
        .route("/processplatform/service/processing/record/work/processing", post(u2::record_work_processing))
        .route("/processplatform/service/processing/record/work/terminate", post(u2::record_work_terminate))
        .route("/processplatform/service/processing/review/create/work", post(u2::review_create_work))
        .route("/processplatform/service/processing/review/create/workcompleted", post(u2::review_create_workcompleted))
        .route("/processplatform/service/processing/review/init/review", post(u2::review_init_for_view))
        .route("/processplatform/service/processing/review/{id}", delete(u2::review_delete))
        .route("/processplatform/service/processing/service/work/{id}/touch", put(crate::service_work_id_touch))
        .route("/processplatform/service/processing/snap/upload", post(crate::snap_upload))
        .route("/processplatform/service/processing/snap/{id}/restore", get(crate::snap_id_restore))
        .route("/processplatform/service/processing/snap/{id}", delete(u2::snap_delete))
        .route("/processplatform/service/processing/snap/work/{workId}/type/abandoned", get(u2::snap_type_abandoned))
        .route("/processplatform/service/processing/snap/work/{workId}/type/snap", get(u2::snap_type_snap))
        .route("/processplatform/service/processing/snap/work/{workId}/type/suspend", get(u2::snap_type_suspend))
        .route("/processplatform/service/processing/snap/workcompleted/{workCompletedId}/type/abandonedworkcompleted", get(u2::snap_wc_type_abandoned))
        .route("/processplatform/service/processing/snap/workcompleted/{workCompletedId}/type/snapworkcompleted", get(u2::snap_wc_type_snap))
        .route("/processplatform/service/processing/task/{id}", delete(u2::task_delete))
        .route("/processplatform/service/processing/task/{id}/pass/expired", get(crate::task_id_pass_expired))
        .route("/processplatform/service/processing/task/{id}/press", get(crate::task_id_press))
        .route("/processplatform/service/processing/task/{id}/urge", get(crate::task_id_urge))
        .route("/processplatform/service/processing/task/{id}/will", get(crate::task_id_will))
        .route("/processplatform/service/processing/task/{id}/processing", put(crate::task_id_processing))
        .route("/processplatform/service/processing/task/{id}/replace", post(crate::task_id_replace))
        .route("/processplatform/service/processing/task/v2/{id}", put(crate::task_v2_id))
        .route("/processplatform/service/processing/task/v2/{id}/pause", get(crate::task_v2_id_pause))
        .route("/processplatform/service/processing/task/v2/{id}/resume", get(crate::task_v2_id_resume))
        .route("/processplatform/service/processing/task/v2/{id}/reset", put(crate::task_v2_id_reset))
        .route("/processplatform/service/processing/task/v3/{id}/add", post(crate::task_v3_id_add))
        .route("/processplatform/service/processing/taskcompleted/{id}", delete(u2::taskcompleted_delete))
        .route("/processplatform/service/processing/taskcompleted/{id}/press/work/{work}", get(u2::taskcompleted_press))
        .route("/processplatform/service/processing/taskcompleted/next/task/identity", put(u2::taskcompleted_update_next_identity))
        .route("/processplatform/service/processing/touch/cleanevent", post(u2::touch_clean_event))
        .route("/processplatform/service/processing/touch/deletedraft", post(u2::touch_delete_draft))
        .route("/processplatform/service/processing/touch/handoverjob", post(u2::touch_handover_job))
        .route("/processplatform/service/processing/touch/loglongdetained", post(u2::touch_log_long_detained))
        .route("/processplatform/service/processing/touch/merge", post(u2::touch_merge))
        .route("/processplatform/service/processing/touch/mergeitem", post(u2::touch_merge_item))
        .route("/processplatform/service/processing/touch/touchdelay", post(u2::touch_delay))
        .route("/processplatform/service/processing/touch/urge", post(u2::touch_urge))
        .route("/processplatform/service/processing/work", post(u2::work_create))
        .route("/processplatform/service/processing/startable", get(u2::startable))
        .route("/processplatform/service/processing/approvers", get(u2::approvers))
        .route("/processplatform/service/processing/work/{id}", get(u2::work_get).put(u2::work_edit).delete(u2::work_delete))
        .route("/processplatform/service/processing/work/{id}/draft", delete(u2::work_draft_delete))
        .route("/processplatform/service/processing/work/{id}/processing", put(crate::work_id_processing).post(crate::work_id_processing))
        .route("/processplatform/service/processing/work/{id}/manual/append/identity", put(crate::work_id_manual_append_identity))
        .route("/processplatform/service/processing/work/{id}/projection", get(crate::work_id_projection))
        .route("/processplatform/service/processing/work/{id}/series/{series}/activitytoken/{activityToken}/processing/signal", get(u2::work_processing_signal))
        .route("/processplatform/service/processing/work/manual/after/processing", post(u2::work_manual_after))
        .route("/processplatform/service/processing/work/process/{processId}", post(u2::work_create_for_process))
        .route("/processplatform/service/processing/work/process/{processId}/name/{name}/serial", post(u2::work_create_with_serial))
        .route("/processplatform/service/processing/work/{id}/add/split", put(crate::work_v2_id_add_split))
        .route("/processplatform/service/processing/work/v2/{id}/add/split", put(crate::work_v2_id_add_split))
        .route("/processplatform/service/processing/work/v2/{id}/goback", post(crate::work_v2_id_goback))
        .route("/processplatform/service/processing/work/v2/{id}/reroute", put(crate::work_v2_id_reroute))
        .route("/processplatform/service/processing/work/v2/{id}/retract", put(crate::work_v2_id_retract))
        .route("/processplatform/service/processing/work/v2/{id}/rollback", put(crate::work_v2_id_rollback))
        .route("/processplatform/service/processing/work/v2/{id}/add/manual/task/identity/matrix", post(u2::work_add_identity_matrix))
        .route("/processplatform/service/processing/work/v2/{id}/terminate", get(crate::work_v2_id_terminate))
        .route("/processplatform/service/processing/work/v3/retract", post(u2::work_v3_retract_body))
        .route("/processplatform/service/processing/workcompleted/{flag}/merge", get(u2::wc_merge_flag))
        .route("/processplatform/service/processing/workcompleted/process/{processFlag}", post(u2::wc_process_flag))
        .route("/processplatform/service/processing/workcompleted/shift/time", post(u2::wc_shift_time))
        .route("/processplatform/service/processing/workcompleted/{flag}/rollback", put(u2::wc_rollback_flag))
        .layer(Extension(pool))
        .layer(Extension(timer_for_router))
}
