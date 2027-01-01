// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 安全审计回归测试（2026-10-13 二轮复核）：
//! calendar 属主资源越权修复——CAL_CALENDAR 的 update/remove 此前任一登录用户可
//! 改关他人日历（createor 列存在但无校验）；create 的 createor 原取客户端值
//! （可伪造归属），改取会话登录人。
//!
//! 属主门禁需先查库取 createor，故 DB 门控：有库时种真实行断言非属主 403、
//! 属主放行、create 属主取会话；无库时跳过（与 meeting_assemble_control u2 先例一致）。
#[cfg(test)]
#[allow(clippy::module_inception)]
mod security_gate_tests {
    use axum::extract::Extension;
    use shared::error::AppError;

    use crate::{
        CreateCalendarRequest, CreateEventRequest, DeleteCalendarRequest, DeleteEventRequest,
        UpdateCalendarRequest, UpdateEventRequest, calendar_create, calendar_get, calendar_remove,
        calendar_update, event_create, event_list, event_remove, event_update,
    };

    fn build_session(person_unique: &str) -> shared::session::Session {
        shared::testing::test_session(person_unique)
    }

    #[tokio::test]
    async fn calendar_writes_require_owner() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): calendar_writes_require_owner");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();

        let cal_id = uuid::Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO CAL_CALENDAR (id, name, type, target, color, createor, is_public, status) \
                 VALUES ($1, 'sec-gate', 'PERSON', 'person', '#000', 'u-owner', false, 'OPEN')",
                &[&cal_id],
            )
            .await
            .unwrap();

        // 非属主 → 404（t155 起私有日历把「存在但无权」折叠成 NotFound 防枚举；
        // 断言仍是精确错误变体，强度不放宽）。
        assert!(
            matches!(
                calendar_update(
                    Extension(pool.clone()),
                    Extension(build_session("u-other")),
                    axum::Json(UpdateCalendarRequest {
                        id: Some(cal_id.clone()),
                        name: Some("hijack".to_string()),
                        calendar_type: None,
                        target: None,
                        color: None,
                        description: None,
                        is_public: None,
                    })
                )
                .await,
                Err(AppError::NotFound)
            ),
            "calendar_update 非属主必须 404（原 403，t155 统一防枚举）"
        );
        assert!(
            matches!(
                calendar_remove(
                    Extension(pool.clone()),
                    Extension(build_session("u-other")),
                    axum::Json(DeleteCalendarRequest {
                        id: Some(cal_id.clone())
                    })
                )
                .await,
                Err(AppError::NotFound)
            ),
            "calendar_remove 非属主必须 404（原 403，t155 统一防枚举）"
        );

        // 属主 → 放行（不落 403）
        assert!(
            !matches!(
                calendar_update(
                    Extension(pool.clone()),
                    Extension(build_session("u-owner")),
                    axum::Json(UpdateCalendarRequest {
                        id: Some(cal_id.clone()),
                        name: Some("own".to_string()),
                        calendar_type: None,
                        target: None,
                        color: None,
                        description: None,
                        is_public: None,
                    })
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "calendar_update 属主不得 403"
        );

        // create 属主来源 = 会话登录人
        let res = calendar_create(
            Extension(pool.clone()),
            Some(Extension(build_session("u-owner"))),
            axum::Json(CreateCalendarRequest {
                name: Some("c".to_string()),
                calendar_type: Some("PERSON".to_string()),
                target: None,
                color: None,
                description: None,
                source: None,
                createor: None,
                is_public: None,
            }),
        )
        .await;
        if let Ok(json_res) = res {
            assert_eq!(
                json_res.0.data.as_ref().unwrap().createor,
                "u-owner",
                "calendar_create 属主必须取会话登录人"
            );
        }

        client
            .execute("DELETE FROM CAL_CALENDAR WHERE id = $1", &[&cal_id])
            .await
            .unwrap();
    }

    // ──────────────────────────────────────────────────────────────────────
    // t155：属主/可见性统一修复的 RED 回归（修复前失败，修复后 GREEN）
    // RED 名对应 t172 验收卡 C 节：calendar.foreignPrivate.uniform404、
    // calendar.legacyNullOwner.denied、calendar.eventCreate.rejectForeignCalendar、
    // calendar.eventList.closedOrMissing.404、calendar.eventList.privateVisibilityFiltered、
    // calendar.statusWhitelist、calendar.target.foreignRejected、
    // calendar.eventList.paginationCapped / calendar.list.paginationCap。
    // ──────────────────────────────────────────────────────────────────────

    async fn ensure_admin(client: &deadpool_postgres::Client) {
        shared::testing::upsert_fixture_person(client, "t155-admin", "t155-admin", "t155 admin")
            .await;
        client
            .execute(
                "INSERT INTO auth_role (id, name) VALUES ('role-t155-admin', 'admin') \
                 ON CONFLICT (id) DO UPDATE SET name = 'admin', deleted_at = NULL, disable = false",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_unit (id, name, level) VALUES ('unit-t155', 't155', 0) \
                 ON CONFLICT (id) DO NOTHING",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                 VALUES ('t155-admin', 'role-t155-admin', 'unit-t155') ON CONFLICT DO NOTHING",
                &[],
            )
            .await
            .unwrap();
    }

    async fn seed_calendar(
        client: &deadpool_postgres::Client,
        id: &str,
        createor: &str,
        is_public: bool,
        status: &str,
        deleted: bool,
    ) {
        client
            .execute(
                "INSERT INTO CAL_CALENDAR (id, name, type, target, color, createor, is_public, status, deleted_at) \
                 VALUES ($1, 't155', 'PERSON', 'person', '#000', $2, $3, $4, CASE WHEN $5 THEN NOW() ELSE NULL END)",
                &[&id, &createor, &is_public, &status, &deleted],
            )
            .await
            .unwrap();
    }

    async fn seed_event(
        client: &deadpool_postgres::Client,
        id: &str,
        calendar_id: &str,
        createor: &str,
        visibility: &str,
    ) {
        client
            .execute(
                "INSERT INTO CAL_EVENT (id, calendar_id, title, start_time, end_time, all_day, visibility, status, createor) \
                 VALUES ($1, $2, $1, '2026-01-01 10:00:00', '2026-01-01 11:00:00', false, $3, 'OPEN', $4)",
                &[&id, &calendar_id, &visibility, &createor],
            )
            .await
            .unwrap();
    }

    async fn cleanup_calendars(client: &deadpool_postgres::Client, ids: &[&str]) {
        for id in ids {
            client
                .execute("DELETE FROM CAL_EVENT WHERE calendar_id = $1", &[id])
                .await
                .unwrap();
            client
                .execute("DELETE FROM CAL_CALENDAR WHERE id = $1", &[id])
                .await
                .unwrap();
        }
    }

    fn req_calendar(name: &str, target: Option<&str>) -> CreateCalendarRequest {
        CreateCalendarRequest {
            name: Some(name.to_string()),
            calendar_type: Some("PERSON".to_string()),
            target: target.map(str::to_string),
            color: None,
            description: None,
            source: None,
            createor: None,
            is_public: None,
        }
    }

    fn req_update_calendar(id: &str, target: Option<&str>) -> UpdateCalendarRequest {
        UpdateCalendarRequest {
            id: Some(id.to_string()),
            name: None,
            calendar_type: None,
            target: target.map(str::to_string),
            color: None,
            description: None,
            is_public: None,
        }
    }

    fn req_event(calendar_id: &str) -> CreateEventRequest {
        CreateEventRequest {
            calendar_id: Some(calendar_id.to_string()),
            title: Some("t155-event".to_string()),
            content: None,
            location: None,
            start_time: Some("2026-01-01 10:00:00".to_string()),
            end_time: Some("2026-01-01 11:00:00".to_string()),
            all_day: None,
            visibility: None,
            createor: None,
        }
    }

    fn req_update_event(id: &str) -> UpdateEventRequest {
        UpdateEventRequest {
            id: Some(id.to_string()),
            title: None,
            content: None,
            location: None,
            start_time: None,
            end_time: None,
            all_day: None,
            visibility: None,
            status: None,
        }
    }

    fn event_titles(
        res: Result<
            axum::Json<shared::response::ActionResult<Vec<crate::CalendarEvent>>>,
            AppError,
        >,
    ) -> Vec<String> {
        res.expect("event_list 应成功")
            .0
            .data
            .expect("event_list 缺 data")
            .into_iter()
            .map(|e| e.title)
            .collect()
    }

    #[tokio::test]
    async fn calendar_read_uniform_404_and_public_anonymous() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): calendar_read_uniform_404_and_public_anonymous");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        ensure_admin(&client).await;

        let private = uuid::Uuid::new_v4().to_string();
        let public = uuid::Uuid::new_v4().to_string();
        let closed = uuid::Uuid::new_v4().to_string();
        let deleted = uuid::Uuid::new_v4().to_string();
        seed_calendar(&client, &private, "t155-alice", false, "OPEN", false).await;
        seed_calendar(&client, &public, "t155-bob", true, "OPEN", false).await;
        seed_calendar(&client, &closed, "t155-alice", false, "CLOSED", false).await;
        seed_calendar(&client, &deleted, "t155-alice", false, "OPEN", true).await;

        let get = |who: Option<&str>, id: String| {
            let pool = pool.clone();
            let who = who.map(|w| Extension(build_session(w)));
            async move { calendar_get(Extension(pool), who, axum::extract::Path(id)).await }
        };

        assert!(get(None, public.clone()).await.is_ok(), "公开日历匿名可读");
        assert!(
            matches!(
                get(None, private.clone()).await,
                Err(AppError::Unauthorized)
            ),
            "私有日历无会话须 401"
        );
        let missing = uuid::Uuid::new_v4().to_string();
        for id in [
            private.clone(),
            closed.clone(),
            deleted.clone(),
            missing.clone(),
        ] {
            assert!(
                matches!(
                    get(Some("t155-bob"), id.clone()).await,
                    Err(AppError::NotFound)
                ),
                "非属主/缺失/关闭/软删须统一 404: {id}"
            );
        }
        assert!(
            get(Some("t155-alice"), private.clone()).await.is_ok(),
            "属主可读"
        );
        assert!(
            get(Some("t155-admin"), private.clone()).await.is_ok(),
            "admin 可读"
        );

        cleanup_calendars(&client, &[&private, &public, &closed, &deleted]).await;
    }

    #[tokio::test]
    async fn calendar_shared_target_can_read_detail_and_events() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): calendar_shared_target_can_read_detail_and_events");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        ensure_admin(&client).await;

        let shared = uuid::Uuid::new_v4().to_string();
        let foreign = uuid::Uuid::new_v4().to_string();
        let event = uuid::Uuid::new_v4().to_string();
        client
            .execute(
                "INSERT INTO CAL_CALENDAR (id, name, type, target, color, createor, is_public, status) \
                 VALUES ($1, 't159-shared', 'PERSON', 't155-target', '#000', 't155-admin', false, 'OPEN'), \
                        ($2, 't159-foreign', 'PERSON', 't155-other', '#000', 't155-admin', false, 'OPEN')",
                &[&shared, &foreign],
            )
            .await
            .unwrap();
        seed_event(&client, &event, &shared, "t155-admin", "PUBLIC").await;

        let get = |who: String, id: String| {
            let pool = pool.clone();
            async move {
                calendar_get(
                    Extension(pool),
                    Some(Extension(build_session(&who))),
                    axum::extract::Path(id),
                )
                .await
            }
        };
        let list = |who: String, id: String| {
            let pool = pool.clone();
            async move {
                event_list(
                    Extension(pool),
                    Some(Extension(build_session(&who))),
                    axum::extract::Path(id),
                    axum::extract::Query(Default::default()),
                )
                .await
            }
        };

        assert!(
            get("t155-target".to_string(), shared.clone()).await.is_ok(),
            "target 共享可读详情"
        );
        assert!(
            list("t155-target".to_string(), shared.clone())
                .await
                .is_ok(),
            "target 共享可读事件"
        );
        assert!(
            matches!(
                get("t155-target".to_string(), foreign.clone()).await,
                Err(AppError::NotFound)
            ),
            "非共享私有日历仍须 404"
        );
        assert!(
            matches!(
                calendar_update(
                    Extension(pool.clone()),
                    Extension(build_session("t155-target")),
                    axum::Json(req_update_calendar(&shared, None))
                )
                .await,
                Err(AppError::Forbidden) | Err(AppError::NotFound)
            ),
            "共享 target 可读但不可写（私有目标日历按防枚举折叠 404）"
        );

        cleanup_calendars(&client, &[&shared, &foreign]).await;
    }

    #[tokio::test]
    async fn calendar_writes_legacy_owner_and_public_scope() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): calendar_writes_legacy_owner_and_public_scope");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        ensure_admin(&client).await;

        let legacy = uuid::Uuid::new_v4().to_string();
        let private = uuid::Uuid::new_v4().to_string();
        let public = uuid::Uuid::new_v4().to_string();
        seed_calendar(&client, &legacy, "", false, "OPEN", false).await;
        seed_calendar(&client, &private, "t155-alice", false, "OPEN", false).await;
        seed_calendar(&client, &public, "t155-alice", true, "OPEN", false).await;

        let bob = build_session("t155-bob");
        assert!(
            matches!(
                calendar_update(
                    Extension(pool.clone()),
                    Extension(bob.clone()),
                    axum::Json(req_update_calendar(&legacy, None))
                )
                .await,
                Err(AppError::NotFound)
            ),
            "空属主遗留行非 admin 不得改"
        );
        assert!(
            matches!(
                calendar_remove(
                    Extension(pool.clone()),
                    Extension(bob.clone()),
                    axum::Json(DeleteCalendarRequest {
                        id: Some(legacy.clone())
                    })
                )
                .await,
                Err(AppError::NotFound)
            ),
            "空属主遗留行非 admin 不得删"
        );
        assert!(
            calendar_update(
                Extension(pool.clone()),
                Extension(build_session("t155-admin")),
                axum::Json(req_update_calendar(&legacy, None))
            )
            .await
            .is_ok(),
            "admin 可改遗留行"
        );
        assert!(
            matches!(
                calendar_update(
                    Extension(pool.clone()),
                    Extension(bob.clone()),
                    axum::Json(req_update_calendar(&private, None))
                )
                .await,
                Err(AppError::NotFound)
            ),
            "私有非属主须 404"
        );
        assert!(
            matches!(
                calendar_update(
                    Extension(pool.clone()),
                    Extension(bob.clone()),
                    axum::Json(req_update_calendar(&public, None))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "公开日历非属主写须 403"
        );

        cleanup_calendars(&client, &[&legacy, &private, &public]).await;
    }

    #[tokio::test]
    async fn event_create_requires_calendar_write() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): event_create_requires_calendar_write");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();

        let private = uuid::Uuid::new_v4().to_string();
        let public = uuid::Uuid::new_v4().to_string();
        let closed = uuid::Uuid::new_v4().to_string();
        seed_calendar(&client, &private, "t155-alice", false, "OPEN", false).await;
        seed_calendar(&client, &public, "t155-bob", true, "OPEN", false).await;
        seed_calendar(&client, &closed, "t155-alice", false, "CLOSED", false).await;
        let missing = uuid::Uuid::new_v4().to_string();

        let alice = build_session("t155-alice");
        let bob = build_session("t155-bob");
        assert!(
            event_create(
                Extension(pool.clone()),
                Some(Extension(alice.clone())),
                axum::Json(req_event(&private))
            )
            .await
            .is_ok(),
            "属主可建事件"
        );
        assert!(
            matches!(
                event_create(
                    Extension(pool.clone()),
                    Some(Extension(alice.clone())),
                    axum::Json(req_event(&public))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "公开日历非属主建事件须 403"
        );
        for id in [private.clone(), closed.clone(), missing.clone()] {
            assert!(
                matches!(
                    event_create(
                        Extension(pool.clone()),
                        Some(Extension(bob.clone())),
                        axum::Json(req_event(&id))
                    )
                    .await,
                    Err(AppError::NotFound)
                ),
                "外部/关闭/缺失日历建事件须 404: {id}"
            );
        }
        assert!(
            event_create(
                Extension(pool.clone()),
                Some(Extension(bob.clone())),
                axum::Json(req_event(&public))
            )
            .await
            .is_ok(),
            "属主可建事件（公开日历）"
        );

        cleanup_calendars(&client, &[&private, &public, &closed]).await;
    }

    #[tokio::test]
    async fn event_list_scope_and_visibility() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): event_list_scope_and_visibility");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();

        let private = uuid::Uuid::new_v4().to_string();
        let public = uuid::Uuid::new_v4().to_string();
        let closed = uuid::Uuid::new_v4().to_string();
        let deleted = uuid::Uuid::new_v4().to_string();
        seed_calendar(&client, &private, "t155-alice", false, "OPEN", false).await;
        seed_calendar(&client, &public, "t155-bob", true, "OPEN", false).await;
        seed_calendar(&client, &closed, "t155-alice", false, "CLOSED", false).await;
        seed_calendar(&client, &deleted, "t155-alice", false, "OPEN", true).await;

        let ev_private = uuid::Uuid::new_v4().to_string();
        let ev_priv_in_pub = uuid::Uuid::new_v4().to_string();
        let ev_public = uuid::Uuid::new_v4().to_string();
        seed_event(&client, &ev_private, &private, "t155-alice", "PUBLIC").await;
        seed_event(&client, &ev_priv_in_pub, &public, "t155-alice", "PRIVATE").await;
        seed_event(&client, &ev_public, &public, "t155-bob", "PUBLIC").await;

        let missing = uuid::Uuid::new_v4().to_string();
        for id in [closed.clone(), deleted.clone(), missing.clone()] {
            assert!(
                matches!(
                    event_list(
                        Extension(pool.clone()),
                        Some(Extension(build_session("t155-bob"))),
                        axum::extract::Path(id.clone()),
                        axum::extract::Query(Default::default()),
                    )
                    .await,
                    Err(AppError::NotFound)
                ),
                "关闭/软删/缺失日历事件列表须 404: {id}"
            );
        }
        assert!(
            matches!(
                event_list(
                    Extension(pool.clone()),
                    Some(Extension(build_session("t155-bob"))),
                    axum::extract::Path(private.clone()),
                    axum::extract::Query(Default::default()),
                )
                .await,
                Err(AppError::NotFound)
            ),
            "私有日历非属主事件列表须 404"
        );

        let anon = event_titles(
            event_list(
                Extension(pool.clone()),
                None,
                axum::extract::Path(public.clone()),
                axum::extract::Query(Default::default()),
            )
            .await,
        );
        assert_eq!(anon, vec![ev_public.clone()], "匿名只见 PUBLIC 事件");

        let carol = event_titles(
            event_list(
                Extension(pool.clone()),
                Some(Extension(build_session("t155-carol"))),
                axum::extract::Path(public.clone()),
                axum::extract::Query(Default::default()),
            )
            .await,
        );
        assert_eq!(carol, vec![ev_public.clone()], "非属主不见 PRIVATE 事件");

        let owner = event_titles(
            event_list(
                Extension(pool.clone()),
                Some(Extension(build_session("t155-bob"))),
                axum::extract::Path(public.clone()),
                axum::extract::Query(Default::default()),
            )
            .await,
        );
        assert!(
            owner.contains(&ev_priv_in_pub) && owner.contains(&ev_public),
            "日历属主可见全部事件"
        );

        let creator = event_titles(
            event_list(
                Extension(pool.clone()),
                Some(Extension(build_session("t155-alice"))),
                axum::extract::Path(public.clone()),
                axum::extract::Query(Default::default()),
            )
            .await,
        );
        assert!(
            creator.contains(&ev_priv_in_pub),
            "事件创建者可见自己的 PRIVATE 事件"
        );

        cleanup_calendars(&client, &[&private, &public, &closed, &deleted]).await;
    }

    #[tokio::test]
    async fn event_update_requires_calendar_and_whitelist() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): event_update_requires_calendar_and_whitelist");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        ensure_admin(&client).await;

        let cal = uuid::Uuid::new_v4().to_string();
        seed_calendar(&client, &cal, "t155-alice", false, "OPEN", false).await;
        let ev_legacy = uuid::Uuid::new_v4().to_string();
        let ev_alice = uuid::Uuid::new_v4().to_string();
        seed_event(&client, &ev_legacy, &cal, "", "PUBLIC").await;
        seed_event(&client, &ev_alice, &cal, "t155-alice", "PUBLIC").await;

        assert!(
            matches!(
                event_update(
                    Extension(pool.clone()),
                    Extension(build_session("t155-bob")),
                    axum::Json(req_update_event(&ev_legacy))
                )
                .await,
                Err(AppError::NotFound)
            ),
            "私有日历非属主改事件须 404"
        );
        assert!(
            matches!(
                event_update(
                    Extension(pool.clone()),
                    Extension(build_session("t155-alice")),
                    axum::Json(req_update_event(&ev_legacy))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "空属主事件仅 admin 可改"
        );
        assert!(
            event_update(
                Extension(pool.clone()),
                Extension(build_session("t155-admin")),
                axum::Json(req_update_event(&ev_legacy))
            )
            .await
            .is_ok(),
            "admin 可改空属主事件"
        );

        let mut bad_status = req_update_event(&ev_alice);
        bad_status.status = Some("HACK".to_string());
        assert!(
            matches!(
                event_update(
                    Extension(pool.clone()),
                    Extension(build_session("t155-alice")),
                    axum::Json(bad_status)
                )
                .await,
                Err(AppError::BadRequest(_))
            ),
            "非法 status 须 400"
        );
        let mut bad_visibility = req_update_event(&ev_alice);
        bad_visibility.visibility = Some("SECRET".to_string());
        assert!(
            matches!(
                event_update(
                    Extension(pool.clone()),
                    Extension(build_session("t155-alice")),
                    axum::Json(bad_visibility)
                )
                .await,
                Err(AppError::BadRequest(_))
            ),
            "非法 visibility 须 400"
        );
        let mut close = req_update_event(&ev_alice);
        close.status = Some("closed".to_string());
        let closed = event_update(
            Extension(pool.clone()),
            Extension(build_session("t155-alice")),
            axum::Json(close),
        )
        .await
        .expect("合法 status 应成功");
        assert_eq!(closed.0.data.unwrap().status, "CLOSED", "status 统一大写");

        assert!(
            matches!(
                event_remove(
                    Extension(pool.clone()),
                    Extension(build_session("t155-bob")),
                    axum::Json(DeleteEventRequest {
                        id: Some(ev_alice.clone())
                    })
                )
                .await,
                Err(AppError::NotFound)
            ),
            "私有日历非属主删事件须 404"
        );

        cleanup_calendars(&client, &[&cal]).await;
    }

    #[tokio::test]
    async fn calendar_target_only_self_or_admin() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): calendar_target_only_self_or_admin");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();
        ensure_admin(&client).await;

        let alice = build_session("t155-alice");
        assert!(
            matches!(
                calendar_create(
                    Extension(pool.clone()),
                    Some(Extension(alice.clone())),
                    axum::Json(req_calendar("spoof", Some("t155-bob")))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "非 admin 不得把日历 target 设为他人"
        );
        let own = calendar_create(
            Extension(pool.clone()),
            Some(Extension(alice.clone())),
            axum::Json(req_calendar("own", Some("t155-alice"))),
        )
        .await
        .expect("target=self 应允许")
        .0
        .data
        .unwrap();
        assert!(
            calendar_create(
                Extension(pool.clone()),
                Some(Extension(alice.clone())),
                axum::Json(req_calendar("person", Some("person")))
            )
            .await
            .is_ok(),
            "target=person 应允许"
        );
        let admin_cal = calendar_create(
            Extension(pool.clone()),
            Some(Extension(build_session("t155-admin"))),
            axum::Json(req_calendar("admin", Some("t155-bob"))),
        )
        .await
        .expect("admin 可设他人 target")
        .0
        .data
        .unwrap();
        assert!(
            matches!(
                calendar_update(
                    Extension(pool.clone()),
                    Extension(alice.clone()),
                    axum::Json(req_update_calendar(&own.id, Some("t155-bob")))
                )
                .await,
                Err(AppError::Forbidden)
            ),
            "非 admin 不得改 target 为他人"
        );

        let ids = [own.id.as_str(), admin_cal.id.as_str()];
        for id in ids {
            client
                .execute("DELETE FROM CAL_CALENDAR WHERE id = $1", &[&id])
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn list_endpoints_are_capped() {
        if !shared::testing::is_db_available().await {
            eprintln!("SKIP (no PG): list_endpoints_are_capped");
            return;
        }
        let pool = shared::testing::test_pool();
        let client = pool.get().await.unwrap();

        let cal = uuid::Uuid::new_v4().to_string();
        seed_calendar(&client, &cal, "t155-alice", false, "OPEN", false).await;
        for _ in 0..105 {
            let ev = uuid::Uuid::new_v4().to_string();
            seed_event(&client, &ev, &cal, "t155-alice", "PUBLIC").await;
        }
        let titles = event_titles(
            event_list(
                Extension(pool.clone()),
                Some(Extension(build_session("t155-alice"))),
                axum::extract::Path(cal.clone()),
                axum::extract::Query(Default::default()),
            )
            .await,
        );
        assert!(
            titles.len() <= 100,
            "事件列表须分页上限 100，实得 {}",
            titles.len()
        );

        let mut public_ids = Vec::new();
        for _ in 0..55 {
            let id = uuid::Uuid::new_v4().to_string();
            seed_calendar(&client, &id, "t155-alice", true, "OPEN", false).await;
            public_ids.push(id);
        }
        let listed = crate::calendar_list_public(Extension(pool.clone()))
            .await
            .expect("公开列表应成功")
            .0
            .data
            .unwrap();
        assert!(
            listed.len() <= 50,
            "公开日历列表须分页上限 50，实得 {}",
            listed.len()
        );

        let refs: Vec<&str> = public_ids.iter().map(String::as_str).collect();
        cleanup_calendars(&client, &refs).await;
        cleanup_calendars(&client, &[&cal]).await;
    }
}
