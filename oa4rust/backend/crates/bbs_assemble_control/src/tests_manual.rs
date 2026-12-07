// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// 手写 live-gated 契约测试（R318/R320/R323；本文件由人工维护，生成器不会覆盖）。
#[cfg(test)]
mod tests_manual {
    #![allow(non_snake_case)]
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::util::ServiceExt;
    /// R318 t98 桥接契约：section/create 后 H5 picker 数据源 forum/view/all 必须
    /// 可见同名记录且 forum id 与 section id 一致（topic 按 forum_id 归档）。
    /// live-gated：DB 不可达显式跳过；修复前 forum 无该记录 → 本测试 RED。
    #[tokio::test]
    async fn test_section_create_bridges_to_forum() {
        use shared::testing::{is_db_available, test_pool};
        if !is_db_available().await {
            eprintln!("skipping test_section_create_bridges_to_forum: DB not reachable");
            return;
        }
        let pool = test_pool();
        let marker = format!("r318-bridge-{}", uuid::Uuid::new_v4());
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM auth_person WHERE unique_id = 'r318-bridge-admin' AND id <> 'r318-bridge-admin'", &[]).await.unwrap();
            c.execute("INSERT INTO auth_person (id, unique_id, name, password_hash, salt, created_at, updated_at) VALUES ('r318-bridge-admin', 'r318-bridge-admin', 'probe', '', '', NOW(), NOW()) ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id", &[]).await.unwrap();
            c.execute("INSERT INTO auth_role (id, name, created_at, updated_at) SELECT 'r318-bridge-admin-role', 'admin', NOW(), NOW() WHERE NOT EXISTS (SELECT 1 FROM auth_role WHERE name = 'admin')", &[]).await.unwrap();
            c.execute("INSERT INTO auth_person_role (person_id, role_id, unit_id, created_at) SELECT 'r318-bridge-admin', r.id, '', NOW() FROM auth_role r WHERE r.name = 'admin' ON CONFLICT DO NOTHING", &[]).await.unwrap();
        }
        let now = chrono::Utc::now().naive_utc();
        let sess = shared::session::Session {
            token: "r318-bridge-token".to_string(),
            person_unique: "r318-bridge-admin".to_string(),
            created_at: now,
            expires_at: now + chrono::Duration::hours(2),
        };
        let app = crate::router(pool.clone()).layer(axum::extract::Extension(sess));
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/bbs/assemble/control/section/create")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "name": marker }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            created.status(),
            StatusCode::OK,
            "section/create must be 200 with admin session"
        );
        let cbytes = axum::body::to_bytes(created.into_body(), usize::MAX)
            .await
            .unwrap();
        let cbody: serde_json::Value = serde_json::from_slice(&cbytes).unwrap();
        let id = cbody["data"]["id"].as_str().unwrap().to_string();
        let listed = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/bbs/assemble/control/forum/view/all")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            listed.status(),
            StatusCode::OK,
            "forum/view/all must be 200"
        );
        let lbytes = axum::body::to_bytes(listed.into_body(), usize::MAX)
            .await
            .unwrap();
        let lbody: serde_json::Value = serde_json::from_slice(&lbytes).unwrap();
        let arr = lbody["data"].as_array().expect("forum data must be array");
        let found = arr.iter().find(|f| f["id"].as_str() == Some(id.as_str()));
        assert!(found.is_some(), "RED: section/create must bridge to x_bbs_forum with SAME id; id={} not in forum/view/all (count={})", id, arr.len());
        assert_eq!(
            found.unwrap()["name"].as_str(),
            Some(marker.as_str()),
            "bridged forum name must equal section name"
        );
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_bbs_forum WHERE id = $1", &[&id])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM x_bbs_assemble_control_section WHERE id = $1",
            &[&id],
        )
        .await
        .unwrap();
    }

    /// R320 t102 对称删除契约：section_delete 成功硬删 section 后，
    /// t98 桥接写入的同 id x_bbs_forum 必须被软删（forum/view-all 不再可见）。
    /// live-gated：DB 不可达显式跳过；修复前 forum 仍可见 → 本测试 RED。
    #[tokio::test]
    async fn test_section_delete_symmetric_bridged_forum_cleanup() {
        use shared::testing::{is_db_available, test_pool};
        if !is_db_available().await {
            eprintln!(
                "skipping test_section_delete_symmetric_bridged_forum_cleanup: DB not reachable"
            );
            return;
        }
        let pool = test_pool();
        let marker = format!("r320-delete-{}", uuid::Uuid::new_v4());
        {
            let c = pool.get().await.unwrap();
            c.execute("DELETE FROM auth_person WHERE unique_id = 'r320-delete-admin' AND id <> 'r320-delete-admin'", &[]).await.unwrap();
            c.execute("INSERT INTO auth_person (id, unique_id, name, password_hash, salt, created_at, updated_at) VALUES ('r320-delete-admin', 'r320-delete-admin', 'probe', '', '', NOW(), NOW()) ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id", &[]).await.unwrap();
            c.execute("INSERT INTO auth_role (id, name, created_at, updated_at) SELECT 'r320-delete-admin-role', 'admin', NOW(), NOW() WHERE NOT EXISTS (SELECT 1 FROM auth_role WHERE name = 'admin')", &[]).await.unwrap();
            c.execute("INSERT INTO auth_person_role (person_id, role_id, unit_id, created_at) SELECT 'r320-delete-admin', r.id, '', NOW() FROM auth_role r WHERE r.name = 'admin' ON CONFLICT DO NOTHING", &[]).await.unwrap();
        }
        let now = chrono::Utc::now().naive_utc();
        let sess = shared::session::Session {
            token: "r320-delete-token".to_string(),
            person_unique: "r320-delete-admin".to_string(),
            created_at: now,
            expires_at: now + chrono::Duration::hours(2),
        };
        let app = crate::router(pool.clone()).layer(axum::extract::Extension(sess));
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/bbs/assemble/control/section/create")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "name": marker }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            created.status(),
            StatusCode::OK,
            "section/create must be 200 with admin session"
        );
        let cbytes = axum::body::to_bytes(created.into_body(), usize::MAX)
            .await
            .unwrap();
        let cbody: serde_json::Value = serde_json::from_slice(&cbytes).unwrap();
        let id = cbody["data"]["id"].as_str().unwrap().to_string();
        // 前置：t98 桥接有效，forum 对该 id 可见
        let before_resp = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/bbs/assemble/control/forum/view/all")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            before_resp.status(),
            StatusCode::OK,
            "forum/view/all must be 200"
        );
        let bb = axum::body::to_bytes(before_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let bv: serde_json::Value = serde_json::from_slice(&bb).unwrap();
        let before = bv["data"].as_array().expect("forum data must be array");
        assert!(
            before.iter().any(|f| f["id"].as_str() == Some(id.as_str())),
            "precondition: bridged forum must be visible before delete; id={}",
            id
        );
        // 动作：删除 section
        let deleted = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/bbs/assemble/control/section/delete/{}", id))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            deleted.status(),
            StatusCode::OK,
            "section/delete must be 200 with admin session"
        );
        // 后置：同 id forum 必须不再可见
        let after_resp = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/bbs/assemble/control/forum/view/all")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(after_resp.status(), StatusCode::OK);
        let ab = axum::body::to_bytes(after_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let av: serde_json::Value = serde_json::from_slice(&ab).unwrap();
        let after = av["data"].as_array().expect("forum data must be array");
        assert!(after.iter().all(|f| f["id"].as_str() != Some(id.as_str())), "RED: section/delete must soft-delete bridged x_bbs_forum with SAME id; id={} still visible in forum/view/all", id);
        // 数据库回读：deleted_at 非空
        let c = pool.get().await.unwrap();
        let soft: Option<String> = c
            .query_opt(
                "SELECT deleted_at::text FROM x_bbs_forum WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap()
            .and_then(|r| r.get::<_, Option<String>>(0));
        assert!(
            soft.is_some(),
            "bridged forum must have deleted_at set after section/delete"
        );
        c.execute("DELETE FROM x_bbs_forum WHERE id = $1", &[&id])
            .await
            .unwrap();
        c.execute(
            "DELETE FROM x_bbs_assemble_control_section WHERE id = $1",
            &[&id],
        )
        .await
        .unwrap();
    }

    /// R323 t113 行为契约：u2 族 reply/filter/list 与 reply/{id} 必须返回
    /// 非空 createTime（PC 回复卡片时间恒空的根因）。
    /// live-gated：DB 不可达显式跳过；修复前 createTime 缺失 → RED。
    #[tokio::test]
    async fn test_reply_time_fields_present() {
        use shared::testing::{is_db_available, test_pool};
        if !is_db_available().await {
            eprintln!("skipping test_reply_time_fields_present: DB not reachable");
            return;
        }
        let pool = test_pool();
        let marker = format!("r323-time-{}", uuid::Uuid::new_v4());
        let topic_id = format!("{}-topic", marker);
        let reply_id = format!("{}-reply", marker);
        let creator = "r323-time-probe";
        {
            let c = pool.get().await.unwrap();
            let author = creator.to_string();
            let section_id = format!("{}-section", marker);
            c.execute("INSERT INTO x_bbs_topic (id, title, content, author_id, creator, section_id, create_time) VALUES ($1,$2,$3,$4,$5,$6,NOW()) ON CONFLICT (id) DO NOTHING", &[&topic_id, &marker, &marker, &author, &creator, &section_id]).await.unwrap();
            c.execute("INSERT INTO x_bbs_reply (id, subject_id, topic_id, content, author_id, creator, create_time) VALUES ($1,$2,$3,$4,$5,$6,NOW()) ON CONFLICT (id) DO NOTHING", &[&reply_id, &topic_id, &topic_id, &marker, &author, &creator]).await.unwrap();
        }
        let list_resp = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/bbs/assemble/control/reply/filter/list/page/1/count/100")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "topicId": topic_id }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            list_resp.status(),
            StatusCode::OK,
            "reply/filter/list must be 200"
        );
        let lb = axum::body::to_bytes(list_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let lv: serde_json::Value = serde_json::from_slice(&lb).unwrap();
        let data = lv["data"]["data"]
            .as_array()
            .expect("reply list data.data must be array");
        let found = data
            .iter()
            .find(|r| r["id"].as_str() == Some(reply_id.as_str()));
        assert!(
            found.is_some(),
            "reply/filter/list must return created reply"
        );
        let ct = found.unwrap()["createTime"].as_str().unwrap_or("");
        assert!(
            !ct.is_empty(),
            "RED: reply/filter/list createTime must be non-empty; got={:?}",
            found.unwrap()
        );
        let get_resp = crate::router(pool.clone())
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(format!("/api/bbs/assemble/control/reply/{}", reply_id))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            get_resp.status(),
            StatusCode::OK,
            "reply GET endpoint must be 200"
        );
        let gb = axum::body::to_bytes(get_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let gv: serde_json::Value = serde_json::from_slice(&gb).unwrap();
        let gct = gv["data"]["createTime"].as_str().unwrap_or("");
        assert!(
            !gct.is_empty(),
            "RED: reply GET createTime must be non-empty; got={:?}",
            gv["data"]
        );
        let c = pool.get().await.unwrap();
        c.execute("DELETE FROM x_bbs_reply WHERE id = $1", &[&reply_id])
            .await
            .unwrap();
        c.execute("DELETE FROM x_bbs_topic WHERE id = $1", &[&topic_id])
            .await
            .unwrap();
    }
}
