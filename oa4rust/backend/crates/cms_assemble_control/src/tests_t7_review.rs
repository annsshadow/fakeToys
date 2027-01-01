// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t7 回归：#655/#656/#657 文档审核状态与事务一致性。

use axum::{
    Json,
    extract::{Extension, Path},
};
use serde_json::json;

fn sess(person: &str) -> Extension<shared::session::Session> {
    Extension(shared::testing::test_session(person))
}

async fn audit_count(client: &deadpool_postgres::Object, doc: &str) -> i64 {
    client
        .query_one(
            "SELECT count(*)::bigint AS n FROM x_cms_review_audit WHERE document_id = $1",
            &[&doc],
        )
        .await
        .unwrap()
        .get::<_, i64>("n")
}

#[tokio::test]
async fn t655_t656_t657_review_status_and_transaction() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    const OWNER: &str = "t7-cms-owner";
    const DOC: &str = "t7-cms-doc";
    const GONE: &str = "t7-cms-gone";
    const FAIL: &str = "t7-cms-fail";
    let pool = shared::testing::test_pool();
    let c = pool.get().await.unwrap();
    c.execute(
        "DELETE FROM x_cms_log WHERE doc_id = ANY($1)",
        &[&vec![DOC.to_string(), GONE.to_string(), FAIL.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_cms_review_audit WHERE document_id = ANY($1)",
        &[&vec![DOC.to_string(), GONE.to_string(), FAIL.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_cms_data_document WHERE id = ANY($1)",
        &[&vec![DOC.to_string(), GONE.to_string(), FAIL.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        concat!(
            "INSERT INTO auth_person (id, unique_id, name, pass",
            "word_hash) VALUES ($1, $1, 't7 owner', 'x') ON CONFLICT (id) DO NOTHING"
        ),
        &[&OWNER],
    )
    .await
    .unwrap();
    for id in [DOC, GONE, FAIL] {
        c.execute("INSERT INTO x_cms_data_document (id, app_id, category_id, title, status, creator) VALUES ($1, 't7-app', 't7-cat', 't7', 'draft', $2)", &[&id, &OWNER]).await.unwrap();
    }
    c.execute(
        "UPDATE x_cms_data_document SET deleted_at = NOW() WHERE id = $1",
        &[&GONE],
    )
    .await
    .unwrap();

    // #656：不存在和软删除的文档必须早退，审核表不得新增任何记录。
    let before = audit_count(&c, "t7-cms-missing").await;
    let r = crate::document_u2_publish_review(
        Extension(pool.clone()),
        sess(OWNER),
        Path("t7-cms-missing".to_string()),
        Json(json!({"opinion": "should not persist"})),
    )
    .await
    .unwrap();
    assert_eq!(r.0.r#type.as_deref(), Some("error"));
    assert_eq!(audit_count(&c, "t7-cms-missing").await, before);
    let r = crate::document_u2_publish_review(
        Extension(pool.clone()),
        sess(OWNER),
        Path(GONE.to_string()),
        Json(json!({"opinion": "should not persist"})),
    )
    .await
    .unwrap();
    assert_eq!(r.0.r#type.as_deref(), Some("error"));
    assert_eq!(audit_count(&c, GONE).await, 0);

    // #655：带意见退回写 canceled，能被“已退回”筛选识别。
    let r = crate::document_u2_publish_cancel_review(
        Extension(pool.clone()),
        sess(OWNER),
        Path(DOC.to_string()),
        Json(json!({"opinion": "退回修改"})),
    )
    .await
    .unwrap();
    assert_eq!(r.0.data.as_ref().unwrap()["cancelled"], true);
    let status: String = c
        .query_one(
            "SELECT status FROM x_cms_data_document WHERE id = $1",
            &[&DOC],
        )
        .await
        .unwrap()
        .get("status");
    assert_eq!(status, "canceled");
    assert_eq!(audit_count(&c, DOC).await, 1);
    let logs: i64 = c.query_one("SELECT count(*)::bigint AS n FROM x_cms_log WHERE doc_id = $1 AND operation_type = 'review_cancel'", &[&DOC]).await.unwrap().get("n");
    assert_eq!(logs, 1);

    // 有效文档带意见发布：状态与审核轨迹只变一次，响应以实际发布结果构造。
    let r = crate::document_u2_publish_review(
        Extension(pool.clone()),
        sess(OWNER),
        Path(DOC.to_string()),
        Json(json!({"opinion": "同意发布"})),
    )
    .await
    .unwrap();
    assert_eq!(r.0.data.as_ref().unwrap()["published"], true);
    let status: String = c
        .query_one(
            "SELECT status FROM x_cms_data_document WHERE id = $1",
            &[&DOC],
        )
        .await
        .unwrap()
        .get("status");
    assert_eq!(status, "published");
    assert_eq!(audit_count(&c, DOC).await, 2);

    // #657：状态 UPDATE 注入异常时，审核意见与操作日志必须回滚。
    c.execute("CREATE OR REPLACE FUNCTION t7_review_fail() RETURNS trigger AS $$ BEGIN IF NEW.status = 'published' OR NEW.status = 'canceled' THEN RAISE EXCEPTION 't7 injected update failure'; END IF; RETURN NEW; END; $$ LANGUAGE plpgsql", &[]).await.unwrap();
    c.execute("CREATE TRIGGER t7_review_fail_trg BEFORE UPDATE ON x_cms_data_document FOR EACH ROW WHEN (OLD.id = 't7-cms-fail') EXECUTE FUNCTION t7_review_fail()", &[]).await.unwrap();
    assert!(
        crate::document_u2_publish_review(
            Extension(pool.clone()),
            sess(OWNER),
            Path(FAIL.to_string()),
            Json(json!({"opinion": "fail publish"})),
        )
        .await
        .is_err()
    );
    assert_eq!(audit_count(&c, FAIL).await, 0);
    let status: String = c
        .query_one(
            "SELECT status FROM x_cms_data_document WHERE id = $1",
            &[&FAIL],
        )
        .await
        .unwrap()
        .get("status");
    assert_eq!(status, "draft");
    assert!(
        crate::document_u2_publish_cancel_review(
            Extension(pool.clone()),
            sess(OWNER),
            Path(FAIL.to_string()),
            Json(json!({"opinion": "fail cancel"})),
        )
        .await
        .is_err()
    );
    assert_eq!(audit_count(&c, FAIL).await, 0);
    c.execute(
        "DROP TRIGGER IF EXISTS t7_review_fail_trg ON x_cms_data_document",
        &[],
    )
    .await
    .unwrap();
    c.execute("DROP FUNCTION IF EXISTS t7_review_fail()", &[])
        .await
        .unwrap();

    c.execute(
        "DELETE FROM x_cms_log WHERE doc_id = ANY($1)",
        &[&vec![DOC.to_string(), GONE.to_string(), FAIL.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_cms_review_audit WHERE document_id = ANY($1)",
        &[&vec![DOC.to_string(), GONE.to_string(), FAIL.to_string()]],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_cms_data_document WHERE id = ANY($1)",
        &[&vec![DOC.to_string(), GONE.to_string(), FAIL.to_string()]],
    )
    .await
    .unwrap();
}
