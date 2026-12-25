// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Router, body::Body, http::Request};
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{
    middleware::{
        SecurityState, authorize_middleware, cors_middleware, security_headers_middleware,
        trace_middleware,
    },
    session::{Session, SessionManager},
};
use std::collections::HashMap;
use std::sync::Arc;
use tower::ServiceExt;

// ──────────────────────────────────────────────────────────────────────────────
// Tool metadata surfaced to MCP clients via tools/list.
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInputSchema {
    #[serde(rename = "type")]
    #[serde(skip_deserializing)]
    pub typ: &'static str,
    #[serde(skip_deserializing)]
    pub properties: HashMap<&'static str, ToolProperty>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(skip_deserializing)]
    pub required: Option<Vec<&'static str>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolProperty {
    #[serde(rename = "type")]
    #[serde(skip_deserializing)]
    pub typ: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(skip_deserializing)]
    pub description: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: ToolInputSchema,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListToolsResponse {
    pub tools: Vec<McpTool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallToolResponse {
    pub content: Vec<ToolContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ToolContent {
    #[serde(rename = "text")]
    Text { text: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallParams {
    pub name: String,
    pub arguments: HashMap<String, Value>,
}

// ──────────────────────────────────────────────────────────────────────────────
// Internal route descriptor.
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
}

impl HttpMethod {
    #[allow(dead_code)]
    fn as_str(self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Delete => "DELETE",
        }
    }

    fn as_axum(self) -> axum::http::Method {
        match self {
            HttpMethod::Get => axum::http::Method::GET,
            HttpMethod::Post => axum::http::Method::POST,
            HttpMethod::Put => axum::http::Method::PUT,
            HttpMethod::Delete => axum::http::Method::DELETE,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RouteDef {
    pub(crate) tool_name: &'static str,
    pub(crate) method: HttpMethod,
    pub(crate) path: &'static str,
    description: &'static str,
    path_params: &'static [&'static str],
    body_params: &'static [&'static str],
}

impl RouteDef {
    /// Method as an uppercase string — used by the C2 catalog cross-check.
    #[allow(dead_code)]
    pub(crate) fn method_as_str(self) -> &'static str {
        self.method.as_str()
    }
}

macro_rules! register_tool {
    (
        name: $tool_name:literal,
        method: $method:ident,
        path: $path:literal,
        desc: $desc:literal,
        path_params: [$($pp:literal),* $(,)?],
        body_params: [$($bp:literal),* $(,)?],
    ) => {
        RouteDef {
            tool_name: $tool_name,
            method: HttpMethod::$method,
            path: $path,
            description: $desc,
            path_params: &[$($pp),*],
            body_params: &[$($bp),*],
        }
    };
}

/// Static route registry. Each entry maps an MCP tool name to an axum route.
/// The tool name follows the convention `{crate}_{action}`.
static ROUTE_DEFS: &[RouteDef] = &[
    // ── shared (router.rs) ──────────────────────────────────────────────────
    register_tool! {
        name: "base_health",
        method: Get,
        path: "/health",
        desc: "Health check endpoint",
        path_params: [],
        body_params: [],
    },
    // ── auth ────────────────────────────────────────────────────────────────
    register_tool! {
        name: "authentication_login",
        method: Post,
        path: "/authentication/login",
        desc: "Authenticate with credential",
        path_params: [],
        body_params: ["credential", "password"],
    },
    register_tool! {
        name: "authentication_logout",
        method: Post,
        path: "/authentication/logout",
        desc: "Logout current session",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "authentication_who",
        method: Get,
        path: "/authentication/who",
        desc: "Return current session user info",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "authentication_captcha",
        method: Get,
        path: "/authentication/captcha",
        desc: "Generate captcha image",
        path_params: [],
        body_params: ["width", "height"],
    },
    register_tool! {
        name: "authentication_captcha_dimensions",
        method: Get,
        path: "/authentication/captcha/width/{width}/height/{height}",
        desc: "Generate captcha with specific dimensions",
        path_params: ["width", "height"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_code",
        method: Post,
        path: "/authentication/code",
        desc: "Send verification code",
        path_params: [],
        body_params: ["credential"],
    },
    register_tool! {
        name: "authentication_code_credential",
        method: Get,
        path: "/authentication/code/credential/{credential}",
        desc: "Check verification code status for credential",
        path_params: ["credential"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_bind",
        method: Post,
        path: "/authentication/bind",
        desc: "Bind account to third-party",
        path_params: [],
        body_params: ["meta", "code"],
    },
    register_tool! {
        name: "authentication_bind_meta",
        method: Get,
        path: "/authentication/bind/meta/{meta}",
        desc: "Get bind metadata",
        path_params: ["meta"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth",
        method: Post,
        path: "/authentication/oauth",
        desc: "Initiate OAuth flow",
        path_params: [],
        body_params: ["name"],
    },
    register_tool! {
        name: "authentication_oauth_list",
        method: Get,
        path: "/authentication/oauth/list",
        desc: "List configured OAuth providers",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth_qywx_config",
        method: Get,
        path: "/authentication/oauth/qywx/config",
        desc: "Get WeCom OAuth config",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth_dingding_config",
        method: Get,
        path: "/authentication/oauth/dingding/config",
        desc: "Get DingTalk OAuth config",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth_name",
        method: Get,
        path: "/authentication/oauth/name/{name}",
        desc: "Get OAuth provider config by name",
        path_params: ["name"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth_login_qywx",
        method: Get,
        path: "/authentication/oauth/login/qywx/code/{code}",
        desc: "OAuth login via WeCom authorization code",
        path_params: ["code"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth_login_dingding",
        method: Get,
        path: "/authentication/oauth/login/dingding/code/{code}",
        desc: "OAuth login via DingTalk authorization code",
        path_params: ["code"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth_login_name",
        method: Get,
        path: "/authentication/oauth/login/name/{name}/code/{code}/redirecturi/{redirectUri}",
        desc: "OAuth login with redirect URI",
        path_params: ["name", "code", "redirectUri"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_oauth_bind_name",
        method: Get,
        path: "/authentication/oauth/bind/name/{name}/code/{code}/redirecturi/{redirectUri}",
        desc: "OAuth bind with redirect URI",
        path_params: ["name", "code", "redirectUri"],
        body_params: [],
    },
    register_tool! {
        name: "authentication_refresh",
        method: Post,
        path: "/authentication/refresh",
        desc: "Refresh current session token",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "secret_captcha_verify",
        method: Post,
        path: "/secret/captcha/verify",
        desc: "Verify captcha answer",
        path_params: [],
        body_params: ["captchaId", "answer"],
    },
    // ── personal ─────────────────────────────────────────────────────────────
    register_tool! {
        name: "person_list",
        method: Get,
        path: "/person",
        desc: "List persons",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "person_create",
        method: Post,
        path: "/person",
        desc: "Create a person",
        path_params: [],
        body_params: ["name", "email"],
    },
    register_tool! {
        name: "person_get",
        method: Get,
        path: "/person/{id}",
        desc: "Get person by id",
        path_params: ["id"],
        body_params: [],
    },
    register_tool! {
        name: "person_update",
        method: Put,
        path: "/person/{id}",
        desc: "Update person",
        path_params: ["id"],
        body_params: ["name"],
    },
    register_tool! {
        name: "person_delete",
        method: Delete,
        path: "/person/{id}",
        desc: "Delete person",
        path_params: ["id"],
        body_params: [],
    },
    register_tool! {
        name: "person_password",
        method: Post,
        path: "/person/{id}/password",
        desc: "Change person password",
        path_params: ["id"],
        body_params: ["oldPassword", "newPassword"],
    },
    register_tool! {
        name: "person_icon",
        method: Post,
        path: "/person/{id}/icon",
        desc: "Upload person avatar icon",
        path_params: ["id"],
        body_params: ["icon"],
    },
    register_tool! {
        name: "reset_password_anonymous",
        method: Post,
        path: "/reset/password/anonymous",
        desc: "Reset password without authentication",
        path_params: [],
        body_params: ["credential", "code", "newPassword"],
    },
    // ── base ────────────────────────────────────────────────────────────────
    register_tool! {
        name: "base_echo",
        method: Get,
        path: "/base/echo/get",
        desc: "Echo back request info (health/connectivity check)",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "base_cache_detail",
        method: Get,
        path: "/base/cache/detail",
        desc: "Return cache configuration details",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "base_openapi_info",
        method: Get,
        path: "/base/openapi/info",
        desc: "Return OpenAPI info metadata",
        path_params: [],
        body_params: [],
    },
    // ── control ─────────────────────────────────────────────────────────────
    register_tool! {
        name: "control_unit_list",
        method: Get,
        path: "/control/unit/list",
        desc: "List organizational units",
        path_params: [],
        body_params: [],
    },
    // ── express ─────────────────────────────────────────────────────────────
    register_tool! {
        name: "express_module_list",
        method: Get,
        path: "/express/module/list",
        desc: "List express modules",
        path_params: [],
        body_params: [],
    },
    // ── message ─────────────────────────────────────────────────────────────
    register_tool! {
        name: "message_inbox_list",
        method: Get,
        path: "/message/inbox/list",
        desc: "List inbox messages",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "message_send",
        method: Post,
        path: "/message/send",
        desc: "Send a message",
        path_params: [],
        body_params: ["to", "content", "title"],
    },
    // ── portal ──────────────────────────────────────────────────────────────
    register_tool! {
        name: "portal_home",
        method: Get,
        path: "/portal/home",
        desc: "Return portal home data",
        path_params: [],
        body_params: [],
    },
    // ── bbs ─────────────────────────────────────────────────────────────────
    register_tool! {
        name: "bbs_topic_list",
        method: Get,
        path: "/bbs/topic/list",
        desc: "List BBS topics",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "bbs_topic_create",
        method: Post,
        path: "/bbs/topic",
        desc: "Create a BBS topic",
        path_params: [],
        body_params: ["title", "content"],
    },
    register_tool! {
        name: "bbs_topic_get",
        method: Get,
        path: "/bbs/topic/{id}",
        desc: "Get BBS topic by id",
        path_params: ["id"],
        body_params: [],
    },
    register_tool! {
        name: "bbs_post_list",
        method: Get,
        path: "/bbs/post/list",
        desc: "List BBS posts",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "bbs_post_create",
        method: Post,
        path: "/bbs/post",
        desc: "Create a BBS post",
        path_params: [],
        body_params: ["topicId", "content"],
    },
    // ── calendar ────────────────────────────────────────────────────────────
    register_tool! {
        name: "calendar_event_list",
        method: Get,
        path: "/calendar/event/list",
        desc: "List calendar events",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "calendar_event_create",
        method: Post,
        path: "/calendar/event",
        desc: "Create a calendar event",
        path_params: [],
        body_params: ["title", "startTime", "endTime"],
    },
    // ── component ───────────────────────────────────────────────────────────
    register_tool! {
        name: "component_list",
        method: Get,
        path: "/component/list",
        desc: "List components",
        path_params: [],
        body_params: [],
    },
    // ── file ────────────────────────────────────────────────────────────────
    register_tool! {
        name: "file_upload",
        method: Post,
        path: "/file/upload",
        desc: "Upload a file",
        path_params: [],
        body_params: ["fileName", "contentType", "data"],
    },
    register_tool! {
        name: "file_list",
        method: Get,
        path: "/file/list",
        desc: "List uploaded files",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "file_get",
        method: Get,
        path: "/file/{id}",
        desc: "Get file metadata by id",
        path_params: ["id"],
        body_params: [],
    },
    register_tool! {
        name: "file_delete",
        method: Delete,
        path: "/file/{id}",
        desc: "Delete file by id",
        path_params: ["id"],
        body_params: [],
    },
    // ── attendance ──────────────────────────────────────────────────────────
    register_tool! {
        name: "attendance_record_list",
        method: Get,
        path: "/attendance/record/list",
        desc: "List attendance records",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "attendance_record_create",
        method: Post,
        path: "/attendance/record",
        desc: "Clock in / create attendance record",
        path_params: [],
        body_params: ["personId", "type"],
    },
    // ── correlation ─────────────────────────────────────────────────────────
    register_tool! {
        name: "correlation_link_list",
        method: Get,
        path: "/correlation/link/list",
        desc: "List correlation links",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "correlation_link_create",
        method: Post,
        path: "/correlation/link",
        desc: "Create a correlation link",
        path_params: [],
        body_params: ["sourceId", "targetId", "type"],
    },
    // ── general ─────────────────────────────────────────────────────────────
    register_tool! {
        name: "general_config_list",
        method: Get,
        path: "/general/config/list",
        desc: "List general configurations",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "general_config_get",
        method: Get,
        path: "/general/config/{key}",
        desc: "Get general config by key",
        path_params: ["key"],
        body_params: [],
    },
    // ── hotpic ──────────────────────────────────────────────────────────────
    register_tool! {
        name: "hotpic_list",
        method: Get,
        path: "/hotpic/list",
        desc: "List hot pictures",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "hotpic_upload",
        method: Post,
        path: "/hotpic/upload",
        desc: "Upload a hot picture",
        path_params: [],
        body_params: ["title", "imageData"],
    },
    // ── jpush ───────────────────────────────────────────────────────────────
    register_tool! {
        name: "jpush_send",
        method: Post,
        path: "/jpush/send",
        desc: "Send a JPush notification",
        path_params: [],
        body_params: ["alias", "alert", "title"],
    },
    // ── meeting ─────────────────────────────────────────────────────────────
    register_tool! {
        name: "meeting_room_list",
        method: Get,
        path: "/meeting/room/list",
        desc: "List meeting rooms",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "meeting_building_list",
        method: Get,
        path: "/meeting/building/list",
        desc: "List meeting buildings",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "meeting_openmeeting_list_room",
        method: Get,
        path: "/meeting/openmeeting/list/room",
        desc: "List rooms available for open meetings",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "meeting_create",
        method: Post,
        path: "/meeting/create",
        desc: "Create a new meeting",
        path_params: [],
        body_params: ["title", "content", "roomId", "startTime", "endTime", "creator"],
    },
    register_tool! {
        name: "meeting_get_by_id",
        method: Get,
        path: "/meeting/{id}",
        desc: "Get meeting by id",
        path_params: ["id"],
        body_params: [],
    },
    register_tool! {
        name: "meeting_list",
        method: Get,
        path: "/meeting/list",
        desc: "List meetings",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "meeting_schedule_days",
        method: Get,
        path: "/meeting/schedule/days/{days}",
        desc: "List meetings scheduled for the next N days",
        path_params: ["days"],
        body_params: [],
    },
    register_tool! {
        name: "meeting_participant_add",
        method: Post,
        path: "/meeting/{meetingId}/participant/add",
        desc: "Add a participant to a meeting",
        path_params: ["meetingId"],
        body_params: ["invitee"],
    },
    register_tool! {
        name: "meeting_participant_list",
        method: Get,
        path: "/meeting/{meetingId}/participant/list",
        desc: "List meeting participants",
        path_params: ["meetingId"],
        body_params: [],
    },
    // ── cms_express ─────────────────────────────────────────────────────────
    register_tool! {
        name: "cms_article_list",
        method: Get,
        path: "/cms/article/list",
        desc: "List CMS articles",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "cms_article_create",
        method: Post,
        path: "/cms/article",
        desc: "Create a CMS article",
        path_params: [],
        body_params: ["title", "content", "categoryId"],
    },
    // ── cms_assemble_control ────────────────────────────────────────────────
    register_tool! {
        name: "cms_category_list",
        method: Get,
        path: "/cms/category/list",
        desc: "List CMS categories",
        path_params: [],
        body_params: [],
    },
    // ── process_express ─────────────────────────────────────────────────────
    register_tool! {
        name: "process_instance_list",
        method: Get,
        path: "/process/instance/list",
        desc: "List process instances",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "process_instance_start",
        method: Post,
        path: "/process/instance/start",
        desc: "Start a new process instance",
        path_params: [],
        body_params: ["processId", "variables"],
    },
    // ── query_express ───────────────────────────────────────────────────────
    register_tool! {
        name: "query_search",
        method: Post,
        path: "/query/search",
        desc: "Execute a search query",
        path_params: [],
        body_params: ["query", "page", "size"],
    },
    // ── process_designer ────────────────────────────────────────────────────
    register_tool! {
        name: "process_design_list",
        method: Get,
        path: "/process/design/list",
        desc: "List process definitions",
        path_params: [],
        body_params: [],
    },
    // ── program_center ──────────────────────────────────────────────────────
    register_tool! {
        name: "program_list",
        method: Get,
        path: "/program/list",
        desc: "List programs",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "program_create",
        method: Post,
        path: "/program",
        desc: "Create a program",
        path_params: [],
        body_params: ["name", "description"],
    },
    // ── query_service ───────────────────────────────────────────────────────
    register_tool! {
        name: "query_service_query",
        method: Post,
        path: "/query/service",
        desc: "Execute a service query",
        path_params: [],
        body_params: ["sql", "params"],
    },
    // ── process_bam ─────────────────────────────────────────────────────────
    register_tool! {
        name: "process_bam_monitor",
        method: Get,
        path: "/process/bam/monitor",
        desc: "Get BAM monitoring data",
        path_params: [],
        body_params: [],
    },
    // ── process_surface ─────────────────────────────────────────────────────
    register_tool! {
        name: "process_surface_task_list",
        method: Get,
        path: "/process/surface/task/list",
        desc: "List surface tasks",
        path_params: [],
        body_params: [],
    },
    // ── file_assemble_control ───────────────────────────────────────────────
    register_tool! {
        name: "file_assemble_detail",
        method: Get,
        path: "/file/assemble/detail/{id}",
        desc: "Get assembled file detail",
        path_params: ["id"],
        body_params: [],
    },
    // ── hotpic_assemble_control ─────────────────────────────────────────────
    register_tool! {
        name: "hotpic_assemble_list",
        method: Get,
        path: "/hotpic/assemble/list",
        desc: "List hotpic assemble items",
        path_params: [],
        body_params: [],
    },
    // ── organization_assemble_express ───────────────────────────────────────
    register_tool! {
        name: "organization_assemble_list",
        method: Get,
        path: "/organization/assemble/list",
        desc: "List organization assemble data",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "organization_assemble_person_list",
        method: Get,
        path: "/organization/assemble/person/list",
        desc: "List persons in organization",
        path_params: [],
        body_params: [],
    },
    // ── organization_assemble_control ───────────────────────────────────────
    register_tool! {
        name: "organization_assemble_unit_tree",
        method: Get,
        path: "/organization/assemble/unit/tree",
        desc: "Get organization unit tree",
        path_params: [],
        body_params: [],
    },
    // ── attendance_assemble_control ─────────────────────────────────────────
    register_tool! {
        name: "attendance_assemble_daily",
        method: Get,
        path: "/attendance/assemble/daily",
        desc: "Get daily attendance assemble data",
        path_params: [],
        body_params: ["date"],
    },
    // ── general_assemble_control ────────────────────────────────────────────
    register_tool! {
        name: "general_assemble_config",
        method: Get,
        path: "/general/assemble/config",
        desc: "Get assembled general config",
        path_params: [],
        body_params: [],
    },
    // ── meeting_assemble_control ────────────────────────────────────────────
    register_tool! {
        name: "meeting_assemble_summary",
        method: Get,
        path: "/meeting/assemble/summary",
        desc: "Get assembled meeting summary",
        path_params: [],
        body_params: ["meetingId"],
    },
    // ── message_assemble_communicate ────────────────────────────────────────
    register_tool! {
        name: "message_assemble_send",
        method: Post,
        path: "/message/assemble/send",
        desc: "Send assembled message",
        path_params: [],
        body_params: ["to", "content", "templateId"],
    },
    // ── portal_assemble_designer ────────────────────────────────────────────
    register_tool! {
        name: "portal_assemble_page_list",
        method: Get,
        path: "/portal/assemble/page/list",
        desc: "List assembled portal pages",
        path_params: [],
        body_params: [],
    },
    // ── correlation_service_processing ──────────────────────────────────────
    register_tool! {
        name: "correlation_service_process",
        method: Post,
        path: "/correlation/service/process",
        desc: "Process correlation service data",
        path_params: [],
        body_params: ["sourceId", "targetId", "relationType"],
    },
    // ── portal_assemble_surface ─────────────────────────────────────────────
    register_tool! {
        name: "portal_assemble_surface_widgets",
        method: Get,
        path: "/portal/assemble/surface/widgets",
        desc: "List portal surface widgets",
        path_params: [],
        body_params: [],
    },
    // ── processplatform_service_processing ──────────────────────────────────
    register_tool! {
        name: "processplatform_service_task_list",
        method: Get,
        path: "/processplatform/service/task/list",
        desc: "List process platform tasks",
        path_params: [],
        body_params: [],
    },
    // ── bbs_assemble_control ────────────────────────────────────────────────
    register_tool! {
        name: "bbs_assemble_topic_list",
        method: Get,
        path: "/bbs/assemble/topic/list",
        desc: "List assembled BBS topics",
        path_params: [],
        body_params: [],
    },
    // ── calendar_assemble_control ───────────────────────────────────────────
    register_tool! {
        name: "calendar_assemble_event_list",
        method: Get,
        path: "/calendar/assemble/event/list",
        desc: "List assembled calendar events",
        path_params: [],
        body_params: [],
    },
    // ── component_assemble_control ──────────────────────────────────────────
    register_tool! {
        name: "component_assemble_list",
        method: Get,
        path: "/component/assemble/list",
        desc: "List assembled components",
        path_params: [],
        body_params: [],
    },
    // ── jpush_assemble_control ──────────────────────────────────────────────
    register_tool! {
        name: "jpush_assemble_send",
        method: Post,
        path: "/jpush/assemble/send",
        desc: "Send push via assemble control",
        path_params: [],
        body_params: ["alias", "alert"],
    },
    // ── processplatform_core_entity ─────────────────────────────────────────
    register_tool! {
        name: "processplatform_core_definition_list",
        method: Get,
        path: "/processplatform/core/definition/list",
        desc: "List process platform core definitions",
        path_params: [],
        body_params: [],
    },
    // ── portal_core_entity ──────────────────────────────────────────────────
    register_tool! {
        name: "portal_core_page_list",
        method: Get,
        path: "/portal/core/page/list",
        desc: "List portal core pages",
        path_params: [],
        body_params: [],
    },
    // ── program_center_core_entity ──────────────────────────────────────────
    register_tool! {
        name: "program_center_core_list",
        method: Get,
        path: "/program/core/list",
        desc: "List program center core items",
        path_params: [],
        body_params: [],
    },
    // ── processplatform_core_express ────────────────────────────────────────
    register_tool! {
        name: "processplatform_core_express_task_list",
        method: Get,
        path: "/processplatform/core/express/task/list",
        desc: "List process platform express tasks",
        path_params: [],
        body_params: [],
    },
    // ── query_core_entity ───────────────────────────────────────────────────
    register_tool! {
        name: "query_core_list",
        method: Get,
        path: "/query/core/list",
        desc: "List query core entities",
        path_params: [],
        body_params: [],
    },
    // ── general_core_entity ─────────────────────────────────────────────────
    register_tool! {
        name: "general_core_list",
        method: Get,
        path: "/general/core/list",
        desc: "List general core entities",
        path_params: [],
        body_params: [],
    },
    // ── organization_core_entity ────────────────────────────────────────────
    register_tool! {
        name: "organization_core_unit_list",
        method: Get,
        path: "/organization/core/unit/list",
        desc: "List organization core units",
        path_params: [],
        body_params: [],
    },
    // ── cms_core_entity ─────────────────────────────────────────────────────
    register_tool! {
        name: "cms_core_article_list",
        method: Get,
        path: "/cms/core/article/list",
        desc: "List CMS core articles",
        path_params: [],
        body_params: [],
    },
    // ── query_assemble_designer ─────────────────────────────────────────────
    register_tool! {
        name: "query_assemble_designer_list",
        method: Get,
        path: "/query/assemble/designer/list",
        desc: "List query assemble designer items",
        path_params: [],
        body_params: [],
    },
    // ── query_assemble_surface ──────────────────────────────────────────────
    register_tool! {
        name: "query_assemble_surface_list",
        method: Get,
        path: "/query/assemble/surface/list",
        desc: "List query assemble surface items",
        path_params: [],
        body_params: [],
    },
    // ── console ─────────────────────────────────────────────────────────────
    register_tool! {
        name: "console_status",
        method: Get,
        path: "/console/status",
        desc: "Return console status",
        path_params: [],
        body_params: [],
    },
    // ── processplatform_assemble_surface ────────────────────────────────────
    register_tool! {
        name: "processplatform_assemble_surface_task_list",
        method: Get,
        path: "/processplatform/assemble/surface/task/list",
        desc: "List processplatform assemble surface tasks",
        path_params: [],
        body_params: [],
    },
    // ── bbs_core_entity ─────────────────────────────────────────────────────
    register_tool! {
        name: "bbs_core_topic_list",
        method: Get,
        path: "/bbs/core/topic/list",
        desc: "List BBS core topics",
        path_params: [],
        body_params: [],
    },
    // ── calendar_core_entity ────────────────────────────────────────────────
    register_tool! {
        name: "calendar_core_event_list",
        method: Get,
        path: "/calendar/core/event/list",
        desc: "List calendar core events",
        path_params: [],
        body_params: [],
    },
    // ── component_core_entity ───────────────────────────────────────────────
    register_tool! {
        name: "component_core_list",
        method: Get,
        path: "/component/core/list",
        desc: "List component core entities",
        path_params: [],
        body_params: [],
    },
    // ── file_core_entity ────────────────────────────────────────────────────
    register_tool! {
        name: "file_core_list",
        method: Get,
        path: "/file/core/list",
        desc: "List file core entities",
        path_params: [],
        body_params: [],
    },
    // ── attendance_core_entity ──────────────────────────────────────────────
    register_tool! {
        name: "attendance_core_list",
        method: Get,
        path: "/attendance/core/list",
        desc: "List attendance core records",
        path_params: [],
        body_params: [],
    },
    // ── cms_core_express ────────────────────────────────────────────────────
    register_tool! {
        name: "cms_core_express_article_list",
        method: Get,
        path: "/cms/core/express/article/list",
        desc: "List CMS core express articles",
        path_params: [],
        body_params: [],
    },
    // ── correlation_core_entity ─────────────────────────────────────────────
    register_tool! {
        name: "correlation_core_link_list",
        method: Get,
        path: "/correlation/core/link/list",
        desc: "List correlation core links",
        path_params: [],
        body_params: [],
    },
    // ── correlation_core_express ────────────────────────────────────────────
    register_tool! {
        name: "correlation_core_express_list",
        method: Get,
        path: "/correlation/core/express/list",
        desc: "List correlation core express items",
        path_params: [],
        body_params: [],
    },
    // ── hotpic_core_entity ──────────────────────────────────────────────────
    register_tool! {
        name: "hotpic_core_list",
        method: Get,
        path: "/hotpic/core/list",
        desc: "List hotpic core entities",
        path_params: [],
        body_params: [],
    },
    // ── jpush_core_entity ───────────────────────────────────────────────────
    register_tool! {
        name: "jpush_core_list",
        method: Get,
        path: "/jpush/core/list",
        desc: "List JPush core entities",
        path_params: [],
        body_params: [],
    },
    // ── meeting_core_entity ─────────────────────────────────────────────────
    register_tool! {
        name: "meeting_core_list",
        method: Get,
        path: "/meeting/core/list",
        desc: "List meeting core entities",
        path_params: [],
        body_params: [],
    },
    // ── message_core_entity ─────────────────────────────────────────────────
    register_tool! {
        name: "message_core_list",
        method: Get,
        path: "/message/core/list",
        desc: "List message core entities",
        path_params: [],
        body_params: [],
    },
    // ── organization_core_express ───────────────────────────────────────────
    register_tool! {
        name: "organization_core_express_list",
        method: Get,
        path: "/organization/core/express/list",
        desc: "List organization core express items",
        path_params: [],
        body_params: [],
    },
    // ── processplatform_assemble_bam ────────────────────────────────────────
    register_tool! {
        name: "processplatform_assemble_bam_list",
        method: Get,
        path: "/processplatform/assemble/bam/list",
        desc: "List processplatform BAM assemble items",
        path_params: [],
        body_params: [],
    },
    // ── processplatform_assemble_designer ───────────────────────────────────
    register_tool! {
        name: "processplatform_assemble_designer_list",
        method: Get,
        path: "/processplatform/assemble/designer/list",
        desc: "List processplatform assemble designer items",
        path_params: [],
        body_params: [],
    },
    // ── query_core_express ──────────────────────────────────────────────────
    register_tool! {
        name: "query_core_express_list",
        method: Get,
        path: "/query/core/express/list",
        desc: "List query core express items",
        path_params: [],
        body_params: [],
    },
    // ── query_service_processing ────────────────────────────────────────────
    register_tool! {
        name: "query_service_process",
        method: Post,
        path: "/query/service/process",
        desc: "Process a query service request",
        path_params: [],
        body_params: ["query", "params"],
    },
    // ── reset endpoints ─────────────────────────────────────────────────────
    register_tool! {
        name: "reset_check_credential",
        method: Get,
        path: "/reset/check/credential/{credential}",
        desc: "Check if credential is eligible for password reset",
        path_params: ["credential"],
        body_params: [],
    },
    register_tool! {
        name: "reset_check_password",
        method: Get,
        path: "/reset/check/password/{password}",
        desc: "Check password reset eligibility",
        path_params: ["password"],
        body_params: [],
    },
    register_tool! {
        name: "reset_code_credential",
        method: Post,
        path: "/reset/code/credential/{credential}",
        desc: "Request password reset code for credential",
        path_params: ["credential"],
        body_params: [],
    },
    register_tool! {
        name: "reset_code",
        method: Post,
        path: "/reset/code",
        desc: "Request password reset code",
        path_params: [],
        body_params: ["credential"],
    },
    register_tool! {
        name: "reset_check",
        method: Post,
        path: "/reset/check",
        desc: "Check reset code validity",
        path_params: [],
        body_params: ["credential", "code"],
    },
    register_tool! {
        name: "reset_set",
        method: Post,
        path: "/reset/set",
        desc: "Set new password with reset code",
        path_params: [],
        body_params: ["credential", "code", "newPassword"],
    },
    // ── auth extended endpoints ─────────────────────────────────────────────
    register_tool! {
        name: "authentication_two_factor",
        method: Post,
        path: "/authentication/two_factor",
        desc: "Two-factor authentication login",
        path_params: [],
        body_params: ["credential", "code"],
    },
    register_tool! {
        name: "authentication_safe_logout",
        method: Post,
        path: "/authentication/safe/logout",
        desc: "Securely logout and revoke all sessions",
        path_params: [],
        body_params: [],
    },
    register_tool! {
        name: "authentication_check_token",
        method: Post,
        path: "/authentication/check/token",
        desc: "Check token validity",
        path_params: [],
        body_params: ["token"],
    },
    register_tool! {
        name: "authentication_sso_encrypt",
        method: Post,
        path: "/authentication/sso/encrypt",
        desc: "Encrypt SSO token for single sign-on",
        path_params: [],
        body_params: ["client", "key", "credential"],
    },
    register_tool! {
        name: "authentication_sso",
        method: Post,
        path: "/authentication/sso",
        desc: "SSO login via token",
        path_params: [],
        body_params: ["client", "token"],
    },
    register_tool! {
        name: "authentication_switchuser",
        method: Post,
        path: "/authentication/switchuser",
        desc: "Admin switch user to another account",
        path_params: [],
        body_params: ["targetCredential"],
    },
];

// 合并静态路由与自动生成路由
include!("generated_routes.rs");

/// Assemble the full application router (all crate sub-routers + minimal middleware).
/// Extracted so integration tests can exercise every registered route.
pub async fn build_core_router(pool: Pool, security_state: SecurityState) -> Router {
    let session_manager = security_state.session_manager.clone();
    // B3：*_core_entity 的 handler 用 sea_orm ORM，需要独立 DatabaseConnection。
    let sea_orm_pool = shared::db::create_sea_orm_pool()
        .await
        .expect("B3: 创建 sea_orm 连接池失败（*_core_entity 接线必需）");
    Router::new()
        .merge(shared::router::router(pool.clone()))
        .merge(auth::router(
            pool.clone(),
            shared::rate_limit::RateLimiter::new(),
            session_manager.clone(),
        ))
        .merge(personal::router(pool.clone(), session_manager.clone()))
        .merge(cms_control::cms_control_router(pool.clone()))
        .merge(control::control_router(pool.clone()))
        .merge(personal_extend::personal_extend_router(
            pool.clone(),
            session_manager.clone(),
        ))
        .merge(express::router(pool.clone()))
        .merge(message::router(pool.clone()))
        .merge(calendar::router(pool.clone()))
        .merge(component::router(pool.clone()))
        .merge(file::router(pool.clone()))
        .merge(attendance::router(pool.clone()))
        .merge(correlation::router(pool.clone()))
        .merge(general::router(pool.clone()))
        .merge(hotpic::router(pool.clone()))
        .merge(jpush::router(pool.clone()))
        .merge(cms_express::router(pool.clone(), sea_orm_pool.clone()))
        .merge(cms_assemble_control::router(pool.clone()))
        .merge(process_express::router(pool.clone()))
        .merge(query_express::router(sea_orm_pool.clone()))
        .merge(base::router(pool.clone()))
        .merge(query_service::router(pool.clone()))
        .merge(process_bam::router(pool.clone()))
        .merge(process_surface::router(pool.clone()))
        .merge(file_assemble_control::router(pool.clone()))
        .merge(hotpic_assemble_control::router(pool.clone()))
        .merge(organization_assemble_express::router(pool.clone()))
        .merge(organization_assemble_control::router(pool.clone()))
        .merge(attendance_assemble_control::router(pool.clone()))
        .merge(general_assemble_control::router(pool.clone()))
        .merge(message_assemble_communicate::router(pool.clone()))
        .merge(correlation_service_processing::router(pool.clone()))
        .merge(processplatform_service_processing::router(pool.clone()))
        .merge(calendar_assemble_control::router(pool.clone()))
        .merge(component_assemble_control::router(pool.clone()))
        .merge(jpush_assemble_control::router(pool.clone()))
        .merge(processplatform_core_entity::router(sea_orm_pool.clone()))
        .merge(program_center_core_entity::router(pool.clone()))
        .merge(processplatform_core_express::router(pool.clone()))
        .merge(query_core_entity::router(pool.clone()))
        .merge(general_core_entity::router(sea_orm_pool.clone()))
        .merge(organization_core_entity::router(sea_orm_pool.clone()))
        .merge(cms_core_entity::router(sea_orm_pool.clone(), pool.clone()))
        .merge(processplatform_assemble_surface::router(pool.clone()))
        .merge(calendar_core_entity::router(sea_orm_pool.clone()))
        .merge(component_core_entity::router(pool.clone()))
        .merge(file_core_entity::router(sea_orm_pool.clone()))
        .merge(attendance_core_entity::router(sea_orm_pool.clone()))
        .merge(cms_core_express::router(pool.clone()))
        .merge(correlation_core_entity::router(sea_orm_pool.clone()))
        .merge(correlation_core_express::router(pool.clone()))
        .merge(hotpic_core_entity::router(sea_orm_pool.clone()))
        .merge(jpush_core_entity::router(sea_orm_pool.clone()))
        .merge(message_core_entity::router(sea_orm_pool.clone()))
        .merge(organization_core_express::router(pool.clone()))
        .merge(query_service_processing::router(pool.clone()))
        // CORS + security headers + trace，以及按请求身份生效的 RBAC：
        // 带 Session 的请求（主应用 /mcp）走与主应用相同的 authorize 门禁，
        // 不带 Session 的请求（stdio / API-key HTTP）保持本地信任开关。
        .layer(axum::middleware::from_fn_with_state(
            security_state.clone(),
            session_scoped_authorize,
        ))
        .layer(cors_middleware())
        .layer(axum::middleware::from_fn(security_headers_middleware))
        .layer(axum::middleware::from_fn(trace_middleware))
        .layer(axum::Extension(pool))
        .layer(axum::Extension(session_manager))
}

/// 仅在请求携带调用者 Session 时执行 RBAC。
///
/// 主应用 HTTP 子应用由 [`ToolBridge::call_tool_with_session`] 注入 Session，
/// 内部路由因此和主应用共用同一套权限注册表；stdio 与独立 HTTP（API key）
/// 传输没有 Session，走原有的本地信任开关（t131 B1+B2）。
pub(crate) async fn session_scoped_authorize(
    axum::extract::State(state): axum::extract::State<SecurityState>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    if request.extensions().get::<Session>().is_some() {
        return authorize_middleware(axum::extract::State(state), request, next).await;
    }
    next.run(request).await
}

/// Unfiltered registry (authoritative source for the catalog cross-check).
pub(crate) fn all_route_defs_for_test() -> Vec<RouteDef> {
    let mut all = ROUTE_DEFS.to_vec();
    all.extend_from_slice(GENERATED_ROUTE_DEFS);
    all
}

/// C2 — the MCP-visible surface is the curated allow-list, not the full HTTP
/// route set.  The internal router still serves every route ("未误伤端点");
/// only tool discovery/dispatch is converged.
fn all_route_defs() -> Vec<RouteDef> {
    all_route_defs_for_test()
        .into_iter()
        .filter(|r| crate::tool_catalog::is_curated(r.tool_name))
        .collect()
}

// ──────────────────────────────────────────────────────────────────────────────
// ToolBridge: owns the internal axum app and dispatches tool calls.
// ──────────────────────────────────────────────────────────────────────────────

pub struct ToolBridge {
    app: Router,
    route_map: HashMap<String, RouteDef>,
}

impl ToolBridge {
    /// Build a new ToolBridge from a database pool and session manager.
    /// The internal router carries the same middleware chain as the main app;
    /// requests that arrive with a caller Session are authorized exactly like
    /// the main app, while Session-less transports (stdio / API key) stay on
    /// the local trust switch.
    pub async fn new(pool: Pool, session_manager: SessionManager) -> Self {
        let security_state = SecurityState {
            session_manager,
            rate_limiter: shared::rate_limit::RateLimiter::new(),
            pool: pool.clone(),
        };

        let app = build_core_router(pool.clone(), security_state).await;

        let all_defs = all_route_defs();
        let route_map: HashMap<String, RouteDef> = all_defs
            .iter()
            .map(|r| (r.tool_name.to_string(), *r))
            .collect();

        Self { app, route_map }
    }

    /// Return the full tool catalog as MCP ListToolsResult.
    pub fn list_tools(&self) -> ListToolsResponse {
        let all_defs = all_route_defs();
        let tools: Vec<McpTool> = all_defs
            .iter()
            .map(|def| {
                let mut properties = HashMap::new();
                for &p in def.path_params {
                    properties.insert(
                        p,
                        ToolProperty {
                            typ: "string",
                            description: Some("URL path parameter"),
                        },
                    );
                }
                for &p in def.body_params {
                    properties.insert(
                        p,
                        ToolProperty {
                            typ: "string",
                            description: Some("Request body parameter"),
                        },
                    );
                }
                let required: Vec<&str> = def.path_params.to_vec();

                McpTool {
                    name: def.tool_name.to_string(),
                    description: def.description.to_string(),
                    input_schema: ToolInputSchema {
                        typ: "object",
                        properties,
                        required: if required.is_empty() {
                            None
                        } else {
                            Some(required)
                        },
                    },
                }
            })
            .collect();

        ListToolsResponse { tools }
    }

    /// Execute a tool call without a caller Session (stdio / API-key transport).
    /// Returns the raw axum response body as a text block.
    pub async fn call_tool(&self, params: ToolCallParams) -> Result<CallToolResponse, McpError> {
        self.call_tool_with_session(params, None).await
    }

    /// Execute a tool call carrying the caller's Session into the internal
    /// router, so per-route RBAC (admin / owner) applies exactly as it does on
    /// the main application (t131 B1+B2).
    pub async fn call_tool_with_session(
        &self,
        params: ToolCallParams,
        session: Option<Session>,
    ) -> Result<CallToolResponse, McpError> {
        let name = &params.name;
        let args = params.arguments;

        let def = self
            .route_map
            .get(name.as_str())
            .ok_or_else(|| McpError::invalid_request(format!("unknown tool: {}", name)))?;

        let mut path = def.path.to_string();

        // Substitute path parameters from args into the URL.
        let mut body_args = serde_json::Map::new();
        for (k, v) in args {
            if def.path_params.contains(&k.as_str()) {
                let encoded: String = urlencoding::encode(&v.to_string()).into();
                path = path.replace(&format!("{{{}}}", k), &encoded);
            } else {
                body_args.insert(k, v);
            }
        }

        // Build the axum Request.
        let method = def.method.as_axum();
        let body = if def.method == HttpMethod::Get {
            if !body_args.is_empty() {
                let qs: Vec<String> = body_args
                    .iter()
                    .map(|(k, v)| {
                        format!(
                            "{}={}",
                            urlencoding::encode(k),
                            urlencoding::encode(&v.to_string())
                        )
                    })
                    .collect();
                path = if path.contains('?') {
                    format!("{}&{}", path, qs.join("&"))
                } else {
                    format!("{}?{}", path, qs.join("&"))
                };
            }
            Body::empty()
        } else {
            let json = serde_json::to_vec(&serde_json::Value::Object(body_args))
                .map_err(|e| McpError::invalid_request(e.to_string()))?;
            Body::from(json)
        };

        let req_builder = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");

        let req_builder = if let Some(session) = session {
            req_builder.extension(session)
        } else {
            req_builder
        };

        let req = req_builder
            .body(body)
            .map_err(|e| McpError::invalid_request(e.to_string()))?;

        let response = self
            .app
            .clone()
            .oneshot(req)
            .await
            .map_err(|_| McpError::internal("tool dispatch failed"))?;

        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .map_err(|e| McpError::internal(e.to_string()))?;

        let body_text = String::from_utf8_lossy(&bytes).to_string();

        let is_error = !status.is_success();
        Ok(CallToolResponse {
            content: vec![ToolContent::Text {
                text: format!("HTTP {}:\n{}", status.as_u16(), body_text),
            }],
            is_error: Some(is_error),
        })
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// Error type
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpError {
    pub code: i32,
    pub message: String,
}

impl McpError {
    pub fn invalid_request(msg: impl Into<String>) -> Self {
        Self {
            code: -32600,
            message: msg.into(),
        }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            code: -32601,
            message: msg.into(),
        }
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            code: -32603,
            message: msg.into(),
        }
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// JSON-RPC 2.0 helpers (minimal MCP over stdio)
// ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcRequest {
    jsonrpc: String,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JsonRpcError {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
}

impl JsonRpcResponse {
    pub fn ok(id: Option<Value>, result: impl Serialize) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(serde_json::to_value(result).unwrap_or(serde_json::json!({}))),
            error: None,
        }
    }

    pub fn err(id: Option<Value>, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }

    pub fn into_json_value(self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::json!({}))
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// stdio transport: read line-delimited JSON-RPC from stdin, write to stdout.
// ──────────────────────────────────────────────────────────────────────────────

pub async fn run_stdio(bridge: Arc<ToolBridge>) -> anyhow::Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();

    // Send initialize response immediately.
    let init_notify = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": {"listChanged": false}
            },
            "serverInfo": {"name": "oa4rust-mcp", "version": "0.1.0"}
        }
    });
    let init_line = format!("{}\n", serde_json::to_string(&init_notify)?);
    stdout.write_all(init_line.as_bytes()).await?;
    stdout.flush().await?;

    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let req: JsonRpcRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(_) => {
                let err_resp = JsonRpcResponse::err(None, -32700, "Parse error");
                let err_line = format!("{}\n", serde_json::to_string(&err_resp)?);
                stdout.write_all(err_line.as_bytes()).await?;
                stdout.flush().await?;
                continue;
            }
        };

        let id = req.id.clone();
        let result = handle_json_rpc(&bridge, req).await;
        let resp = match result {
            Ok(r) => JsonRpcResponse::ok(id, r),
            Err(e) => JsonRpcResponse::err(id, e.code, e.message),
        };

        let resp_line = format!("{}\n", serde_json::to_string(&resp)?);
        stdout.write_all(resp_line.as_bytes()).await?;
        stdout.flush().await?;
    }

    Ok(())
}

async fn handle_json_rpc(bridge: &Arc<ToolBridge>, req: JsonRpcRequest) -> Result<Value, McpError> {
    match req.method.as_str() {
        "initialize" => Ok(serde_json::json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "oa4rust-mcp", "version": "0.1.0"}
        })),
        "tools/list" => Ok(serde_json::to_value(bridge.list_tools())
            .map_err(|e| McpError::internal(e.to_string()))?),
        "tools/call" => {
            let params = req
                .params
                .ok_or_else(|| McpError::invalid_request("missing params"))?
                .clone();
            let params: ToolCallParams = serde_json::from_value(params)
                .map_err(|e| McpError::invalid_request(e.to_string()))?;
            let resp = bridge.call_tool(params).await?;
            Ok(serde_json::to_value(resp).map_err(|e| McpError::internal(e.to_string()))?)
        }
        "shutdown" | "exit" => {
            std::process::exit(0);
        }
        _ => Err(McpError::not_found(format!(
            "method not found: {}",
            req.method
        ))),
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// A2（t180 / t188 ⑦）：tools/call 派发必须把调用者 Session 带进内部路由。
// ──────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod a2_session_dispatch {
    use super::*;
    use axum::Router;
    use axum::routing::get;
    use shared::session::{Session, SessionManager};

    /// 内部 handler 直接观察请求扩展：有 Session 回显身份，没有则明确报无。
    async fn echo_session(req: axum::extract::Request) -> String {
        match req.extensions().get::<Session>() {
            Some(session) => format!("session:{}", session.person_unique),
            None => "no-session".to_string(),
        }
    }

    fn bridge() -> ToolBridge {
        let app = Router::new().route("/__a2_echo", get(echo_session));
        let def = RouteDef {
            tool_name: "a2_echo",
            method: HttpMethod::Get,
            path: "/__a2_echo",
            description: "A2 session echo",
            path_params: &[],
            body_params: &[],
        };
        ToolBridge {
            app,
            route_map: HashMap::from([("a2_echo".to_string(), def)]),
        }
    }

    fn text_of(resp: &CallToolResponse) -> &str {
        match &resp.content[0] {
            ToolContent::Text { text } => text,
        }
    }

    /// RED（修前）：`call_tool_with_session` 不附 `Extension<Session>`，内部路由拿到的是
    /// 无身份请求，per-route RBAC 退化为匿名 → handler 读到 "no-session"。
    /// GREEN：带 Session 派发必须让 handler 读到同一身份；`call_tool`（stdio/API-key）
    /// 保持显式无 Session，不得伪造。
    #[tokio::test]
    async fn mcp_tools_call_attaches_caller_session() {
        let session_manager = SessionManager::new();
        let session = session_manager
            .create_session("a2-user".to_string(), "a2-token".to_string())
            .await
            .expect("内存会话创建不应失败");
        let params = ToolCallParams {
            name: "a2_echo".to_string(),
            arguments: HashMap::new(),
        };

        let with_session = bridge()
            .call_tool_with_session(params.clone(), Some(session))
            .await
            .expect("带 Session 派发应成功");
        assert!(
            text_of(&with_session).contains("session:a2-user"),
            "内部请求必须携带调用者 Session，实际: {}",
            text_of(&with_session)
        );

        let without_session = bridge()
            .call_tool(params)
            .await
            .expect("无 Session 派发应成功");
        assert!(
            text_of(&without_session).contains("no-session"),
            "stdio/API-key 路径不得伪造 Session，实际: {}",
            text_of(&without_session)
        );
    }
}
