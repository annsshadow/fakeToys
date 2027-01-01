// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! #746/#747/#748/#754/#755 回归：编译源码中的真实 SQL 字面量并在隔离事务中执行。

fn section(src: &str, from: &str, to: &str) -> String {
    let i = src
        .find(from)
        .unwrap_or_else(|| panic!("marker not found: {from}"));
    let rest = &src[i + from.len()..];
    let j = rest
        .find(to)
        .unwrap_or_else(|| panic!("end marker not found: {to}"));
    rest[..j].to_string()
}

/// 按 Rust 字符串字面量语义求值（含反斜线续行吞掉换行与下一行缩进），
/// 因此能捕获跨行 token 粘连。
fn rest_after(src: &str, from: &str) -> String {
    let i = src
        .find(from)
        .unwrap_or_else(|| panic!("marker not found: {from}"));
    src[i + from.len()..].to_string()
}

fn first_literal(src: &str) -> String {
    let start = src
        .find('"')
        .unwrap_or_else(|| panic!("no string literal in: {src}"));
    let bytes = src.as_bytes();
    let mut i = start + 1;
    let mut out = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    break;
                }
                match bytes[i] {
                    b'\n' => {
                        i += 1;
                        while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
                            i += 1;
                        }
                    }
                    b'n' => {
                        out.push('\n');
                        i += 1;
                    }
                    b'r' => {
                        out.push('\r');
                        i += 1;
                    }
                    b't' => {
                        out.push('\t');
                        i += 1;
                    }
                    b'"' => {
                        out.push('"');
                        i += 1;
                    }
                    b'\\' => {
                        out.push('\\');
                        i += 1;
                    }
                    other => {
                        out.push(other as char);
                        i += 1;
                    }
                }
            }
            b'"' => break,
            b => {
                out.push(b as char);
                i += 1;
            }
        }
    }
    out
}

fn unit2_sql(marker: &str, end: &str) -> String {
    first_literal(&section(include_str!("endpoints_unit2.rs"), marker, end))
}

fn duty2_sql(marker: &str, end: &str) -> String {
    first_literal(&section(include_str!("endpoints_duty2.rs"), marker, end))
}

fn group2_sql(marker: &str, end: &str) -> String {
    first_literal(&section(include_str!("endpoints_group2.rs"), marker, end))
}

fn org_sql(marker: &str, end: &str) -> String {
    first_literal(&section(include_str!("endpoints_org.rs"), marker, end))
}

#[test]
fn t748_no_continuation_token_merge() {
    let tree = unit2_sql("pub async fn unit_list_unit_tree", "let flags =");
    assert!(
        tree.contains("seeds.id UNION"),
        "unit tree SQL merged tokens: {tree}"
    );
    let gtree = group2_sql(
        "pub async fn group_list_group_tree",
        "const CHILD_COUNT_SQL",
    );
    assert!(
        gtree.contains("seeds.id UNION"),
        "group tree SQL merged tokens: {gtree}"
    );
    let sup_chain = first_literal(&section(
        include_str!("endpoints_unit2.rs"),
        "const SUP_CHAIN_OF_IDENTITY_UNIT",
        "async fn unit_pick_on_identity_chain",
    ));
    assert!(
        sup_chain.contains("IS NULL UNION SELECT"),
        "SUP_CHAIN merged tokens: {sup_chain}"
    );
    let sup_nested = unit2_sql("async fn sup_nested_of_units", "let client =");
    assert!(
        sup_nested.contains("IS NULL UNION"),
        "sup_nested merged tokens: {sup_nested}"
    );
    assert!(
        !sup_nested.contains("NULLUNION"),
        "sup_nested merged tokens: {sup_nested}"
    );
}

#[test]
fn t746_distinct_order_by_matches_projection() {
    let src = include_str!("endpoints_unit2.rs");
    for marker in ["async fn units_of_identities", "async fn units_of_persons"] {
        let s = section(src, marker, "let client =");
        if s.contains("SELECT DISTINCT") {
            assert!(
                s.contains("SELECT DISTINCT u.id, u.level"),
                "DISTINCT projection must include ORDER BY key u.level: {s}"
            );
        }
    }
    let duty = duty2_sql("let final_sql = if objects", "let client =");
    assert!(
        !duty.contains("SELECT DISTINCT d.identity_id") || duty.contains("ORDER BY d.identity_id"),
        "DISTINCT identity_id must order by projected column: {duty}"
    );
}

#[test]
fn t747_sup_cte_projects_parent_id() {
    let sql = org_sql("let sup_rows = client", "value = sup_rows");
    assert!(
        sql.contains("SELECT id, parent_id FROM x_org_unit"),
        "ancestor CTE anchor must project parent_id: {sql}"
    );
    assert!(
        sql.contains("SELECT u.id, u.parent_id FROM x_org_unit u JOIN sup"),
        "ancestor CTE recursive arm must project parent_id: {sql}"
    );
}

#[test]
fn t754_attr_duty_queries_qualify_id() {
    let src = include_str!("endpoints_unit2.rs");
    let attr = section(src, "async fn attr_units", "let client =");
    assert!(
        !attr.contains("if objects { UNIT_COLS } else { \"id\" }"),
        "attr_units uses unqualified id/UNIT_COLS in JOIN: {attr}"
    );
    let duty = section(src, "async fn duty_units", "let client =");
    assert!(
        !duty.contains("if objects { UNIT_COLS } else { \"id\" }"),
        "duty_units uses unqualified id/UNIT_COLS in JOIN: {duty}"
    );
}

#[test]
fn t755_sup_nested_walks_upwards() {
    let sql = unit2_sql("async fn sup_nested_of_units", "let client =");
    assert!(
        !sql.contains("ON u.parent_id = s.id"),
        "sup_nested anchor must walk upwards from seeds, not downwards: {sql}"
    );
    assert!(
        sql.contains("ON u.id = s.parent_id"),
        "sup_nested anchor: {sql}"
    );
}

/// 在真实 PostgreSQL 事务中执行编译后的 SQL，事务末尾回滚以隔离测试数据。
#[tokio::test]
async fn t746_747_748_754_755_real_postgres() {
    if !shared::testing::is_db_available().await {
        eprintln!("t746..755 real postgres test skipped: no database available");
        return;
    }
    let pool = shared::testing::test_pool();
    let mut client = pool.get().await.unwrap();
    let tx = client.transaction().await.unwrap();
    tx.execute("INSERT INTO x_org_unit (id, name, parent_id, level) VALUES ('t7-r', 't7-root', NULL, 1), ('t7-c', 't7-child', 't7-r', 2)", &[]).await.unwrap();
    tx.execute("INSERT INTO x_org_group (id, name, parent_id, unit_id) VALUES ('t7-gr', 't7-groot', NULL, 't7-r'), ('t7-gc', 't7-gchild', 't7-gr', 't7-r')", &[]).await.unwrap();
    tx.execute(
        "INSERT INTO x_org_person (id, name, unit_id) VALUES ('t7-p', 't7-person', 't7-c')",
        &[],
    )
    .await
    .unwrap();
    tx.execute("INSERT INTO x_org_identity (id, name, unit_id, person_id) VALUES ('t7-i', 't7-ident', 't7-c', 't7-p')", &[]).await.unwrap();
    tx.execute("INSERT INTO x_org_unit_attribute (id, unit_id, attribute_key, attribute_value) VALUES ('t7-a', 't7-c', 't7-key', 't7-val')", &[]).await.unwrap();
    tx.execute("INSERT INTO x_org_duty (id, name, unit_id, identity_id) VALUES ('t7-d', 't7-duty', 't7-c', 't7-ident')", &[]).await.unwrap();

    let flags = vec!["t7-r".to_string()];
    let unit_tree = unit2_sql("pub async fn unit_list_unit_tree", "let flags =");
    let rows = tx
        .query(&unit_tree, &[&flags])
        .await
        .expect("unit tree SQL must execute");
    assert_eq!(rows.len(), 2, "unit tree must contain root and child");

    let group_tree = group2_sql(
        "pub async fn group_list_group_tree",
        "const CHILD_COUNT_SQL",
    );
    let gflags = vec!["t7-gr".to_string()];
    let rows = tx
        .query(&group_tree, &[&gflags])
        .await
        .expect("group tree SQL must execute");
    assert_eq!(rows.len(), 2, "group tree must contain root and child");

    let sup_chain = first_literal(&section(
        include_str!("endpoints_unit2.rs"),
        "const SUP_CHAIN_OF_IDENTITY_UNIT",
        "async fn unit_pick_on_identity_chain",
    ));
    let flags = vec!["t7-i".to_string()];
    let sql = format!("{sup_chain} SELECT id FROM sup WHERE id = 't7-r'");
    let ident = "t7-i";
    let rows = tx
        .query(&sql, &[&ident])
        .await
        .expect("identity ancestor chain SQL must execute");
    assert_eq!(rows.len(), 1, "ancestor chain must reach root organization");

    let sup_nested = unit2_sql("async fn sup_nested_of_units", "let client =");
    let seeds = first_literal(&section(
        include_str!("endpoints_unit2.rs"),
        "const SEED_UNITS_OF_IDENTITIES",
        "pub async fn unit_list_identity_sup_nested",
    ));
    let sql = sup_nested
        .replace("{seeds}", &seeds)
        .replace("{cols}", "id");
    let rows = tx
        .query(&sql, &[&flags])
        .await
        .expect("sup_nested SQL must execute");
    let ids: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    assert_eq!(
        ids,
        vec!["t7-r"],
        "sup_nested must return ancestors, not the seed itself"
    );

    let attr = first_literal(&section(
        &section(
            include_str!("endpoints_unit2.rs"),
            "async fn attr_units",
            "let client =",
        ),
        "let sql = format!(",
        "if objects",
    ))
    .replace("{}", "u.id");
    let name = "t7-key";
    let attribute: Option<String> = Some("t7-val".to_string());
    let rows = tx
        .query(&attr, &[&name, &attribute])
        .await
        .expect("attr_units SQL must execute");
    assert_eq!(rows.len(), 1, "attr_units must return the attributed unit");

    let duty = first_literal(&section(
        &section(
            include_str!("endpoints_unit2.rs"),
            "async fn duty_units",
            "let client =",
        ),
        "let sql = format!(",
        "if objects",
    ))
    .replace("{}", "u.id");
    let name = "t7-duty";
    let identity: Option<String> = Some("t7-ident".to_string());
    let rows = tx
        .query(&duty, &[&name, &identity])
        .await
        .expect("duty_units SQL must execute");
    assert_eq!(rows.len(), 1, "duty_units must return the duty unit");

    let units_of_identities = first_literal(&rest_after(
        &section(
            include_str!("endpoints_unit2.rs"),
            "async fn units_of_identities",
            "let client =",
        ),
        "let sql = if objects",
    ));
    let rows = tx
        .query(&units_of_identities, &[&flags])
        .await
        .expect("units_of_identities SQL must execute");
    assert_eq!(
        rows.len(),
        1,
        "units_of_identities must return distinct unit ID"
    );

    let units_of_persons = first_literal(&rest_after(
        &section(
            include_str!("endpoints_unit2.rs"),
            "async fn units_of_persons",
            "let client =",
        ),
        "let sql = if objects",
    ));
    let pflags = vec!["t7-p".to_string()];
    let rows = tx
        .query(&units_of_persons, &[&pflags])
        .await
        .expect("units_of_persons SQL must execute");
    assert_eq!(
        rows.len(),
        1,
        "units_of_persons must return distinct unit ID"
    );

    let scope_sql = duty2_sql("let scope_sql = if recursive", "let client =");
    let final_sql = scope_sql
        .replacen(
            "SELECT d.id, d.name, d.unit_id, d.identity_id",
            "SELECT DISTINCT d.identity_id",
            1,
        )
        .replace("PICK_UNITS", "(id = ANY($1) OR name = ANY($1))")
        .replace("ORDER BY d.id", "ORDER BY d.identity_id");
    let names = vec!["t7-duty".to_string()];
    let rflags = vec!["t7-r".to_string()];
    let rows = tx
        .query(&final_sql, &[&rflags, &names])
        .await
        .expect("duty identity list SQL must execute");
    assert_eq!(
        rows.len(),
        1,
        "duty identity list must return distinct identity"
    );

    let has_person = org_sql("let sup_rows = client", "value = sup_rows");
    let supflags = vec!["t7-c".to_string()];
    let rows = tx
        .query(&has_person, &[&supflags])
        .await
        .expect("has_person ancestor CTE must execute");
    let ids: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    assert!(
        ids.contains(&"t7-r".to_string()),
        "has_person ancestor CTE must reach root: {ids:?}"
    );

    tx.rollback().await.unwrap();
}
