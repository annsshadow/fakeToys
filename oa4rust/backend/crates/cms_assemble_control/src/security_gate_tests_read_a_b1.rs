// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 读越权分片 A / A-b1（`cms_assemble_control` 六条读端点）。
//!
//! 口径 `cms §3`：`published` 全员（含匿名）可读；`draft` 仅 `creator`/`author_id` 本人；
//! 附件按 `creator`、评论按「评论作者 OR 可读文档 OR 管理员」。每条都验双向拒绝、
//! 本人/管理员正控制，且正控制必须真的返回 canary（不接受空体）。

#[cfg(test)]
mod tests {
    use axum::extract::{Extension, Path};
    use deadpool_postgres::Pool;
    use deadpool_postgres::tokio_postgres::types::ToSql;
    use shared::error::AppError;

    const A: &str = "r6a1-a";
    const B: &str = "r6a1-b";
    const ADMIN: &str = "r6a1-admin";

    async fn pool() -> Option<Pool> {
        if !shared::testing::is_db_available().await {
            return None;
        }
        Some(shared::testing::test_pool())
    }

    async fn exec(pool: &Pool, sql: &str, params: Vec<String>) {
        let client = pool.get().await.expect("r6a1 conn");
        let refs: Vec<&(dyn ToSql + Sync)> =
            params.iter().map(|v| v as &(dyn ToSql + Sync)).collect();
        client.execute(sql, &refs).await.expect("r6a1 fixture sql");
    }

    async fn seed_admin(pool: &Pool) {
        exec(
            pool,
            "INSERT INTO auth_role (id, name) VALUES ('r6a1-admin-role','admin') \
             ON CONFLICT (id) DO NOTHING",
            vec![],
        )
        .await;
        exec(
            pool,
            "INSERT INTO auth_person (id, unique_id, name, password_hash) \
             VALUES ($1, $1, 'R6A1 Admin', 'r6a1-fixture-noop') \
             ON CONFLICT DO NOTHING",
            vec![ADMIN.to_string()],
        )
        .await;
        exec(
            pool,
            "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
             VALUES ($1, 'r6a1-admin-role', 'r6a1-unit') ON CONFLICT DO NOTHING",
            vec![ADMIN.to_string()],
        )
        .await;
    }

    async fn view(pool: &Pool, actor: Option<&str>, id: &str) -> Result<String, AppError> {
        crate::anonymous_document_id_view(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn persons(pool: &Pool, actor: &str, id: &str) -> Result<String, AppError> {
        crate::document_persons_u3(
            Extension(pool.clone()),
            Extension(shared::testing::test_session(actor)),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn file_meta(pool: &Pool, actor: Option<&str>, id: &str) -> Result<String, AppError> {
        crate::file_id(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn file_content(pool: &Pool, actor: Option<&str>, id: &str) -> Result<String, AppError> {
        crate::file_id_content(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn file_download(pool: &Pool, actor: Option<&str>, id: &str) -> Result<String, AppError> {
        crate::file_id_download(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn comment(pool: &Pool, actor: Option<&str>, id: &str) -> Result<String, AppError> {
        crate::comment_id(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    #[tokio::test]
    async fn b1_cms_document_view_published_public_and_draft_owner() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let draft = format!("r6a1-doc-draft-{}", uuid::Uuid::new_v4());
        let draft_b = format!("r6a1-doc-draft-b-{}", uuid::Uuid::new_v4());
        let pubdoc = format!("r6a1-doc-pub-{}", uuid::Uuid::new_v4());
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary-doc-a', $2, $2)",
            vec![draft.clone(), A.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary-doc-b', $2, $2)",
            vec![draft_b.clone(), B.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary-doc-pub', $2, $2, 'published')",
            vec![pubdoc.clone(), A.to_string()],
        )
        .await;

        // 双向：他人草稿一律 403（含匿名）
        assert!(
            matches!(view(&pool, Some(B), &draft).await, Err(AppError::Forbidden)),
            "B 读 A 的草稿必须 403"
        );
        assert!(
            matches!(
                view(&pool, Some(A), &draft_b).await,
                Err(AppError::Forbidden)
            ),
            "A 读 B 的草稿必须 403"
        );
        assert!(
            matches!(view(&pool, None, &draft).await, Err(AppError::Forbidden)),
            "匿名读草稿必须 403"
        );

        // 正控制：本人读自己草稿，必须真的返回正文
        let own = view(&pool, Some(A), &draft).await.expect("本人读草稿");
        assert!(
            own.contains("r6a1-canary-doc-a"),
            "本人读草稿必须返回正文，实际: {own}"
        );
        assert!(
            persons(&pool, A, &draft).await.is_ok(),
            "本人读文档人员必须放行"
        );
        assert!(
            matches!(persons(&pool, B, &draft).await, Err(AppError::Forbidden)),
            "他人读文档人员必须 403"
        );

        // published 公开：匿名与任意登录用户都可读
        let anon_pub = view(&pool, None, &pubdoc).await.expect("匿名读已发布");
        assert!(
            anon_pub.contains("r6a1-canary-doc-pub"),
            "匿名读已发布必须返回正文，实际: {anon_pub}"
        );
        assert!(
            view(&pool, Some(B), &pubdoc).await.is_ok(),
            "登录用户读已发布"
        );

        // 管理员全部可读
        assert!(
            view(&pool, Some(ADMIN), &draft).await.is_ok(),
            "管理员必须可读他人草稿"
        );
        assert!(
            persons(&pool, ADMIN, &draft).await.is_ok(),
            "管理员必须可读文档人员"
        );

        for id in [&draft, &draft_b, &pubdoc] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
    }

    #[tokio::test]
    async fn b1_cms_file_reads_owner_guard() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let fa = format!("r6a1-file-a-{}", uuid::Uuid::new_v4());
        let fb = format!("r6a1-file-b-{}", uuid::Uuid::new_v4());
        for (id, creator, body) in [
            (&fa, A, "r6a1-file-a-content"),
            (&fb, B, "r6a1-file-b-content"),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_file (id, name, size, content_type, content_base64, creator) \
                 VALUES ($1, 'r6a1-name', 1, 'text/plain', $2, $3)",
                vec![id.to_string(), body.to_string(), creator.to_string()],
            )
            .await;
        }

        // 双向拒绝：元数据、正文、下载三个端点都要 403
        for (who, target) in [(B, fa.as_str()), (A, fb.as_str())] {
            assert!(
                matches!(
                    file_meta(&pool, Some(who), target).await,
                    Err(AppError::Forbidden)
                ),
                "{who} 读 {target} 元数据必须 403"
            );
            assert!(
                matches!(
                    file_content(&pool, Some(who), target).await,
                    Err(AppError::Forbidden)
                ),
                "{who} 读 {target} 正文必须 403"
            );
            assert!(
                matches!(
                    file_download(&pool, Some(who), target).await,
                    Err(AppError::Forbidden)
                ),
                "{who} 下载 {target} 必须 403"
            );
        }
        assert!(
            matches!(file_meta(&pool, None, &fa).await, Err(AppError::Forbidden)),
            "匿名读文件元数据必须 403"
        );
        assert!(
            matches!(
                file_content(&pool, None, &fa).await,
                Err(AppError::Forbidden)
            ),
            "匿名读文件正文必须 403"
        );
        assert!(
            matches!(
                file_download(&pool, None, &fa).await,
                Err(AppError::Forbidden)
            ),
            "匿名下载文件必须 403"
        );

        // 正控制：本人三个端点都返回 canary；管理员放行
        let meta = file_meta(&pool, Some(A), &fa).await.expect("本人读元数据");
        assert!(
            meta.contains("r6a1-name"),
            "本人元数据必须真返回，实际: {meta}"
        );
        let content = file_content(&pool, Some(A), &fa).await.expect("本人读正文");
        assert!(
            content.contains("r6a1-file-a-content"),
            "本人正文必须真返回，实际: {content}"
        );
        let download = file_download(&pool, Some(A), &fa).await.expect("本人下载");
        assert!(
            download.contains("r6a1-file-a-content"),
            "本人下载必须真返回，实际: {download}"
        );
        assert!(
            file_meta(&pool, Some(ADMIN), &fa).await.is_ok(),
            "管理员必须可读他人文件"
        );

        for id in [&fa, &fb] {
            exec(
                &pool,
                "DELETE FROM x_cms_file WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
    }

    #[tokio::test]
    async fn b1_cms_comment_reads_document_acl() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let draft = format!("r6a1-doc-c-draft-{}", uuid::Uuid::new_v4());
        let draft_b = format!("r6a1-doc-c-draft-b-{}", uuid::Uuid::new_v4());
        let pubdoc = format!("r6a1-doc-c-pub-{}", uuid::Uuid::new_v4());
        let c_own = format!("r6a1-comment-own-{}", uuid::Uuid::new_v4());
        let c_other = format!("r6a1-comment-other-{}", uuid::Uuid::new_v4());
        let c_guest = format!("r6a1-comment-guest-{}", uuid::Uuid::new_v4());
        let c_pub = format!("r6a1-comment-pub-{}", uuid::Uuid::new_v4());
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2)",
            vec![draft.clone(), A.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2)",
            vec![draft_b.clone(), B.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2, 'published')",
            vec![pubdoc.clone(), A.to_string()],
        )
        .await;
        // c_own：A 在 A 的草稿上；c_other：B 在 B 自己的草稿上；
        // c_guest：B 在 A 的草稿上；c_pub：A 在已发布文档上
        for (id, doc, person) in [
            (&c_own, draft.as_str(), A),
            (&c_other, draft_b.as_str(), B),
            (&c_guest, draft.as_str(), B),
            (&c_pub, pubdoc.as_str(), A),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_comment (id, doc_id, person_id, content) \
                 VALUES ($1, $2, $3, 'r6a1-comment-body')",
                vec![id.to_string(), doc.to_string(), person.to_string()],
            )
            .await;
        }

        // 双向：既非评论作者、也读不到其所在草稿 → 403
        assert!(
            matches!(
                comment(&pool, Some(B), &c_own).await,
                Err(AppError::Forbidden)
            ),
            "B 读 A 在草稿上的评论必须 403"
        );
        assert!(
            matches!(
                comment(&pool, Some(A), &c_other).await,
                Err(AppError::Forbidden)
            ),
            "A 读 B 自己草稿上的评论必须 403"
        );
        assert!(
            matches!(comment(&pool, None, &c_own).await, Err(AppError::Forbidden)),
            "匿名读评论必须 403"
        );

        // 正控制：评论作者可读自己；草稿作者可读其文档下他人评论；已发布文档的评论登录可读
        for (who, id) in [
            (A, &c_own),
            (B, &c_other),
            (A, &c_guest),
            (B, &c_guest),
            (B, &c_pub),
        ] {
            let body = comment(&pool, Some(who), id).await.expect("评论可读");
            assert!(
                body.contains("r6a1-comment-body"),
                "{who} 读 {id} 必须返回评论正文，实际: {body}"
            );
        }
        // 管理员放行
        assert!(
            comment(&pool, Some(ADMIN), &c_own).await.is_ok(),
            "管理员必须可读他人评论"
        );

        for id in [&c_own, &c_other, &c_guest, &c_pub] {
            exec(
                &pool,
                "DELETE FROM x_cms_comment WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
        for id in [&draft, &draft_b, &pubdoc] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
    }

    /// 经真实路由栈发请求（会话注入 extensions，与生产中间件同位置），
    /// 使旧实现也能被同一断言驱动出 RED。
    async fn call(
        pool: &Pool,
        method: &str,
        uri: &str,
        actor: Option<&str>,
    ) -> (axum::http::StatusCode, String) {
        use tower::ServiceExt;
        let app = crate::router(pool.clone());
        let mut req = axum::http::Request::builder()
            .uri(uri)
            .method(method)
            .body(axum::body::Body::empty())
            .expect("r6a1 request");
        if let Some(p) = actor {
            req.extensions_mut()
                .insert(shared::testing::test_session(p));
        }
        let resp = app.oneshot(req).await.expect("r6a1 dispatch");
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("r6a1 body");
        (status, String::from_utf8_lossy(&bytes).to_string())
    }

    /// 经真实路由栈发 JSON 请求（供 POST /form/submit 守卫使用）。
    async fn call_json(
        pool: &Pool,
        uri: &str,
        actor: Option<&str>,
        body: serde_json::Value,
    ) -> (axum::http::StatusCode, String) {
        use tower::ServiceExt;
        let app = crate::router(pool.clone());
        let mut req = axum::http::Request::builder()
            .uri(uri)
            .method("POST")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(body.to_string()))
            .expect("r6a1 json request");
        if let Some(p) = actor {
            req.extensions_mut()
                .insert(shared::testing::test_session(p));
        }
        let resp = app.oneshot(req).await.expect("r6a1 json dispatch");
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("r6a1 json body");
        (status, String::from_utf8_lossy(&bytes).to_string())
    }

    #[tokio::test]
    async fn b1_cms_comment_lists_are_scoped() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let draft = format!("r6a1-list-doc-a-{}", uuid::Uuid::new_v4());
        let draft_b = format!("r6a1-list-doc-b-{}", uuid::Uuid::new_v4());
        let pubdoc = format!("r6a1-list-doc-pub-{}", uuid::Uuid::new_v4());
        let c_a_draft = format!("r6a1-list-c-a-{}", uuid::Uuid::new_v4());
        let c_b_draft = format!("r6a1-list-c-b-{}", uuid::Uuid::new_v4());
        let c_b_guest = format!("r6a1-list-c-guest-{}", uuid::Uuid::new_v4());
        let c_pub = format!("r6a1-list-c-pub-{}", uuid::Uuid::new_v4());
        const A_CANARY: &str = "r6a1-list-body-of-a";
        const B_CANARY: &str = "r6a1-list-body-of-b";
        const GUEST_CANARY: &str = "r6a1-list-body-guest";
        const PUB_CANARY: &str = "r6a1-list-body-pub";

        for (doc, owner, status) in [
            (&draft, A, None),
            (&draft_b, B, None),
            (&pubdoc, A, Some("published")),
        ] {
            match status {
                Some(status) => {
                    exec(
                        &pool,
                        "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) \
                         VALUES ($1, 'r6a1-list-title', 'r6a1-canary', $2, $2, $3)",
                        vec![doc.clone(), owner.to_string(), status.to_string()],
                    )
                    .await
                }
                None => {
                    exec(
                        &pool,
                        "INSERT INTO x_cms_data_document (id, title, content, author_id, creator) \
                         VALUES ($1, 'r6a1-list-title', 'r6a1-canary', $2, $2)",
                        vec![doc.clone(), owner.to_string()],
                    )
                    .await
                }
            }
        }
        // A 在 A 的草稿上；B 在 B 自己的草稿上；B 在 A 的草稿上；A 在已发布文档上
        for (id, doc, person, content) in [
            (&c_a_draft, &draft, A, A_CANARY),
            (&c_b_draft, &draft_b, B, B_CANARY),
            (&c_b_guest, &draft, B, GUEST_CANARY),
            (&c_pub, &pubdoc, A, PUB_CANARY),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_comment (id, doc_id, person_id, content) \
                 VALUES ($1, $2, $3, $4)",
                vec![
                    id.to_string(),
                    doc.to_string(),
                    person.to_string(),
                    content.to_string(),
                ],
            )
            .await;
        }

        const PAGED: (&str, &str) = ("PUT", "/comment/list/1/size/50");
        const LEGACY: (&str, &str) = ("PUT", "/comment/list/1/next/10");
        const LEGACY_POST: (&str, &str) = ("POST", "/comment/list/1/size/50/mockputtopost");

        // 匿名：列表与会话门一致，必须 401。
        for (method, uri) in [PAGED, LEGACY, LEGACY_POST] {
            let (status, body) = call(&pool, method, uri, None).await;
            assert_eq!(
                status,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {method} {uri} 必须 401，实际 {status}: {body}"
            );
        }

        // B：看得到自己的评论（无论文档归属）与已发布文档评论，看不到 A 草稿上的他人评论。
        let (status, b_paged) = call(&pool, PAGED.0, PAGED.1, Some(B)).await;
        assert_eq!(
            status,
            axum::http::StatusCode::OK,
            "B 可分页列表: {b_paged}"
        );
        assert!(
            b_paged.contains(B_CANARY),
            "B 必须看到自己的评论: {b_paged}"
        );
        assert!(
            b_paged.contains(GUEST_CANARY),
            "B 必须看到自己在 A 草稿上的评论: {b_paged}"
        );
        assert!(
            b_paged.contains(PUB_CANARY),
            "B 必须看到已发布文档评论: {b_paged}"
        );
        assert!(
            !b_paged.contains(A_CANARY),
            "B 不得看到 A 草稿上的他人评论: {b_paged}"
        );
        let (status, b_next) = call(&pool, LEGACY.0, LEGACY.1, Some(B)).await;
        assert_eq!(
            status,
            axum::http::StatusCode::OK,
            "B 可 legacy 列表: {b_next}"
        );
        assert!(
            b_next.contains(B_CANARY),
            "B legacy 列表必须含自己的评论: {b_next}"
        );
        assert!(
            !b_next.contains(A_CANARY),
            "B legacy 列表不得含 A 的评论: {b_next}"
        );

        // A：草稿属主看得到其文档下所有评论，看不到 B 自己草稿上的评论。
        let (status, a_paged) = call(&pool, PAGED.0, PAGED.1, Some(A)).await;
        assert_eq!(
            status,
            axum::http::StatusCode::OK,
            "A 可分页列表: {a_paged}"
        );
        assert!(
            a_paged.contains(A_CANARY),
            "A 必须看到自己的评论: {a_paged}"
        );
        assert!(
            a_paged.contains(GUEST_CANARY),
            "A 作为草稿属主必须看到其文档下 B 的评论: {a_paged}"
        );
        assert!(
            !a_paged.contains(B_CANARY),
            "A 不得看到 B 自己草稿上的评论: {a_paged}"
        );

        // 管理员：全量可见。
        let (status, admin_paged) = call(&pool, PAGED.0, PAGED.1, Some(ADMIN)).await;
        assert_eq!(
            status,
            axum::http::StatusCode::OK,
            "管理员可分页列表: {admin_paged}"
        );
        assert!(
            admin_paged.contains(A_CANARY),
            "管理员必须看到 A 的评论: {admin_paged}"
        );
        assert!(
            admin_paged.contains(B_CANARY),
            "管理员必须看到 B 的评论: {admin_paged}"
        );

        for id in [&c_a_draft, &c_b_draft, &c_b_guest, &c_pub] {
            exec(
                &pool,
                "DELETE FROM x_cms_comment WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
        for id in [&draft, &draft_b, &pubdoc] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
    }

    async fn fileinfo_doc(pool: &Pool, actor: Option<&str>, doc: &str) -> Result<String, AppError> {
        crate::fileinfo_download_document_id(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(doc.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn fileinfo_doc_stream(
        pool: &Pool,
        actor: Option<&str>,
        doc: &str,
    ) -> Result<String, AppError> {
        crate::fileinfo_download_document_id_stream(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(doc.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn fileinfo_batch(
        pool: &Pool,
        actor: Option<&str>,
        doc: &str,
    ) -> Result<String, AppError> {
        crate::fileinfo_batch_download_doc_docId_site_site(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path((doc.to_string(), "r6a1-site".to_string())),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn fileinfo_transfer(
        pool: &Pool,
        actor: Option<&str>,
        id: &str,
    ) -> Result<String, AppError> {
        crate::fileinfo_download_transfer_flag_flag(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn fileinfo_base64(
        pool: &Pool,
        actor: Option<&str>,
        id: &str,
    ) -> Result<String, AppError> {
        crate::fileinfo_id_binary_base64_size(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    #[tokio::test]
    async fn b1_cms_fileinfo_download_family_reads_document_acl() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let draft = format!("r6a1-fi-doc-draft-{}", uuid::Uuid::new_v4());
        let pubdoc = format!("r6a1-fi-doc-pub-{}", uuid::Uuid::new_v4());
        let fi_draft = format!("r6a1-fi-draft-{}", uuid::Uuid::new_v4());
        let fi_pub = format!("r6a1-fi-pub-{}", uuid::Uuid::new_v4());
        const DRAFT_NAME: &str = "r6a1-fi-original-name-of-a";
        const PUB_NAME: &str = "r6a1-fi-original-name-pub";
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2)",
            vec![draft.clone(), A.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) \
             VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2, 'published')",
            vec![pubdoc.clone(), A.to_string()],
        )
        .await;
        for (id, doc, name) in [
            (&fi_draft, &draft, DRAFT_NAME),
            (&fi_pub, &pubdoc, PUB_NAME),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, upload_person) \
                 VALUES ($1, $2, $3, $4)",
                vec![id.clone(), doc.clone(), name.to_string(), A.to_string()],
            )
            .await;
        }

        // 他人草稿：五个下载/元数据端点都必须拒绝，不得泄露 original_name/upload_person。
        for (who, label) in [(Some(B), "B"), (None, "匿名")] {
            let results = [
                ("download", fileinfo_doc(&pool, who, &draft).await),
                ("stream", fileinfo_doc_stream(&pool, who, &draft).await),
                ("batch", fileinfo_batch(&pool, who, &draft).await),
                ("transfer", fileinfo_transfer(&pool, who, &fi_draft).await),
                ("base64", fileinfo_base64(&pool, who, &fi_draft).await),
            ];
            for (endpoint, result) in results {
                match (&who, &result) {
                    (None, Err(AppError::Unauthorized)) => {}
                    (Some(_), Err(AppError::Forbidden)) => {}
                    _ => panic!("{label} 访问 {endpoint} 必须被拒，实际: {result:?}"),
                }
                if let Ok(body) = result {
                    assert!(
                        !body.contains(DRAFT_NAME),
                        "{label} 不得看到 {endpoint} 的 original_name: {body}"
                    );
                }
            }
        }

        // 正控制：属主、已发布文档的任意登录用户、管理员都必须真的拿到 canary。
        for (who, label, doc, fi, name) in [
            (A, "A", &draft, &fi_draft, DRAFT_NAME),
            (B, "B", &pubdoc, &fi_pub, PUB_NAME),
            (ADMIN, "管理员", &draft, &fi_draft, DRAFT_NAME),
        ] {
            let results = [
                ("download", fileinfo_doc(&pool, Some(who), doc).await),
                ("stream", fileinfo_doc_stream(&pool, Some(who), doc).await),
                ("batch", fileinfo_batch(&pool, Some(who), doc).await),
                ("transfer", fileinfo_transfer(&pool, Some(who), fi).await),
                ("base64", fileinfo_base64(&pool, Some(who), fi).await),
            ];
            for (endpoint, result) in results {
                let body = result.unwrap_or_else(|_| panic!("{label} {endpoint} 应放行"));
                assert!(
                    body.contains(name),
                    "{label} {endpoint} 必须返回 canary，实际: {body}"
                );
            }
        }

        for id in [&fi_draft, &fi_pub] {
            exec(
                &pool,
                "DELETE FROM x_cms_fileinfo WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
        for id in [&draft, &pubdoc] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
    }

    async fn fileinfo_list(
        pool: &Pool,
        actor: Option<&str>,
        doc: &str,
    ) -> Result<String, AppError> {
        crate::anonymous_fileinfo_list_document_documentId(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            axum::extract::Path(doc.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    #[tokio::test]
    async fn b1_cms_anonymous_fileinfo_list_requires_session_and_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let doc_a = format!("r6a1-fi-list-doc-a-{}", uuid::Uuid::new_v4());
        let doc_b = format!("r6a1-fi-list-doc-b-{}", uuid::Uuid::new_v4());
        let fi_a = format!("r6a1-fi-list-a-{}", uuid::Uuid::new_v4());
        let fi_b = format!("r6a1-fi-list-b-{}", uuid::Uuid::new_v4());
        const A_NAME: &str = "r6a1-fi-list-name-of-a";
        const B_NAME: &str = "r6a1-fi-list-name-of-b";

        for (doc, owner) in [(&doc_a, A), (&doc_b, B)] {
            exec(
                &pool,
                "INSERT INTO x_cms_data_document (id, title, content, author_id, creator) VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2)",
                vec![doc.to_string(), owner.to_string()],
            )
            .await;
        }
        for (fi, doc, name, owner) in [(&fi_a, &doc_a, A_NAME, A), (&fi_b, &doc_b, B_NAME, B)] {
            exec(
                &pool,
                "INSERT INTO x_cms_fileinfo (id, doc_id, original_name, upload_person) VALUES ($1, $2, $3, $4)",
                vec![
                    fi.to_string(),
                    doc.to_string(),
                    name.to_string(),
                    owner.to_string(),
                ],
            )
            .await;
        }

        // 匿名：必须 401，不得返回任何条目。
        let anon = fileinfo_list(&pool, None, &doc_a).await;
        assert!(
            matches!(anon, Err(AppError::Unauthorized)),
            "匿名列表必须 401，实际: {anon:?}"
        );

        // B 按 A 的文档 id 列表：不得看到 A 的条目。
        let b_on_a = fileinfo_list(&pool, Some(B), &doc_a)
            .await
            .expect("B 列表不应报错");
        assert!(
            !b_on_a.contains(A_NAME),
            "B 不得看到 A 文档下的附件: {b_on_a}"
        );

        // 正控制：B 看自己的文档、A 看自己的文档都能看到各自条目。
        let b_own = fileinfo_list(&pool, Some(B), &doc_b)
            .await
            .expect("B 看自己文档不应报错");
        assert!(b_own.contains(B_NAME), "B 必须看到自己的附件: {b_own}");
        let a_own = fileinfo_list(&pool, Some(A), &doc_a)
            .await
            .expect("A 看自己文档不应报错");
        assert!(a_own.contains(A_NAME), "A 必须看到自己的附件: {a_own}");

        for id in [&fi_a, &fi_b] {
            exec(
                &pool,
                "DELETE FROM x_cms_fileinfo WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
        for id in [&doc_a, &doc_b] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
    }

    async fn commend_paging(pool: &Pool, actor: Option<&str>) -> Result<String, AppError> {
        crate::commend_list_paging_page_size_size(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn commend_by_doc(
        pool: &Pool,
        actor: Option<&str>,
        doc: &str,
    ) -> Result<String, AppError> {
        let mut params = std::collections::HashMap::new();
        params.insert("doc_id".to_string(), doc.to_string());
        crate::commend_list_paging(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            axum::extract::Query(params),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    #[tokio::test]
    async fn b1_cms_commend_lists_are_scoped() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let doc_a = format!("r6a1-cm-doc-a-{}", uuid::Uuid::new_v4());
        let doc_b = format!("r6a1-cm-doc-b-{}", uuid::Uuid::new_v4());
        let doc_pub = format!("r6a1-cm-doc-pub-{}", uuid::Uuid::new_v4());
        let cm_a = format!("r6a1-cm-a-on-a-{}", uuid::Uuid::new_v4());
        let cm_b = format!("r6a1-cm-b-on-b-{}", uuid::Uuid::new_v4());
        let cm_pub = format!("r6a1-cm-b-on-pub-{}", uuid::Uuid::new_v4());

        for (doc, owner, status) in [
            (&doc_a, A, "draft"),
            (&doc_b, B, "draft"),
            (&doc_pub, A, "published"),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2, $3)",
                vec![doc.to_string(), owner.to_string(), status.to_string()],
            )
            .await;
        }
        for (id, doc, person) in [
            (&cm_a, &doc_a, A),
            (&cm_b, &doc_b, B),
            (&cm_pub, &doc_pub, B),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_commend (id, doc_id, person_id) VALUES ($1, $2, $3)",
                vec![id.to_string(), doc.to_string(), person.to_string()],
            )
            .await;
        }

        // 匿名：两个读口都必须 401。
        let anon_paging = commend_paging(&pool, None).await;
        assert!(
            matches!(anon_paging, Err(AppError::Unauthorized)),
            "匿名 paging 必须 401，实际: {anon_paging:?}"
        );
        let anon_doc = commend_by_doc(&pool, None, &doc_a).await;
        assert!(
            matches!(anon_doc, Err(AppError::Unauthorized)),
            "匿名 doc 列表必须 401，实际: {anon_doc:?}"
        );

        // B：分页列表不得出现 A 草稿上的推荐；按 A 草稿取列表必须 403。
        let b_paging = commend_paging(&pool, Some(B))
            .await
            .expect("B paging 不应报错");
        assert!(
            !b_paging.contains(&cm_a),
            "B 不得看到 A 草稿上的推荐: {b_paging}"
        );
        assert!(b_paging.contains(&cm_b), "B 必须看到自己的推荐: {b_paging}");
        let b_on_a = commend_by_doc(&pool, Some(B), &doc_a).await;
        assert!(
            matches!(b_on_a, Err(AppError::Forbidden)),
            "B 读 A 草稿的推荐列表必须 403，实际: {b_on_a:?}"
        );
        let b_on_pub = commend_by_doc(&pool, Some(B), &doc_pub)
            .await
            .expect("B 读已发布文档不应报错");
        assert!(
            b_on_pub.contains(&cm_pub),
            "B 必须看到已发布文档的推荐: {b_on_pub}"
        );

        // A：草稿属主可见自己的推荐。
        let a_paging = commend_paging(&pool, Some(A))
            .await
            .expect("A paging 不应报错");
        assert!(a_paging.contains(&cm_a), "A 必须看到自己的推荐: {a_paging}");
        let a_on_a = commend_by_doc(&pool, Some(A), &doc_a)
            .await
            .expect("A 读自己草稿不应报错");
        assert!(a_on_a.contains(&cm_a), "A 必须看到自己草稿的推荐: {a_on_a}");

        for id in [&cm_a, &cm_b, &cm_pub] {
            exec(
                &pool,
                "DELETE FROM x_cms_commend WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
        for id in [&doc_a, &doc_b, &doc_pub] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![id.to_string()],
            )
            .await;
        }
    }

    async fn comment_create(
        pool: &Pool,
        actor: Option<&str>,
        doc: &str,
        content: &str,
    ) -> Result<String, AppError> {
        let mut body = serde_json::Map::new();
        body.insert(
            "docId".to_string(),
            serde_json::Value::String(doc.to_string()),
        );
        body.insert(
            "content".to_string(),
            serde_json::Value::String(content.to_string()),
        );
        crate::comment_u2_create(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            axum::extract::Json(serde_json::Value::Object(body)),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn comment_commend(
        pool: &Pool,
        actor: Option<&str>,
        comment_id: &str,
    ) -> Result<String, AppError> {
        crate::comment_commend_u3(
            Extension(pool.clone()),
            actor.map(|p| Extension(shared::testing::test_session(p))),
            Path(comment_id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    async fn comment_uncommend(
        pool: &Pool,
        actor: &str,
        comment_id: &str,
    ) -> Result<String, AppError> {
        crate::comment_uncommend_u3(
            Extension(pool.clone()),
            Extension(shared::testing::test_session(actor)),
            Path(comment_id.to_string()),
        )
        .await
        .map(|json| serde_json::to_string(&json.0).unwrap_or_default())
    }

    #[tokio::test]
    async fn b1_cms_comment_writes_enforce_document_read_gate() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let doc_a = format!("r6a1-cw-doc-a-{}", uuid::Uuid::new_v4());
        let doc_pub = format!("r6a1-cw-doc-pub-{}", uuid::Uuid::new_v4());
        let cm_a = format!("r6a1-cw-cm-a-{}", uuid::Uuid::new_v4());
        for (doc, owner, status) in [(&doc_a, A, "draft"), (&doc_pub, A, "published")] {
            exec(
                &pool,
                "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) \
                 VALUES ($1, 'r6a1-title', 'r6a1-canary', $2, $2, $3)",
                vec![doc.to_string(), owner.to_string(), status.to_string()],
            )
            .await;
        }
        exec(
            &pool,
            "INSERT INTO x_cms_comment (id, doc_id, person_id, content) VALUES ($1, $2, $3, 'r6a1-canary')",
            vec![cm_a.clone(), doc_a.clone(), A.to_string()],
        )
        .await;

        // 匿名：三写口都需会话（uncommend 无 Option，匿名无 Extension 由路由层拦截）。
        assert!(matches!(
            comment_create(&pool, None, &doc_a, "r6a1-anon").await,
            Err(AppError::Unauthorized)
        ));
        assert!(matches!(
            comment_commend(&pool, None, &cm_a).await,
            Err(AppError::Unauthorized)
        ));

        // B 对 A 草稿：评论与推荐/取消推荐全部 403。
        assert!(matches!(
            comment_create(&pool, Some(B), &doc_a, "r6a1-b-intrusion").await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            comment_commend(&pool, Some(B), &cm_a).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            comment_uncommend(&pool, B, &cm_a).await,
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            comment_create(
                &pool,
                Some(A),
                &format!("r6a1-cw-missing-{}", uuid::Uuid::new_v4()),
                "x"
            )
            .await,
            Err(AppError::NotFound)
        ));
        let leaked_comments = pool
            .get()
            .await
            .expect("r6a1 conn")
            .query_one(
                "SELECT COUNT(*) AS n FROM x_cms_comment WHERE doc_id = $1 AND content = 'r6a1-b-intrusion'",
                &[&doc_a],
            )
            .await
            .expect("r6a1 count");
        let leaked: i64 = leaked_comments.get("n");
        assert_eq!(leaked, 0, "越权评论不得落库");

        // 正控制：A 可评论自己草稿；B 可评论已发布文档，A 可推荐/取消推荐自己草稿上的评论。
        let own = comment_create(&pool, Some(A), &doc_a, "r6a1-a-own")
            .await
            .expect("A 可评论自己草稿");
        assert!(own.contains("success"), "A 评论应成功: {own}");
        let pub_comment = comment_create(&pool, Some(B), &doc_pub, "r6a1-b-pub")
            .await
            .expect("B 可评论已发布文档");
        assert!(
            pub_comment.contains("success"),
            "B 评论已发布应成功: {pub_comment}"
        );
        let commended = comment_commend(&pool, Some(A), &cm_a)
            .await
            .expect("A 可推荐自己草稿上的评论");
        assert!(commended.contains("success"), "A 推荐应成功: {commended}");
        let uncommended = comment_uncommend(&pool, A, &cm_a)
            .await
            .expect("A 可取消推荐自己草稿上的评论");
        assert!(
            uncommended.contains("success"),
            "A 取消推荐应成功: {uncommended}"
        );

        exec(
            &pool,
            "DELETE FROM x_cms_comment WHERE doc_id = $1",
            vec![doc_a.clone()],
        )
        .await;
        exec(
            &pool,
            "DELETE FROM x_cms_comment WHERE doc_id = $1",
            vec![doc_pub.clone()],
        )
        .await;
        exec(
            &pool,
            "DELETE FROM x_cms_data_document WHERE id = $1",
            vec![doc_a.clone()],
        )
        .await;
        exec(
            &pool,
            "DELETE FROM x_cms_data_document WHERE id = $1",
            vec![doc_pub.clone()],
        )
        .await;
    }

    /// t481/t461 M4：三条 anonymous fileinfo 读口必须与 t418 已修的同名镜像同口径
    /// （require_session + cms_gate_document_read），不得成为匿名/越权旁路。
    /// 经真实路由栈发请求，使旧实现也能被同一断言驱动出 RED。
    #[tokio::test]
    async fn b1_cms_anonymous_fileinfo_download_mirrors_require_session_and_doc_gate() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let draft = format!("r6a1-t481-doc-draft-{}", uuid::Uuid::new_v4());
        let pubdoc = format!("r6a1-t481-doc-pub-{}", uuid::Uuid::new_v4());
        let fi_draft = format!("r6a1-t481-fi-draft-{}", uuid::Uuid::new_v4());
        let fi_pub = format!("r6a1-t481-fi-pub-{}", uuid::Uuid::new_v4());
        let file_id_draft = format!("{fi_draft}-fid");
        let file_id_pub = format!("{fi_pub}-fid");
        const DRAFT_NAME: &str = "r6a1-t481-draft-canary";
        const PUB_NAME: &str = "r6a1-t481-pub-canary";

        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) VALUES ($1, 'r6a1-t481-title', 'r6a1-t481-body', $2, $2, 'draft')",
            vec![draft.clone(), A.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) VALUES ($1, 'r6a1-t481-title', 'r6a1-t481-body', $2, $2, 'published')",
            vec![pubdoc.clone(), A.to_string()],
        )
        .await;
        for (fi, file_id, doc, name) in [
            (&fi_draft, &file_id_draft, &draft, DRAFT_NAME),
            (&fi_pub, &file_id_pub, &pubdoc, PUB_NAME),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_fileinfo (id, doc_id, file_id, original_name, upload_person) VALUES ($1, $2, $3, $4, $5)",
                vec![
                    fi.to_string(),
                    doc.to_string(),
                    file_id.to_string(),
                    name.to_string(),
                    A.to_string(),
                ],
            )
            .await;
        }

        let mirrored = [
            format!("/anonymous/fileinfo/download/document/{draft}"),
            format!("/anonymous/fileinfo/download/document/{draft}/stream"),
            format!("/anonymous/fileinfo/{file_id_draft}/document/{draft}"),
            format!("/fileinfo/{file_id_draft}/document/{draft}"),
        ];
        for uri in &mirrored {
            let (anon_status, anon_body) = call(&pool, "GET", uri, None).await;
            assert_eq!(
                anon_status,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {uri} 必须 401"
            );
            assert!(
                !anon_body.contains(DRAFT_NAME),
                "匿名 {uri} 不得泄露 {DRAFT_NAME}: {anon_body}"
            );

            let (b_status, b_body) = call(&pool, "GET", uri, Some(B)).await;
            assert!(
                b_status == axum::http::StatusCode::FORBIDDEN
                    || b_status == axum::http::StatusCode::NOT_FOUND,
                "跨用户 B {uri} 必须 403/404，实际 {b_status}"
            );
            assert!(
                !b_body.contains(DRAFT_NAME),
                "跨用户 B {uri} 不得泄露 {DRAFT_NAME}: {b_body}"
            );

            for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, "GET", uri, Some(who)).await;
                assert_eq!(status, axum::http::StatusCode::OK, "{label} {uri} 应放行");
                assert!(
                    body.contains(DRAFT_NAME),
                    "{label} {uri} 必须返回 canary: {body}"
                );
            }
        }

        // 已发布文档：任意登录用户可读（补门不得破坏公开文档语义）。
        let pub_uri = format!("/anonymous/fileinfo/download/document/{pubdoc}");
        let (status, body) = call(&pool, "GET", &pub_uri, Some(B)).await;
        assert_eq!(
            status,
            axum::http::StatusCode::OK,
            "B 访问已发布文档附件必须放行"
        );
        assert!(
            body.contains(PUB_NAME),
            "B 必须看到已发布文档 canary: {body}"
        );

        for fi in [&fi_draft, &fi_pub] {
            exec(
                &pool,
                "DELETE FROM x_cms_fileinfo WHERE id = $1",
                vec![fi.to_string()],
            )
            .await;
        }
        for doc in [&draft, &pubdoc] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![doc.to_string()],
            )
            .await;
        }
    }

    /// t522 / t517-1: GET /file/flag 必须先有会话，且只回本人或管理员的文件元数据，
    /// 不得整表导出 content_base64。
    #[tokio::test]
    async fn b1_cms_file_flag_requires_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let file_id = format!("r6a1-t522-file-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t522-content-canary";
        exec(
            &pool,
            "INSERT INTO x_cms_file (id, name, content_base64, content_type, size, creator) VALUES ($1, 'r6a1-t522-name', $2, 'text/plain', 1, $3)",
            vec![file_id.clone(), CANARY.to_string(), A.to_string()],
        )
        .await;

        let (anon, _) = call(&pool, "GET", "/file/flag", None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 /file/flag 必须 401"
        );

        let (b_status, b_body) = call(&pool, "GET", "/file/flag", Some(B)).await;
        assert!(
            b_status == axum::http::StatusCode::OK || b_status == axum::http::StatusCode::FORBIDDEN,
            "B 只允许 200(空/过滤) 或 403，实际 {b_status}: {b_body}"
        );
        assert!(
            !b_body.contains(CANARY),
            "B 不得读到 A 的文件正文: {b_body}"
        );
        assert!(
            !b_body.contains(&file_id),
            "B 不得看到 A 的文件行: {b_body}"
        );

        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", "/file/flag", Some(who)).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{label} 应放行: {body}");
            assert!(body.contains(&file_id), "{label} 应看到文件元数据: {body}");
            assert!(
                !body.contains(CANARY),
                "{label} 列表不得返回 content_base64: {body}"
            );
        }

        exec(&pool, "DELETE FROM x_cms_file WHERE id = $1", vec![file_id]).await;
    }

    /// t542: /file/list/appInfo/{flag} 与 /file/list/{id}/next|prev 曾无会话整表导出
    /// x_cms_file（含 content_base64）；必须与 /file/flag 同口径：先会话，只回本人/管理员元数据。
    #[tokio::test]
    async fn b1_cms_file_list_variants_require_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let file_id = format!("r6a1-t542-file-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t542-content-canary";
        exec(
            &pool,
            "INSERT INTO x_cms_file (id, name, content_base64, content_type, size, creator) VALUES ($1, 'r6a1-t542-name', $2, 'text/plain', 1, $3)",
            vec![file_id.clone(), CANARY.to_string(), A.to_string()],
        )
        .await;

        let routes = [
            "/file/list/appInfo/any".to_string(),
            format!("/file/list/{file_id}/next/10"),
            format!("/file/list/{file_id}/prev/10"),
        ];
        for uri in &routes {
            let (anon, anon_body) = call(&pool, "GET", uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {uri} 必须 401: {anon_body}"
            );

            let (b_status, b_body) = call(&pool, "GET", uri, Some(B)).await;
            assert!(
                b_status == axum::http::StatusCode::OK
                    || b_status == axum::http::StatusCode::FORBIDDEN,
                "B 只允许 200(空/过滤) 或 403，实际 {b_status}: {b_body}"
            );
            assert!(
                !b_body.contains(CANARY),
                "B 不得读到 A 的文件正文: {b_body}"
            );
            assert!(
                !b_body.contains(&file_id),
                "B 不得看到 A 的文件行: {b_body}"
            );

            for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, "GET", uri, Some(who)).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::OK,
                    "{label} {uri} 应放行: {body}"
                );
                assert!(
                    body.contains(&file_id),
                    "{label} {uri} 应看到文件元数据: {body}"
                );
                assert!(
                    !body.contains(CANARY),
                    "{label} {uri} 不得返回 content_base64: {body}"
                );
            }
        }

        exec(&pool, "DELETE FROM x_cms_file WHERE id = $1", vec![file_id]).await;
    }

    /// t543 / t537 中危: /cms/assemble/control/{view,xform}/list 必须管理员，
    /// 不得向普通用户导出 view_config / form definition。
    #[tokio::test]
    async fn b1_cms_control_view_and_xform_list_require_admin() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let view_id = format!("r6a1-t543-view-{}", uuid::Uuid::new_v4());
        let form_id = format!("r6a1-t543-form-{}", uuid::Uuid::new_v4());
        const VIEW_CANARY: &str = "r6a1-t543-view-config-canary";
        const FORM_CANARY: &str = "r6a1-t543-form-definition-canary";
        exec(
            &pool,
            "INSERT INTO x_cms_view (id, name, view_config, creator) VALUES ($1, 'r6a1-t543-view', $2, $3)",
            vec![view_id.clone(), VIEW_CANARY.to_string(), A.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t543-app', 'r6a1-t543-form', $2, 'draft', $3)",
            vec![form_id.clone(), format!("{{\"canary\":\"{FORM_CANARY}\"}}"), A.to_string()],
        )
        .await;

        for (uri, row_id, canary) in [
            (
                "/cms/assemble/control/view/list",
                view_id.as_str(),
                VIEW_CANARY,
            ),
            (
                "/cms/assemble/control/xform/list",
                form_id.as_str(),
                FORM_CANARY,
            ),
        ] {
            let (anon, anon_body) = call(&pool, "GET", uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {uri} 必须 401: {anon_body}"
            );

            let (b_status, b_body) = call(&pool, "GET", uri, Some(B)).await;
            assert_eq!(
                b_status,
                axum::http::StatusCode::FORBIDDEN,
                "普通用户 B {uri} 必须 403: {b_body}"
            );
            assert!(
                !b_body.contains(canary),
                "B 不得读到 {uri} 的配置: {b_body}"
            );
            assert!(!b_body.contains(row_id), "B 不得看到 {uri} 的行: {b_body}");

            let (admin_status, admin_body) = call(&pool, "GET", uri, Some(ADMIN)).await;
            assert_eq!(
                admin_status,
                axum::http::StatusCode::OK,
                "管理员 {uri} 应放行: {admin_body}"
            );
            assert!(
                admin_body.contains(row_id),
                "管理员应看到 {uri} 的行: {admin_body}"
            );
        }

        exec(&pool, "DELETE FROM x_cms_view WHERE id = $1", vec![view_id]).await;
        exec(&pool, "DELETE FROM x_cms_form WHERE id = $1", vec![form_id]).await;
    }

    /// t555 / t543 遗留: /cms/assemble/control/dict/list 曾无会话整表导出
    /// x_cms_surface_appdict；必须与同族 CRUD 写面同口径：先会话，再按 creator/admin 过滤。
    #[tokio::test]
    async fn b1_cms_control_dict_list_requires_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let dict_id = format!("r6a1-t555-dict-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t555-dict-value-canary";
        exec(
            &pool,
            "INSERT INTO x_cms_surface_appdict (id, app_info_flag, app_dict_flag, data_value, creator) VALUES ($1, 'r6a1-t555-app', 'r6a1-t555-flag', $2, $3)",
            vec![dict_id.clone(), CANARY.to_string(), A.to_string()],
        )
        .await;

        let uri = "/cms/assemble/control/dict/list";
        let (anon, anon_body) = call(&pool, "GET", uri, None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 {uri} 必须 401: {anon_body}"
        );

        let (b_status, b_body) = call(&pool, "GET", uri, Some(B)).await;
        assert_eq!(
            b_status,
            axum::http::StatusCode::OK,
            "B 应 200 但被过滤: {b_body}"
        );
        assert!(!b_body.contains(CANARY), "B 不得读到 A 的字典值: {b_body}");
        assert!(
            !b_body.contains(&dict_id),
            "B 不得看到 A 的字典行: {b_body}"
        );

        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", uri, Some(who)).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{label} 应放行: {body}");
            assert!(body.contains(&dict_id), "{label} 应看到字典行: {body}");
        }

        exec(
            &pool,
            "DELETE FROM x_cms_surface_appdict WHERE id = $1",
            vec![dict_id],
        )
        .await;
    }

    /// t558 / IDOR-P2-22: /cms/assemble/control/form/list 曾无会话整表导出
    /// x_cms_form；必须与同族 CRUD 写面同口径：先会话，再按 creator/admin 过滤。
    #[tokio::test]
    async fn b1_cms_control_form_list_requires_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let form_id = format!("r6a1-t558-form-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t558-definition-canary";
        exec(
            &pool,
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t558-app', 'r6a1-t558-form', $2, 'draft', $3)",
            vec![form_id.clone(), format!("{{\"canary\":\"{CANARY}\"}}"), A.to_string()],
        )
        .await;

        let uri = "/cms/assemble/control/form/list";
        let (anon, anon_body) = call(&pool, "GET", uri, None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 {uri} 必须 401: {anon_body}"
        );

        let (b_status, b_body) = call(&pool, "GET", uri, Some(B)).await;
        assert_eq!(
            b_status,
            axum::http::StatusCode::OK,
            "B 应 200 但被过滤: {b_body}"
        );
        assert!(
            !b_body.contains(CANARY),
            "B 不得读到 A 的表单定义: {b_body}"
        );
        assert!(
            !b_body.contains(&form_id),
            "B 不得看到 A 的表单行: {b_body}"
        );

        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", uri, Some(who)).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{label} 应放行: {body}");
            assert!(body.contains(&form_id), "{label} 应看到表单行: {body}");
        }

        exec(&pool, "DELETE FROM x_cms_form WHERE id = $1", vec![form_id]).await;
    }

    /// t561 / t558 遗留：/form/list/all（form_list_all，routes.rs:478）曾无会话导出 x_cms_form。
    #[tokio::test]
    async fn b1_cms_form_list_all_requires_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let form_id = format!("r6a1-t561-form-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t561-definition-canary";
        let definition = format!("{{\"canary\":\"{CANARY}\"}}");
        exec(
            &pool,
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t561-app', 'r6a1-t561-form', $2, 'draft', $3)",
            vec![form_id.clone(), definition, A.to_string()],
        )
        .await;

        let uri = "/form/list/all";
        let (anon, anon_body) = call(&pool, "GET", uri, None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 {uri} 必须 401: {anon_body}"
        );

        let (b_status, b_body) = call(&pool, "GET", uri, Some(B)).await;
        assert_eq!(
            b_status,
            axum::http::StatusCode::OK,
            "B 应 200 但被过滤: {b_body}"
        );
        assert!(
            !b_body.contains(CANARY),
            "B 不得读到 A 的表单定义: {b_body}"
        );
        assert!(
            !b_body.contains(&form_id),
            "B 不得看到 A 的表单行: {b_body}"
        );

        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", uri, Some(who)).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{label} 应放行: {body}");
            assert!(body.contains(&form_id), "{label} 应看到表单行: {body}");
        }

        exec(&pool, "DELETE FROM x_cms_form WHERE id = $1", vec![form_id]).await;
    }

    /// t573 / t561 遗留：/form/list/app/{appId} 与 /form/filter/list/* 五个别名必须收口到 Session + creator/admin。
    #[tokio::test]
    async fn b1_cms_form_list_app_and_filter_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let form_id = format!("r6a1-t573-form-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t573-form-canary";
        let definition = format!("{{\"canary\":\"{CANARY}\"}}");
        exec(
            &pool,
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t573-app', 'r6a1-t573-form', $2, 'draft', $3)",
            vec![form_id.clone(), definition, A.to_string()],
        )
        .await;

        let cases: [(&str, &str); 5] = [
            ("GET", "/form/list/app/r6a1-t573-app"),
            ("PUT", "/form/filter/list/any/next/20/app/r6a1-t573-app"),
            (
                "POST",
                "/form/filter/list/any/next/20/app/r6a1-t573-app/mockputtopost",
            ),
            ("PUT", "/form/filter/list/any/prev/20/app/r6a1-t573-app"),
            (
                "POST",
                "/form/filter/list/any/prev/20/app/r6a1-t573-app/mockputtopost",
            ),
        ];
        for (method, uri) in cases {
            let (anon, anon_body) = call(&pool, method, uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {method} {uri} 必须 401: {anon_body}"
            );
            let (b_status, b_body) = call(&pool, method, uri, Some(B)).await;
            assert_eq!(
                b_status,
                axum::http::StatusCode::OK,
                "B {method} {uri}: {b_body}"
            );
            assert!(
                !b_body.contains(CANARY) && !b_body.contains(&form_id),
                "B 不得经 {method} {uri} 读到 A 的表单: {b_body}"
            );
            for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, method, uri, Some(who)).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::OK,
                    "{label} {method} {uri}: {body}"
                );
                assert!(
                    body.contains(&form_id),
                    "{label} 应经 {method} {uri} 看到表单: {body}"
                );
            }
        }

        exec(&pool, "DELETE FROM x_cms_form WHERE id = $1", vec![form_id]).await;
    }

    /// t573 / t561 遗留：formfield 两条列表别名须按所属表单 creator/admin 收口并显式投影。
    #[tokio::test]
    async fn b1_cms_form_field_list_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let form_id = format!("r6a1-t573-fform-{}", uuid::Uuid::new_v4());
        let field_id = format!("r6a1-t573-ffield-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t573-field-canary";
        exec(
            &pool,
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t573-app', 'r6a1-t573-form', '{}', 'draft', $2)",
            vec![form_id.clone(), A.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_form_field (id, form_id, field_name, field_type, config) VALUES ($1, $2, $3, 'text', '{}')",
            vec![field_id.clone(), form_id.clone(), CANARY.to_string()],
        )
        .await;

        let cases: [(&str, &str); 2] = [
            ("GET", "/form/list/formfield/appInfo/r6a1-t573-app"),
            ("GET", "/form/list/any/formfield"),
        ];
        for (method, uri) in cases {
            let (anon, anon_body) = call(&pool, method, uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {method} {uri} 必须 401: {anon_body}"
            );
            let (b_status, b_body) = call(&pool, method, uri, Some(B)).await;
            assert_eq!(
                b_status,
                axum::http::StatusCode::OK,
                "B {method} {uri}: {b_body}"
            );
            assert!(
                !b_body.contains(CANARY) && !b_body.contains(&field_id),
                "B 不得经 {method} {uri} 读到 A 的字段: {b_body}"
            );
            for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, method, uri, Some(who)).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::OK,
                    "{label} {method} {uri}: {body}"
                );
                assert!(
                    body.contains(&field_id),
                    "{label} 应经 {method} {uri} 看到字段: {body}"
                );
            }
        }

        exec(
            &pool,
            "DELETE FROM x_cms_form_field WHERE id = $1",
            vec![field_id],
        )
        .await;
        exec(&pool, "DELETE FROM x_cms_form WHERE id = $1", vec![form_id]).await;
    }

    /// t573 / t561 遗留：templateform_list* 四个别名须收口到 Session + creator/admin。
    #[tokio::test]
    async fn b1_cms_templateform_list_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let form_id = format!("r6a1-t573-tform-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t573-template-canary";
        let definition = format!("{{\"canary\":\"{CANARY}\"}}");
        exec(
            &pool,
            "INSERT INTO x_cms_form_v2 (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t573-app', 'r6a1-t573-tform', $2, 'draft', $3)",
            vec![form_id.clone(), definition, A.to_string()],
        )
        .await;

        let cases: [(&str, &str); 4] = [
            ("GET", "/templateform/list"),
            ("GET", "/templateform/list/category"),
            ("PUT", "/templateform/list/category"),
            ("POST", "/templateform/list/category/mockputtopost"),
        ];
        for (method, uri) in cases {
            let (anon, anon_body) = call(&pool, method, uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {method} {uri} 必须 401: {anon_body}"
            );
            let (b_status, b_body) = call(&pool, method, uri, Some(B)).await;
            assert_eq!(
                b_status,
                axum::http::StatusCode::OK,
                "B {method} {uri}: {b_body}"
            );
            assert!(
                !b_body.contains(CANARY) && !b_body.contains(&form_id),
                "B 不得经 {method} {uri} 读到 A 的模板表单: {b_body}"
            );
            for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, method, uri, Some(who)).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::OK,
                    "{label} {method} {uri}: {body}"
                );
                assert!(
                    body.contains(&form_id),
                    "{label} 应经 {method} {uri} 看到模板表单: {body}"
                );
            }
        }

        exec(
            &pool,
            "DELETE FROM x_cms_form_v2 WHERE id = $1",
            vec![form_id],
        )
        .await;
    }

    /// t523 / t517-2: script_list_* 全表导出（含 script_content）必须收口到管理员。
    #[tokio::test]
    async fn b1_cms_script_list_requires_admin_and_hides_script_content() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let script_id = format!("r6a1-t523-script-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "r6a1-t523-source-canary";
        exec(
            &pool,
            "INSERT INTO x_cms_script (id, app_id, name, script_content, creator) VALUES ($1, 'r6a1-t523-app', 'r6a1-t523-name', $2, $3)",
            vec![script_id.clone(), CANARY.to_string(), A.to_string()],
        )
        .await;

        let routes = [
            ("GET", "/script/list/app/r6a1-t523-app/name/r6a1-t523-name"),
            ("GET", "/script/list/app/flag"),
            ("POST", "/script/list/paging/1/size/10"),
            ("GET", "/script/list/any/next/10"),
            ("GET", "/script/list/any/prev/10"),
        ];
        for (method, uri) in routes {
            let (anon, anon_body) = call(&pool, method, uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 {method} {uri} 必须 401: {anon_body}"
            );
            for (who, label) in [(A, "普通用户 A"), (B, "普通用户 B")] {
                let (status, body) = call(&pool, method, uri, Some(who)).await;
                assert!(
                    status == axum::http::StatusCode::FORBIDDEN
                        || status == axum::http::StatusCode::OK,
                    "{label} {method} {uri} 只允许 403/200，实际 {status}: {body}"
                );
                assert!(
                    !body.contains(CANARY) && !body.contains(&script_id),
                    "{label} {method} {uri} 不得读到脚本源码或行: {body}"
                );
            }
            let (admin_status, admin_body) = call(&pool, method, uri, Some(ADMIN)).await;
            assert_eq!(
                admin_status,
                axum::http::StatusCode::OK,
                "管理员 {method} {uri} 应放行: {admin_body}"
            );
        }

        exec(
            &pool,
            "DELETE FROM x_cms_script WHERE id = $1",
            vec![script_id],
        )
        .await;
    }

    /// t524 / t517-3: correlation_list_* 必须先有会话、按 docId 读门并按 doc_id 过滤。
    #[tokio::test]
    async fn b1_cms_correlation_list_requires_session_doc_gate_and_doc_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let draft_doc = format!("r6a1-t524-draft-doc-{}", uuid::Uuid::new_v4());
        let pub_doc = format!("r6a1-t524-pub-doc-{}", uuid::Uuid::new_v4());
        let draft_corr = format!("r6a1-t524-draft-corr-{}", uuid::Uuid::new_v4());
        let pub_corr = format!("r6a1-t524-pub-corr-{}", uuid::Uuid::new_v4());
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) VALUES ($1, 'r6a1-t524-title', 'r6a1-t524-body', $2, $2, 'draft')",
            vec![draft_doc.clone(), A.to_string()],
        )
        .await;
        exec(
            &pool,
            "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status) VALUES ($1, 'r6a1-t524-title', 'r6a1-t524-body', $2, $2, 'published')",
            vec![pub_doc.clone(), A.to_string()],
        )
        .await;
        for (corr, doc) in [(&draft_corr, &draft_doc), (&pub_corr, &pub_doc)] {
            exec(
                &pool,
                "INSERT INTO x_cms_correlation (id, doc_id, related_doc_id) VALUES ($1, $2, 'r6a1-t524-related')",
                vec![corr.to_string(), doc.to_string()],
            )
            .await;
        }

        for uri in [
            format!("/correlation/list/doc/{draft_doc}"),
            format!("/correlation/list/doc/{draft_doc}/site/any"),
        ] {
            let (anon, anon_body) = call(&pool, "GET", &uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 GET {uri} 必须 401: {anon_body}"
            );
            let (b_status, b_body) = call(&pool, "GET", &uri, Some(B)).await;
            assert!(
                b_status == axum::http::StatusCode::FORBIDDEN
                    || b_status == axum::http::StatusCode::NOT_FOUND,
                "B 对 A 草稿 GET {uri} 应被拒绝，实际 {b_status}: {b_body}"
            );
            assert!(
                !b_body.contains(&draft_corr),
                "B 不得读到 A 草稿关联行: {b_body}"
            );
            for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, "GET", &uri, Some(who)).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::OK,
                    "{label} GET {uri} 应放行: {body}"
                );
                assert!(
                    body.contains(&draft_corr),
                    "{label} 应看到本人草稿关联行: {body}"
                );
                assert!(
                    !body.contains(&pub_corr),
                    "{label} 不得跨 docId 看到其它关联行: {body}"
                );
            }
        }

        let uri = format!("/correlation/list/doc/{pub_doc}");
        let (b_status, b_body) = call(&pool, "GET", &uri, Some(B)).await;
        assert_eq!(
            b_status,
            axum::http::StatusCode::OK,
            "B 可读已发布文档关联行: {b_body}"
        );
        assert!(
            b_body.contains(&pub_corr),
            "B 应看到已发布文档关联行: {b_body}"
        );
        assert!(
            !b_body.contains(&draft_corr),
            "B 不得跨 docId 看到草稿关联行: {b_body}"
        );

        exec(
            &pool,
            "DELETE FROM x_cms_correlation WHERE id = $1",
            vec![draft_corr],
        )
        .await;
        exec(
            &pool,
            "DELETE FROM x_cms_correlation WHERE id = $1",
            vec![pub_corr],
        )
        .await;
        exec(
            &pool,
            "DELETE FROM x_cms_data_document WHERE id = $1",
            vec![draft_doc],
        )
        .await;
        exec(
            &pool,
            "DELETE FROM x_cms_data_document WHERE id = $1",
            vec![pub_doc],
        )
        .await;
    }

    /// t586 / t581 F1：/form/{id}/appinfo/{appFlag}（form_get_with_appinfo_u3）须 Session + creator/admin。
    #[tokio::test]
    async fn b1_cms_form_get_with_appinfo_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        let form_id = format!("r6a1-t586-{}", uuid::Uuid::new_v4());
        const CANARY: &str = "canary-r6a1-t586";
        let definition = format!("{{\"canary\":\"{CANARY}\"}}");
        exec(
            &pool,
            "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t586-app', 'r6a1-t586-form', $2, 'draft', $3)",
            vec![form_id.clone(), definition, A.to_string()],
        )
        .await;

        let uri = format!("/form/{form_id}/appinfo/r6a1-t586-app");
        let (anon, anon_body) = call(&pool, "GET", &uri, None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 GET {uri} 必须 401: {anon_body}"
        );
        let (b_status, b_body) = call(&pool, "GET", &uri, Some(B)).await;
        assert_eq!(
            b_status,
            axum::http::StatusCode::OK,
            "B GET {uri}: {b_body}"
        );
        assert!(
            !b_body.contains(CANARY) && !b_body.contains(&form_id),
            "B 不得经 GET {uri} 读到 A 的表单: {b_body}"
        );
        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", &uri, Some(who)).await;
            assert_eq!(
                status,
                axum::http::StatusCode::OK,
                "{label} GET {uri}: {body}"
            );
            assert!(
                body.contains(CANARY) && body.contains(&form_id),
                "{label} 应经 GET {uri} 看到本人/管辖表单: {body}"
            );
        }

        exec(&pool, "DELETE FROM x_cms_form WHERE id = $1", vec![form_id]).await;
    }

    /// t607 / t587 F1：form v2 运行时读口（id/lookup × desktop/mobile × anonymous/登录路径）
    /// 均须 Session + 发布态/属主/admin 门，draft 的 `x_cms_form.definition` 仅 creator/admin 可读。
    #[tokio::test]
    async fn b1_cms_form_v2_runtime_reads_require_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        const DRAFT_CANARY: &str = "canary-r6a1-t607-draft";
        const PUB_CANARY: &str = "canary-r6a1-t607-pub";
        let draft_form = format!("r6a1-t607-form-{}", uuid::Uuid::new_v4());
        let pub_form = format!("r6a1-t607-pub-{}", uuid::Uuid::new_v4());
        let draft_doc = format!("r6a1-t607-doc-{}", uuid::Uuid::new_v4());
        let pub_doc = format!("r6a1-t607-pubdoc-{}", uuid::Uuid::new_v4());
        let draft_def = format!(
            "{{\"pcData\":{{\"canary\":\"{DRAFT_CANARY}\"}},\"mobileData\":{{\"canary\":\"{DRAFT_CANARY}\"}}}}"
        );
        let pub_def = format!(
            "{{\"pcData\":{{\"canary\":\"{PUB_CANARY}\"}},\"mobileData\":{{\"canary\":\"{PUB_CANARY}\"}}}}"
        );
        for (id, def, status) in [
            (&draft_form, &draft_def, "draft"),
            (&pub_form, &pub_def, "published"),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t607-app', 'r6a1-t607-form', $2, $3, $4)",
                vec![id.clone(), def.clone(), status.to_string(), A.to_string()],
            )
            .await;
        }
        for (id, form, status) in [
            (&draft_doc, &draft_form, "draft"),
            (&pub_doc, &pub_form, "published"),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_data_document (id, title, content, author_id, creator, status, form_id) VALUES ($1, 'r6a1-t607-doc', '', $2, $2, $3, $4)",
                vec![
                    id.clone(),
                    A.to_string(),
                    status.to_string(),
                    form.clone(),
                ],
            )
            .await;
        }

        let draft_uris = [
            format!("/anonymous/form/v2/{draft_form}"),
            format!("/anonymous/form/v2/{draft_form}/mobile"),
            format!("/form/v2/{draft_form}"),
            format!("/form/v2/{draft_form}/mobile"),
            format!("/anonymous/form/v2/lookup/document/{draft_doc}"),
            format!("/anonymous/form/v2/lookup/document/{draft_doc}/mobile"),
            format!("/form/v2/lookup/document/{draft_doc}"),
            format!("/form/v2/lookup/document/{draft_doc}/mobile"),
        ];
        let pub_uris = [
            format!("/anonymous/form/v2/{pub_form}"),
            format!("/anonymous/form/v2/{pub_form}/mobile"),
            format!("/form/v2/{pub_form}"),
            format!("/form/v2/{pub_form}/mobile"),
            format!("/anonymous/form/v2/lookup/document/{pub_doc}"),
            format!("/anonymous/form/v2/lookup/document/{pub_doc}/mobile"),
            format!("/form/v2/lookup/document/{pub_doc}"),
            format!("/form/v2/lookup/document/{pub_doc}/mobile"),
        ];

        for uri in &draft_uris {
            let (anon, anon_body) = call(&pool, "GET", uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 GET {uri} 必须 401: {anon_body}"
            );
            assert!(
                !anon_body.contains(DRAFT_CANARY),
                "匿名响应不得含 draft canary: {anon_body}"
            );
            let (b_status, b_body) = call(&pool, "GET", uri, Some(B)).await;
            assert!(
                matches!(
                    b_status,
                    axum::http::StatusCode::FORBIDDEN | axum::http::StatusCode::NOT_FOUND
                ),
                "B GET {uri} 必须 403/404，实际 {b_status}: {b_body}"
            );
            assert!(
                !b_body.contains(DRAFT_CANARY),
                "B 不得读到 A 的 draft canary: {b_body}"
            );
            for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, "GET", uri, Some(who)).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::OK,
                    "{label} GET {uri}: {body}"
                );
                assert!(
                    body.contains(DRAFT_CANARY) && body.contains(&draft_form),
                    "{label} 应读到 draft 表单定义: {body}"
                );
            }
        }
        for uri in &pub_uris {
            let (anon, anon_body) = call(&pool, "GET", uri, None).await;
            assert_eq!(
                anon,
                axum::http::StatusCode::UNAUTHORIZED,
                "匿名 GET {uri} 必须 401: {anon_body}"
            );
            assert!(
                !anon_body.contains(PUB_CANARY),
                "匿名响应不得含 published canary: {anon_body}"
            );
            for (who, label) in [(B, "B"), (A, "A"), (ADMIN, "管理员")] {
                let (status, body) = call(&pool, "GET", uri, Some(who)).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::OK,
                    "{label} GET {uri} 应可读 published: {body}"
                );
                assert!(
                    body.contains(PUB_CANARY) && body.contains(&pub_form),
                    "{label} 应读到 published 定义: {body}"
                );
            }
        }

        for id in [&draft_doc, &pub_doc] {
            exec(
                &pool,
                "DELETE FROM x_cms_data_document WHERE id = $1",
                vec![id.clone()],
            )
            .await;
        }
        for id in [&draft_form, &pub_form] {
            exec(
                &pool,
                "DELETE FROM x_cms_form WHERE id = $1",
                vec![id.clone()],
            )
            .await;
        }
    }

    /// t623 / t591-C1：`/formversion/list/form/{formId}` 与 `formversion_id` 同口径
    /// （Session + cms_gate_published_read("x_cms_form_v2")），且显式投影，
    /// 不得把 `x_cms_form_v2` 草稿整行（含 deleted_at 等内部列）泄漏给越权调用方。
    #[tokio::test]
    async fn b1_cms_formversion_list_form_requires_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        const DRAFT_CANARY: &str = "canary-r6a1-t623-draft";
        const PUB_CANARY: &str = "canary-r6a1-t623-pub";
        let draft_version = format!("r6a1-t623-draft-{}", uuid::Uuid::new_v4());
        let pub_version = format!("r6a1-t623-pub-{}", uuid::Uuid::new_v4());
        let draft_def = format!("{{\"pcData\":{{\"canary\":\"{DRAFT_CANARY}\"}}}}");
        let pub_def = format!("{{\"pcData\":{{\"canary\":\"{PUB_CANARY}\"}}}}");
        for (id, def, status) in [
            (&draft_version, &draft_def, "draft"),
            (&pub_version, &pub_def, "published"),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_form_v2 (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t623-app', 'r6a1-t623-form', $2, $3, $4)",
                vec![
                    id.clone(),
                    def.clone(),
                    status.to_string(),
                    A.to_string(),
                ],
            )
            .await;
        }

        let draft_uri = format!("/formversion/list/form/{draft_version}");
        let (anon, anon_body) = call(&pool, "GET", &draft_uri, None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 GET {draft_uri} 必须 401: {anon_body}"
        );
        assert!(
            !anon_body.contains(DRAFT_CANARY),
            "匿名响应不得含 draft canary: {anon_body}"
        );
        let (b_status, b_body) = call(&pool, "GET", &draft_uri, Some(B)).await;
        assert!(
            matches!(
                b_status,
                axum::http::StatusCode::FORBIDDEN | axum::http::StatusCode::NOT_FOUND
            ),
            "B GET {draft_uri} 必须 403/404，实际 {b_status}: {b_body}"
        );
        assert!(
            !b_body.contains(DRAFT_CANARY),
            "B 不得读到 A 的 draft canary: {b_body}"
        );
        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", &draft_uri, Some(who)).await;
            assert_eq!(
                status,
                axum::http::StatusCode::OK,
                "{label} GET {draft_uri}: {body}"
            );
            assert!(
                body.contains(DRAFT_CANARY) && body.contains(&draft_version),
                "{label} 应读到 draft 表单版本: {body}"
            );
            assert!(
                !body.contains("deleted_at"),
                "{label} 响应应为显式投影，不得含内部列 deleted_at: {body}"
            );
        }

        let pub_uri = format!("/formversion/list/form/{pub_version}");
        let (anon, anon_body) = call(&pool, "GET", &pub_uri, None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 GET {pub_uri} 必须 401: {anon_body}"
        );
        assert!(
            !anon_body.contains(PUB_CANARY),
            "匿名响应不得含 published canary: {anon_body}"
        );
        for (who, label) in [(B, "B"), (A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", &pub_uri, Some(who)).await;
            assert_eq!(
                status,
                axum::http::StatusCode::OK,
                "{label} GET {pub_uri} 应可读 published: {body}"
            );
            assert!(
                body.contains(PUB_CANARY) && body.contains(&pub_version),
                "{label} 应读到 published 版本定义: {body}"
            );
            assert!(
                !body.contains("deleted_at"),
                "{label} 响应应为显式投影，不得含内部列 deleted_at: {body}"
            );
        }

        for id in [&draft_version, &pub_version] {
            exec(
                &pool,
                "DELETE FROM x_cms_form_v2 WHERE id = $1",
                vec![id.clone()],
            )
            .await;
        }
    }

    /// t638 / t634-1：`GET /viewrecord/person/{person}` 为本人私有浏览记录，
    /// 匿名 401、非本人 403（管理员放行），显式投影不含 deleted_at。
    #[tokio::test]
    async fn b1_cms_viewrecord_by_person_requires_session_and_owner_scope() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        const CANARY: &str = "canary-r6a1-t638-viewrecord";
        let record_id = format!("r6a1-t638-vr-{}", uuid::Uuid::new_v4());
        exec(
            &pool,
            "INSERT INTO x_cms_viewrecord (id, doc_id, view_id, record_data, person_id) VALUES ($1, 'r6a1-t638-doc', 'r6a1-t638-view', $2, $3)",
            vec![record_id.clone(), CANARY.to_string(), A.to_string()],
        )
        .await;

        let uri = format!("/viewrecord/person/{A}");
        let (anon, anon_body) = call(&pool, "GET", &uri, None).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 GET {uri} 必须 401: {anon_body}"
        );
        assert!(
            !anon_body.contains(CANARY),
            "匿名不得读到 A 的浏览记录: {anon_body}"
        );
        let (b_status, b_body) = call(&pool, "GET", &uri, Some(B)).await;
        assert_eq!(
            b_status,
            axum::http::StatusCode::FORBIDDEN,
            "B GET {uri} 必须 403，实际 {b_status}: {b_body}"
        );
        assert!(
            !b_body.contains(CANARY),
            "B 不得读到 A 的浏览记录: {b_body}"
        );
        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) = call(&pool, "GET", &uri, Some(who)).await;
            assert_eq!(
                status,
                axum::http::StatusCode::OK,
                "{label} GET {uri}: {body}"
            );
            assert!(
                body.contains(CANARY) && body.contains(&record_id),
                "{label} 应读到本人/管辖浏览记录: {body}"
            );
            assert!(
                !body.contains("deleted_at"),
                "{label} 响应应为显式投影，不得含内部列 deleted_at: {body}"
            );
        }

        exec(
            &pool,
            "DELETE FROM x_cms_viewrecord WHERE id = $1",
            vec![record_id],
        )
        .await;
    }

    /// t638 / t634-2：`POST /form/submit` 只校验已发布或本人/管理员表单，
    /// 不得回显他人 draft 的必填 label（防 draft 结构探针与 ID 存在性 oracle）。
    #[tokio::test]
    async fn b1_cms_form_submit_requires_session_and_published_gate() {
        let Some(pool) = pool().await else {
            return;
        };
        seed_admin(&pool).await;
        const DRAFT_CANARY: &str = "canary-r6a1-t638-draft-label";
        const PUB_CANARY: &str = "canary-r6a1-t638-pub-label";
        let draft_form = format!("r6a1-t638-form-draft-{}", uuid::Uuid::new_v4());
        let pub_form = format!("r6a1-t638-form-pub-{}", uuid::Uuid::new_v4());
        let draft_def = format!(
            "{{\"moduleList\":{{\"m1\":{{\"required\":true,\"label\":\"{DRAFT_CANARY}\",\"name\":\"f1\"}}}}}}"
        );
        let pub_def = format!(
            "{{\"moduleList\":{{\"m1\":{{\"required\":true,\"label\":\"{PUB_CANARY}\",\"name\":\"f1\"}}}}}}"
        );
        for (id, def, status) in [
            (&draft_form, &draft_def, "draft"),
            (&pub_form, &pub_def, "published"),
        ] {
            exec(
                &pool,
                "INSERT INTO x_cms_form (id, app_id, name, definition, status, creator) VALUES ($1, 'r6a1-t638-app', 'r6a1-t638-form', $2, $3, $4)",
                vec![id.clone(), def.clone(), status.to_string(), A.to_string()],
            )
            .await;
        }

        let draft_body = serde_json::json!({"formId": draft_form, "data": {}});
        let (anon, anon_body) = call_json(&pool, "/form/submit", None, draft_body.clone()).await;
        assert_eq!(
            anon,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 POST /form/submit 必须 401: {anon_body}"
        );
        assert!(
            !anon_body.contains(DRAFT_CANARY),
            "匿名不得读到 draft label: {anon_body}"
        );
        let (b_status, b_body) =
            call_json(&pool, "/form/submit", Some(B), draft_body.clone()).await;
        assert!(
            b_status == axum::http::StatusCode::BAD_REQUEST
                || b_status == axum::http::StatusCode::FORBIDDEN
                || b_status == axum::http::StatusCode::NOT_FOUND,
            "B 读 A draft 必须被拒，实际 {b_status}: {b_body}"
        );
        assert!(
            !b_body.contains(DRAFT_CANARY) && b_body.contains("form not found"),
            "B 响应不得含 draft label 且须统一 form not found: {b_body}"
        );
        let missing_body = serde_json::json!({"formId": "r6a1-t638-nonexistent", "data": {}});
        let (missing_status, missing_out) =
            call_json(&pool, "/form/submit", Some(B), missing_body).await;
        assert_eq!(
            missing_status, b_status,
            "越权 draft 与不存在表单必须同状态码，避免 ID 存在性 oracle"
        );
        assert!(
            missing_out.contains("form not found"),
            "不存在表单应返回 form not found: {missing_out}"
        );
        for (who, label) in [(A, "A"), (ADMIN, "管理员")] {
            let (status, body) =
                call_json(&pool, "/form/submit", Some(who), draft_body.clone()).await;
            assert_eq!(
                status,
                axum::http::StatusCode::OK,
                "{label} POST /form/submit draft: {body}"
            );
            assert!(
                body.contains(DRAFT_CANARY),
                "{label} 应收到 draft 必填 label 校验错误: {body}"
            );
        }

        let pub_body = serde_json::json!({"formId": pub_form, "data": {}});
        let (anon_pub, anon_pub_body) =
            call_json(&pool, "/form/submit", None, pub_body.clone()).await;
        assert_eq!(
            anon_pub,
            axum::http::StatusCode::UNAUTHORIZED,
            "匿名 POST /form/submit published 必须 401: {anon_pub_body}"
        );
        assert!(
            !anon_pub_body.contains(PUB_CANARY),
            "匿名不得读到 published label: {anon_pub_body}"
        );
        for (who, label) in [(B, "B"), (A, "A"), (ADMIN, "管理员")] {
            let (status, body) =
                call_json(&pool, "/form/submit", Some(who), pub_body.clone()).await;
            assert_eq!(
                status,
                axum::http::StatusCode::OK,
                "{label} POST /form/submit published: {body}"
            );
            assert!(
                body.contains(PUB_CANARY),
                "{label} 应收到 published 必填 label 校验错误: {body}"
            );
        }

        for id in [&draft_form, &pub_form] {
            exec(
                &pool,
                "DELETE FROM x_cms_form WHERE id = $1",
                vec![id.clone()],
            )
            .await;
        }
    }
}
