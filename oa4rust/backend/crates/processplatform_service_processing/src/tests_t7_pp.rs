// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! t7 回归：#772 任务结束时间可空、#776 平移分钟 int4 绑定。

use axum::{
    Json,
    extract::{Extension, Path},
};
use serde_json::json;

fn sess(person: &str) -> Option<Extension<shared::session::Session>> {
    Some(Extension(shared::testing::test_session(person)))
}

#[tokio::test]
async fn t772_t776_process_complex_and_shift_time() {
    if !shared::testing::is_db_available().await {
        eprintln!("skip: PG unavailable");
        return;
    }
    const ADMIN: &str = "t7-pp-admin";
    const WORK: &str = "t7-pp-work";
    const TASK: &str = "t7-pp-task";
    const COMPLETED: &str = "t7-pp-completed";
    let pool = shared::testing::test_pool();
    let c = pool.get().await.unwrap();
    c.execute(
        "DELETE FROM x_task WHERE work = $1 OR id = $2",
        &[&WORK, &TASK],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_workcompleted WHERE work_id = $1 OR id = $2",
        &[&WORK, &COMPLETED],
    )
    .await
    .unwrap();
    c.execute("DELETE FROM x_work WHERE id = $1", &[&WORK])
        .await
        .unwrap();
    c.execute(
        concat!(
            "INSERT INTO auth_person (id, unique_id, name, pass",
            "word_hash) VALUES ($1, $1, 't7 pp admin', 'x') ON CONFLICT (id) DO NOTHING"
        ),
        &[&ADMIN],
    )
    .await
    .unwrap();
    c.execute("INSERT INTO auth_person_role (person_id, role_id, unit_id) SELECT $1, id, 't7-pp-unit' FROM auth_role WHERE name = 'admin' AND deleted_at IS NULL LIMIT 1 ON CONFLICT DO NOTHING", &[&ADMIN]).await.unwrap();
    c.execute(
        "INSERT INTO x_work (id, title, process, creator) VALUES ($1, 't7 work', 't7-process', $2)",
        &[&WORK, &ADMIN],
    )
    .await
    .unwrap();
    // #772：活动待办 end_time 为空时详情不得 panic。
    c.execute("INSERT INTO x_task (id, title, work, person, start_time, end_time) VALUES ($1, 't7 task', $2, $3, NOW(), NULL)", &[&TASK, &WORK, &ADMIN]).await.unwrap();
    let r = crate::process_id_complex(Extension(pool.clone()), sess(ADMIN), Path(WORK.to_string()))
        .await
        .unwrap();
    let v = serde_json::to_value(&r.0).unwrap();
    assert!(v["data"]["tasks"].is_array(), "#772 详情必须返回任务数组");
    assert_eq!(v["data"]["tasks"][0]["endTime"], "");

    // #776：指定实例与全量调整都必须以 int4 绑定 make_interval(mins => $1)。
    c.execute("INSERT INTO x_workcompleted (id, work_id, completed_time, creator) VALUES ($1, $2, NOW(), $3)", &[&COMPLETED, &WORK, &ADMIN]).await.unwrap();
    let before: i64 = c
        .query_one(
            "SELECT count(*)::bigint AS n FROM x_workcompleted WHERE id = $1",
            &[&COMPLETED],
        )
        .await
        .unwrap()
        .get("n");
    assert_eq!(before, 1);
    let r = crate::u2::wc_shift_time(
        Extension(pool.clone()),
        sess(ADMIN),
        Json(json!({"minutes": 30, "ids": [COMPLETED]})),
    )
    .await
    .unwrap();
    assert_eq!(
        r.0.data.as_ref().unwrap()["shifted"],
        1,
        "#776 指定实例平移成功"
    );
    let r = crate::u2::wc_shift_time(
        Extension(pool.clone()),
        sess(ADMIN),
        Json(json!({"minutes": -15})),
    )
    .await
    .unwrap();
    assert!(
        r.0.data.as_ref().unwrap()["shifted"].as_i64().unwrap() >= 1,
        "#776 全量平移成功"
    );

    c.execute(
        "DELETE FROM x_task WHERE work = $1 OR id = $2",
        &[&WORK, &TASK],
    )
    .await
    .unwrap();
    c.execute(
        "DELETE FROM x_workcompleted WHERE work_id = $1 OR id = $2",
        &[&WORK, &COMPLETED],
    )
    .await
    .unwrap();
    c.execute("DELETE FROM x_work WHERE id = $1", &[&WORK])
        .await
        .unwrap();
    c.execute(
        "DELETE FROM auth_person_role WHERE person_id = $1",
        &[&ADMIN],
    )
    .await
    .unwrap();
    c.execute("DELETE FROM auth_person WHERE id = $1", &[&ADMIN])
        .await
        .unwrap();
}
