// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Router,
    extract::Extension,
    routing::{delete, get, post, put},
};
use deadpool_postgres::Pool;

use crate::{
    connector_create, consume_id_type_type, consume_list_consume_count_count,
    consume_list_consume_currentperson_count_count, consume_list_consume_person_person_count_count,
    consume_type_type, consume_type_type_mockputtopost, instant_currentperson_consumed,
    instant_currentperson_consumed_all, instant_currentperson_consumed_mockputtopost,
    instant_currentperson_consumed_put, instant_list_currentperson_consumed_count_count_asc,
    instant_list_currentperson_consumed_count_count_desc,
    instant_list_currentperson_count_count_asc, instant_list_currentperson_count_count_desc,
    instant_list_currentperson_noim_count_count_desc,
    instant_list_currentperson_not_consumed_count_count_asc,
    instant_list_currentperson_not_consumed_count_count_desc, instant_list_id_next_count,
    instant_list_id_prev_count, instant_notice_paging_page_size_size, instant_notice_read,
    instant_notice_unread_count, mark_read, mass_create, mass_enable_type, mass_enable_type_get,
    mass_id, mass_id_mockdeletetoget, mass_list_id_next_count, mass_list_id_prev_count,
    message_custom_create, message_inbox_mark_read, message_inbox_paging_page_size_size,
    message_inbox_unread_count, message_list_paging_page_size_size, receive_list, send_message,
    ws_count_person, ws_create, ws_list_person, ws_list_person_current_node,
};

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/message/assemble/communicate/send", post(send_message))
        .route("/message/assemble/communicate/receive/{consume}", get(receive_list))
        .route("/message/assemble/communicate/mark_read/{id}", post(mark_read))
        // connector（ConnectorAction POST /connector）
        .route("/message/assemble/communicate/connector", post(connector_create))
        // ws（WsAction）
        .route("/message/assemble/communicate/ws", post(ws_create))
        .route("/message/assemble/communicate/ws/count/person", get(ws_count_person))
        .route("/message/assemble/communicate/ws/list/person/current/node", get(ws_list_person_current_node))
        .route("/message/assemble/communicate/ws/list/person", get(ws_list_person))
        // consume（GET /{id}/type 为主动词；PUT type 承载 ActionUpdate，与 mockputtopost 同实现）
        .route("/message/assemble/communicate/consume/list/{consume}/count/{count}", get(consume_list_consume_count_count))
        .route("/message/assemble/communicate/consume/list/{consume}/currentperson/count/{count}", get(consume_list_consume_currentperson_count_count))
        .route("/message/assemble/communicate/consume/list/{consume}/person/{person}/count/{count}", get(consume_list_consume_person_person_count_count))
        .route("/message/assemble/communicate/consume/type/{type}", get(consume_type_type))
        .route("/message/assemble/communicate/consume/type/{type}", put(consume_type_type_mockputtopost))
        .route("/message/assemble/communicate/consume/type/{type}/mockputtopost", post(consume_type_type_mockputtopost))
        .route("/message/assemble/communicate/consume/{id}/type/{type}", post(consume_id_type_type))
        .route("/message/assemble/communicate/consume/{id}/type/{type}", get(consume_id_type_type))
        // instant（PUT currentperson/consumed 为主动词）
        .route("/message/assemble/communicate/instant/currentperson/consumed", get(instant_currentperson_consumed))
        .route("/message/assemble/communicate/instant/currentperson/consumed", put(instant_currentperson_consumed_put))
        .route("/message/assemble/communicate/instant/currentperson/consumed/all", get(instant_currentperson_consumed_all))
        .route("/message/assemble/communicate/instant/currentperson/consumed/mockputtopost", post(instant_currentperson_consumed_mockputtopost))
        .route("/message/assemble/communicate/instant/list/currentperson/consumed/count/{count}/asc", get(instant_list_currentperson_consumed_count_count_asc))
        .route("/message/assemble/communicate/instant/list/currentperson/consumed/count/{count}/desc", get(instant_list_currentperson_consumed_count_count_desc))
        .route("/message/assemble/communicate/instant/list/currentperson/count/{count}/asc", get(instant_list_currentperson_count_count_asc))
        .route("/message/assemble/communicate/instant/list/currentperson/count/{count}/desc", get(instant_list_currentperson_count_count_desc))
        .route("/message/assemble/communicate/instant/list/currentperson/noim/count/{count}/desc", get(instant_list_currentperson_noim_count_count_desc))
        .route("/message/assemble/communicate/instant/list/currentperson/not/consumed/count/{count}/asc", get(instant_list_currentperson_not_consumed_count_count_asc))
        .route("/message/assemble/communicate/instant/list/currentperson/not/consumed/count/{count}/desc", get(instant_list_currentperson_not_consumed_count_count_desc))
        .route("/message/assemble/communicate/instant/list/{id}/next/{count}", get(instant_list_id_next_count))
        .route("/message/assemble/communicate/instant/list/{id}/prev/{count}", get(instant_list_id_prev_count))
        // 站内通知（x_message_instant）：当前人列表、未读数、已读
        .route("/message/assemble/communicate/instant/notice/paging/{page}/size/{size}", get(instant_notice_paging_page_size_size))
        .route("/message/assemble/communicate/instant/notice/unread/count", get(instant_notice_unread_count))
        .route("/message/assemble/communicate/instant/notice/read", post(instant_notice_read))
        // mass（POST /mass、DELETE /mass/{id}、GET enable/type、GET mockdeletetoget 均为契约动词）
        .route("/message/assemble/communicate/mass", post(mass_create))
        .route("/message/assemble/communicate/mass/enable/type", post(mass_enable_type))
        .route("/message/assemble/communicate/mass/enable/type", get(mass_enable_type_get))
        .route("/message/assemble/communicate/mass/list/{id}/next/{count}", get(mass_list_id_next_count))
        .route("/message/assemble/communicate/mass/list/{id}/prev/{count}", get(mass_list_id_prev_count))
        .route("/message/assemble/communicate/mass/{id}", get(mass_id))
        .route("/message/assemble/communicate/mass/{id}", delete(mass_id_mockdeletetoget))
        .route("/message/assemble/communicate/mass/{id}/mockdeletetoget", delete(mass_id_mockdeletetoget))
        .route("/message/assemble/communicate/mass/{id}/mockdeletetoget", get(mass_id_mockdeletetoget))
        // message
        .route("/message/assemble/communicate/message/custom/create", post(message_custom_create))
        .route("/message/assemble/communicate/message/list/paging/{page}/size/{size}", get(message_list_paging_page_size_size))
        .route("/message/assemble/communicate/message/list/paging/{page}/size/{size}", post(message_list_paging_page_size_size))
        // inbox（t123：按会话成员可见 + per-person 已读水位）
        .route("/message/assemble/communicate/message/inbox/paging/{page}/size/{size}", get(message_inbox_paging_page_size_size))
        .route("/message/assemble/communicate/message/inbox/unread/count", get(message_inbox_unread_count))
        .route("/message/assemble/communicate/message/inbox/read", post(message_inbox_mark_read))
        .layer(Extension(pool))
}
