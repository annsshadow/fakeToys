// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#[cfg(test)]
mod tests {
    use crate::{EmpowerCreateRequest, EmpowerInfo, EmpowerInfoNamed, EmpowerUpdateRequest};
    use auth::SessionManager;
    use axum::{Router, body::Body, http::Request};
    use shared::{
        middleware::{SecurityState, auth_middleware, authorize_middleware, rate_limit_middleware},
        response::ActionResult,
    };
    use tower::ServiceExt;

    fn build_app(pool: deadpool_postgres::Pool) -> Router {
        let sm = SessionManager::new();
        let state = SecurityState {
            session_manager: sm.clone(),
            rate_limiter: shared::rate_limit::RateLimiter::new(),
            pool: pool.clone(),
        };
        super::super::router::router(pool, sm)
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                authorize_middleware,
            ))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                auth_middleware,
            ))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                rate_limit_middleware,
            ))
    }

    #[test]
    fn test_routes_exist() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let pool = {
                let mgr = deadpool_postgres::Manager::new(
                    deadpool_postgres::tokio_postgres::Config::new(),
                    deadpool_postgres::tokio_postgres::NoTls,
                );
                deadpool_postgres::Pool::builder(mgr)
                    .max_size(1)
                    .build()
                    .unwrap()
            };
            let app = build_app(pool);

            let paths = [
                ("POST", "/person/empower"),
                ("GET", "/person/empower/some-id"),
                ("PUT", "/person/empower/some-id"),
                ("DELETE", "/person/empower/some-id"),
                ("POST", "/person/empower/some-id/enable"),
                ("POST", "/person/empower/some-id/disable"),
                ("POST", "/person/empower/manager"),
                ("PUT", "/person/empower/manager/some-id"),
                ("DELETE", "/person/empower/manager/some-id"),
                ("POST", "/person/empower/manager/list/paging/1/size/10"),
                ("GET", "/person/empower/list/currentperson"),
                ("GET", "/person/empower/list/currentperson/enable"),
                ("GET", "/person/empower/list/to"),
                ("GET", "/person/empower/list/to/enable"),
            ];

            for (method, path) in &paths {
                let req = Request::builder()
                    .method(*method)
                    .uri(path.to_string())
                    .body(Body::empty())
                    .unwrap();
                let resp = app.clone().oneshot(req).await.unwrap();
                let status = resp.status();
                assert_ne!(
                    status, 404,
                    "Route {} {} should exist (got {})",
                    method, path, status
                );
            }
        });
    }

    #[test]
    fn test_create_request_deserialize() {
        let req: EmpowerCreateRequest =
            serde_json::from_str(r#"{"to_person": "user-2", "role_id": "role-1"}"#).unwrap();
        assert_eq!(req.to_person, "user-2");
        assert_eq!(req.role_id, Some("role-1".to_string()));

        let req2: EmpowerCreateRequest =
            serde_json::from_str(r#"{"to_person": "user-2"}"#).unwrap();
        assert_eq!(req2.to_person, "user-2");
        assert!(req2.role_id.is_none());
    }

    #[test]
    fn test_update_request_deserialize() {
        let req: EmpowerUpdateRequest =
            serde_json::from_str(r#"{"role_id": "role-2", "enabled": false}"#).unwrap();
        assert_eq!(req.role_id, Some("role-2".to_string()));
        assert_eq!(req.enabled, Some(false));

        let req2: EmpowerUpdateRequest = serde_json::from_str(r#"{}"#).unwrap();
        assert!(req2.role_id.is_none());
        assert!(req2.enabled.is_none());
    }

    #[test]
    fn test_action_result_empower_serialization() {
        let info = EmpowerInfo {
            id: "emp-1".to_string(),
            from_person: "user-a".to_string(),
            to_person: "user-b".to_string(),
            role_id: Some("role-1".to_string()),
            enabled: true,
            created_at: None,
            updated_at: None,
        };
        let result: ActionResult<EmpowerInfo> = ActionResult::success(info);
        assert_eq!(result.r#type, Some("success".to_string()));
        assert!(result.data.is_some());
        assert_eq!(result.data.as_ref().unwrap().id, "emp-1");
    }

    #[test]
    fn test_list_result_serialization() {
        let items = vec![];
        let result: ActionResult<Vec<EmpowerInfo>> = ActionResult::legacy_success(items, 2, 0);
        assert_eq!(result.r#type, Some("success".to_string()));
        assert!(result.data.is_some());
        assert_eq!(result.count, Some(2));
        assert_eq!(result.size, Some(0));
    }

    #[test]
    fn test_named_empower_serialization_flattens_info_and_exposes_person_name() {
        let named = EmpowerInfoNamed {
            info: EmpowerInfo {
                id: "emp-1".to_string(),
                from_person: "user-a".to_string(),
                to_person: "user-b".to_string(),
                role_id: None,
                enabled: true,
                created_at: None,
                updated_at: None,
            },
            person_name: Some("张三".to_string()),
        };
        let value = serde_json::to_value(named).unwrap();
        // 扁平化：既有字段仍在顶层，前端不需要改既有读取路径。
        assert_eq!(value["from_person"], "user-a");
        assert_eq!(value["to_person"], "user-b");
        assert_eq!(value["person_name"], "张三");
        // 展示名缺失时不下发该键：前端回退到「未知用户」，而不是把原始 id 露给用户。
        let unnamed = EmpowerInfoNamed {
            info: EmpowerInfo {
                id: "emp-2".to_string(),
                from_person: "a".to_string(),
                to_person: "b".to_string(),
                role_id: None,
                enabled: false,
                created_at: None,
                updated_at: None,
            },
            person_name: None,
        };
        let value = serde_json::to_value(unnamed).unwrap();
        assert!(value.get("person_name").is_none());
    }
}
