// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t7 回归：#631 回收站清空事务、#777 bigint 参数、#778 RETURNING size。

use axum::{
    Json,
    extract::{Extension, Path},
};
use serde_json::json;

fn sess(person: &str) -> Extension<shared::session::Session> {
    Extension(shared::testing::test_session(person))
}

#[tokio::test]
async fn t631_t777_t778_file_update_and_recycle_transaction() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    const OWNER: &str = "t7-file-owner";
    const FILE_ID: &str = "t7-file-entity";
    let pool = shared::testing::test_pool();
    let c = pool.get().await.unwrap();
    c.execute("DELETE FROM FILE_FILE WHERE person = $1", &[&OWNER])
        .await
        .unwrap();
    c.execute(
        "DELETE FROM x_cms_data_document WHERE creator = $1",
        &[&OWNER],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_file WHERE creator = $1 OR id = $2",
        &[&OWNER, &FILE_ID],
    )
    .await
    .unwrap();
    c.execute("INSERT INTO x_file (id, creator, name, path, size, deleted_at) VALUES ($1, $2, 't7.txt', '/t7.txt', 128, NULL)", &[&FILE_ID, &OWNER]).await.unwrap();

    // #777/#778：仅改名/路径（不传 size）必须成功返回 size；再传 4096 必须落库。
    let r = crate::update_file_entity(
        Extension(pool.clone()),
        sess(OWNER),
        Path(FILE_ID.to_string()),
        Json(json!({"name": "t7-renamed.txt", "path": "/t7-renamed.txt"})),
    )
    .await
    .unwrap();
    let v = serde_json::to_value(&r.0).unwrap();
    assert_eq!(v["data"]["name"], "t7-renamed.txt");
    assert_eq!(v["data"]["size"], 128, "#778 RETURNING 必须包含 size");
    let r = crate::update_file_entity(
        Extension(pool.clone()),
        sess(OWNER),
        Path(FILE_ID.to_string()),
        Json(json!({"size": 4096})),
    )
    .await
    .unwrap();
    let v = serde_json::to_value(&r.0).unwrap();
    assert_eq!(
        v["data"]["size"], 4096,
        "#777 NULLIF(-1) 必须按 bigint 绑定"
    );

    // #631：第三次 DELETE 注入异常时，前两次 DELETE 必须回滚。
    c.execute(
        "INSERT INTO FILE_FILE (id, name, person, deleted_at) VALUES ('t7-f1', 't7-f1', $1, NOW())",
        &[&OWNER],
    )
    .await
    .unwrap();
    c.execute(
        "INSERT INTO x_cms_data_document (id, creator, deleted_at) VALUES ('t7-d1', $1, NOW())",
        &[&OWNER],
    )
    .await
    .unwrap();
    c.execute(
        "UPDATE x_file SET deleted_at = NOW() WHERE id = $1",
        &[&FILE_ID],
    )
    .await
    .unwrap();
    c.execute("CREATE OR REPLACE FUNCTION t7_file_delete_fail() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 't7 injected delete failure'; END; $$ LANGUAGE plpgsql", &[]).await.unwrap();
    c.execute("CREATE TRIGGER t7_file_delete_fail_trg BEFORE DELETE ON x_file FOR EACH ROW WHEN (OLD.creator = 't7-file-owner' AND OLD.deleted_at IS NOT NULL) EXECUTE FUNCTION t7_file_delete_fail()", &[]).await.unwrap();
    assert!(
        crate::recycle_empty(Extension(pool.clone()), sess(OWNER))
            .await
            .is_err()
    );
    let f1: i64 = c
        .query_one(
            "SELECT count(*)::bigint AS n FROM FILE_FILE WHERE id = 't7-f1'",
            &[],
        )
        .await
        .unwrap()
        .get("n");
    let d1: i64 = c
        .query_one(
            "SELECT count(*)::bigint AS n FROM x_cms_data_document WHERE id = 't7-d1'",
            &[],
        )
        .await
        .unwrap()
        .get("n");
    assert_eq!(f1, 1, "#631 第一次 DELETE 必须回滚");
    assert_eq!(d1, 1, "#631 第二次 DELETE 必须回滚");
    c.execute(
        "DROP TRIGGER IF EXISTS t7_file_delete_fail_trg ON x_file",
        &[],
    )
    .await
    .unwrap();
    c.execute("DROP FUNCTION IF EXISTS t7_file_delete_fail()", &[])
        .await
        .unwrap();
    let _ = crate::recycle_empty(Extension(pool.clone()), sess(OWNER))
        .await
        .unwrap();
    let f1: i64 = c
        .query_one(
            "SELECT count(*)::bigint AS n FROM FILE_FILE WHERE id = 't7-f1'",
            &[],
        )
        .await
        .unwrap()
        .get("n");
    assert_eq!(f1, 0, "#631 正常路径三次 DELETE 全部生效");

    c.execute("DELETE FROM FILE_FILE WHERE person = $1", &[&OWNER])
        .await
        .unwrap();
    c.execute(
        "DELETE FROM x_cms_data_document WHERE creator = $1",
        &[&OWNER],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_file WHERE creator = $1 OR id = $2",
        &[&OWNER, &FILE_ID],
    )
    .await
    .unwrap();
}
