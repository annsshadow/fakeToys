// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use deadpool_postgres::tokio_postgres::{Config, NoTls};
use deadpool_postgres::{Manager, Pool};
use serde_json::json;
use shared::response::ActionResult;
use tower::util::ServiceExt;

fn build_test_pool() -> Pool {
    let mgr = Manager::new(Config::new(), NoTls);
    Pool::builder(mgr).max_size(1).build().unwrap()
}

#[test]
fn test_action_result_success_serialization() {
    let result: ActionResult<serde_json::Value> =
        ActionResult::success(json!({"count": 2, "data": []}));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["type"], "success");
    assert!(json["data"].is_object());
}

#[tokio::test]
async fn test_get_control_config_route() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/calendar_assemble_control/get/control/config")
                .method(Method::GET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn test_list_control_calendars_route() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/calendar_assemble_control/list/control/calendars")
                .method(Method::GET)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn test_update_control_config_route() {
    let pool = build_test_pool();
    let app = crate::router(pool);

    let req_body =
        serde_json::to_string(&json!({"enabled": true, "defaultTimeZone": "UTC+0"})).unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .uri("/calendar_assemble_control/update/control/config")
                .method(Method::GET)
                .header("content-type", "application/json")
                .body(Body::from(req_body))
                .unwrap(),
        )
        .await
        .unwrap();

    // 全局配置写收 admin 门：无会话先于读库回 401（而非原先无门的 500）。
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_update_control_config_non_admin_forbidden() {
    use axum::extract::Extension;
    let pool = build_test_pool();
    let sess = shared::testing::test_session("cal-cc-nonadmin");
    let r = crate::update_control_config(
        Extension(pool),
        Some(Extension(sess)),
        axum::extract::Json(json!({"enabled": true, "defaultTimeZone": "UTC+8"})),
    )
    .await;
    assert!(
        matches!(r, Err(shared::error::AppError::Forbidden)),
        "非 admin 写全局日历配置必须 403"
    );
}

// ───────────── plan002 U2：新端点路由存在性（mock pool，断言非 404）─────────────

async fn hit_route(method: Method, uri: &str, body: Option<&str>) -> StatusCode {
    let pool = build_test_pool();
    let app = crate::router(pool);
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let req = builder
        .body(Body::from(body.unwrap_or("").to_string()))
        .unwrap();
    app.oneshot(req).await.unwrap().status()
}

fn assert_registered(status: StatusCode) {
    // 路由已注册（mock pool 下非 404；无会话的受保护路由返回 500，亦非 404）
    assert_ne!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn route_calendar_create() {
    assert_registered(
        hit_route(
            Method::POST,
            "/calendar_assemble_control/calendar",
            Some("{}"),
        )
        .await,
    );
}
#[tokio::test]
async fn route_calendar_follow_get() {
    assert_registered(
        hit_route(
            Method::GET,
            "/calendar_assemble_control/calendar/follow/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_calendar_follow_cancel() {
    assert_registered(
        hit_route(
            Method::GET,
            "/calendar_assemble_control/calendar/follow/x/cancel",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_calendar_ismanager_calendar() {
    assert_registered(
        hit_route(
            Method::GET,
            "/calendar_assemble_control/calendar/ismanager/calendar/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_calendar_list_filter() {
    assert_registered(
        hit_route(
            Method::PUT,
            "/calendar_assemble_control/calendar/list/filter",
            Some("{}"),
        )
        .await,
    );
}
#[tokio::test]
async fn route_calendar_manager_list_with_person() {
    assert_registered(
        hit_route(
            Method::GET,
            "/calendar_assemble_control/calendar/manager/list/with/person/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_calendar_delete() {
    assert_registered(
        hit_route(
            Method::DELETE,
            "/calendar_assemble_control/calendar/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_event_create() {
    assert_registered(
        hit_route(
            Method::POST,
            "/calendar_assemble_control/event",
            Some("{}"),
        )
        .await,
    );
}
#[tokio::test]
async fn route_event_delete_after() {
    assert_registered(
        hit_route(
            Method::DELETE,
            "/calendar_assemble_control/event/after/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_event_delete_all() {
    assert_registered(
        hit_route(
            Method::DELETE,
            "/calendar_assemble_control/event/all/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_event_list_filter() {
    assert_registered(
        hit_route(
            Method::PUT,
            "/calendar_assemble_control/event/list/filter",
            Some("{}"),
        )
        .await,
    );
}
#[tokio::test]
async fn route_event_rfc() {
    assert_registered(
        hit_route(
            Method::GET,
            "/calendar_assemble_control/event/rfc/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_message_create() {
    assert_registered(
        hit_route(
            Method::POST,
            "/calendar_assemble_control/message",
            Some("{}"),
        )
        .await,
    );
}
#[tokio::test]
async fn route_setting_create() {
    assert_registered(
        hit_route(
            Method::POST,
            "/calendar_assemble_control/setting",
            Some("{}"),
        )
        .await,
    );
}
#[tokio::test]
async fn route_setting_get_by_code() {
    assert_registered(
        hit_route(
            Method::GET,
            "/calendar_assemble_control/setting/code/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_setting_get() {
    assert_registered(
        hit_route(
            Method::GET,
            "/calendar_assemble_control/setting/x",
            None,
        )
        .await,
    );
}
#[tokio::test]
async fn route_test_1() {
    assert_registered(hit_route(Method::GET, "/calendar_assemble_control/test/1", None).await);
}

// ───────────── plan002 U2：真实 DB 集成测试（DB 可用时执行，含清理）─────────────

#[tokio::test]
async fn real_calendar_get_and_setting_by_code() {
    if !shared::testing::is_db_available().await {
        return;
    }
    let pool = shared::testing::test_pool();
    let client = pool.get().await.expect("db");

    let cal_id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO cal_calendar (id, name, type, is_public, status, createor, create_time) \
             VALUES ($1, 'u2test', 'PERSONAL', false, 'OPEN', 'u2tester', NOW())",
            &[&cal_id],
        )
        .await
        .unwrap();

    let code = format!("u2code_{}", &cal_id[..8]);
    client
        .execute(
            "INSERT INTO cal_setting (id, code, name, value, order_no, create_time) \
             VALUES ($1, $2, 'u2s', 'v', 0, NOW())",
            &[&cal_id, &code],
        )
        .await
        .unwrap();

    let app = crate::router(pool);
    // 读日历（O9：calendar_get 加归属闸——注入 owner 会话，验证本人 200）
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/calendar_assemble_control/calendar/{}",
                    cal_id
                ))
                .extension(shared::testing::test_session("u2tester"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["data"]["id"], cal_id);

    // 按 code 查设置
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/calendar_assemble_control/setting/code/{}",
                    code
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 清理
    let _ = client
        .execute("DELETE FROM cal_setting WHERE id = $1", &[&cal_id])
        .await;
    let _ = client
        .execute("DELETE FROM cal_calendar WHERE id = $1", &[&cal_id])
        .await;
}

/// O10 族②证据：`{}` 空体曾无校验直打 DB 撞 uq_cal_setting_code（23505 → 500）。
/// 修复后：空 code → 400 且错误信息指认字段（请求校验挡住，不进 DB）。
#[tokio::test]
async fn o10_setting_create_empty_body_400_names_code() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    let pool = shared::testing::test_pool();
    let sess = shared::testing::test_session("o10-calendar");
    let res = crate::u2::setting_create(
        axum::extract::Extension(pool),
        Some(axum::extract::Extension(sess)),
        axum::extract::Json(serde_json::json!({})),
    )
    .await;
    match res {
        Err(shared::error::AppError::BadRequest(msg)) => {
            assert!(
                msg.contains("code"),
                "错误信息须指认 code 字段，实收: {msg}"
            )
        }
        other => panic!(
            "空体必须 400 BadRequest，实收: {}",
            match &other {
                Err(e) => format!("{e:?}"),
                Ok(_) => "Ok(200)".to_string(),
            }
        ),
    }
}

// ───────────── t14：留言读端 GET /calendar_assemble_control/message/list ─────────────

#[tokio::test]
async fn route_message_list_requires_session() {
    let status = hit_route(Method::GET, "/calendar_assemble_control/message/list", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "留言列表必须带会话门");
}

#[tokio::test]
async fn message_create_then_list_roundtrip_only_owner() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    use axum::extract::{Extension, Json};

    const OWNER: &str = "t14-cal-msg-owner";
    const OTHER: &str = "t14-cal-msg-other";
    let pool = shared::testing::test_pool();
    let c = pool.get().await.expect("db");
    let persons = vec![OWNER.to_string(), OTHER.to_string()];
    c.execute(
        "DELETE FROM cal_message WHERE person = ANY($1)",
        &[&persons],
    )
    .await
    .unwrap();

    let created = crate::u2::message_create(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session(OWNER))),
        Json(json!({"calendarId": "t14-cal", "title": "t14 留言", "body": "hello"})),
    )
    .await
    .expect("创建留言必须成功");
    let created_id = created.0.data.as_ref().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let mine = crate::u2::message_list(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session(OWNER))),
    )
    .await
    .expect("本人读留言必须成功");
    let mine_rows = mine
        .0
        .data
        .as_ref()
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let row = mine_rows
        .iter()
        .find(|r| r["id"].as_str() == Some(created_id.as_str()))
        .expect("本人必须读到自己刚建的留言");
    assert_eq!(row["title"].as_str(), Some("t14 留言"));
    assert_eq!(row["body"].as_str(), Some("hello"));
    assert_eq!(row["person"].as_str(), Some(OWNER));
    assert!(
        row["createTime"].is_string(),
        "createTime 必须是渲染后的时间字符串: {row}"
    );

    let others = crate::u2::message_list(
        Extension(pool.clone()),
        Some(Extension(shared::testing::test_session(OTHER))),
    )
    .await
    .expect("他人读留言必须成功");
    let other_rows = others
        .0
        .data
        .as_ref()
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        other_rows
            .iter()
            .all(|r| r["id"].as_str() != Some(created_id.as_str())),
        "他人会话不得读到本人留言: {other_rows:?}"
    );

    c.execute(
        "DELETE FROM cal_message WHERE person = ANY($1)",
        &[&persons],
    )
    .await
    .unwrap();
}
