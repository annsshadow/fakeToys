// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 身份唯一键解析（t178）。
//!
//! `auth_person.id` 与 `auth_person.unique_id` 是两列**独立**的唯一键，值可以碰撞
//! （攻击者把自己的 `unique_id` 注册成别人的 `id`）。任何
//! `unique_id = $1 OR id = $1` 的混用都会把碰撞者当成被撞者（t115 F2 / t131 B3 / t175）。
//! 本模块是唯一口径：unique_id 命中优先；仅当 id 也命中且指向**另一人**时判歧义，
//! 歧义一律拒绝（fail-closed），绝不 OR 混用。

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};

/// 身份解析查询：单行两列（unique_id 命中、id 命中），交由 [`classify`] 判定。
/// `$1` = 待解析标识（会话身份或登录名）。
pub const IDENTITY_LOOKUP_SQL: &str = "SELECT \
     (SELECT p.id FROM auth_person p WHERE p.unique_id = $1 LIMIT 1) AS by_unique_id, \
     (SELECT p.id FROM auth_person p WHERE p.id = $1 LIMIT 1) AS by_id";

/// 身份解析结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityResolution {
    /// 唯一确定的人（`auth_person.id`）。
    Resolved(String),
    /// 两列都没有命中。
    NotFound,
    /// `unique_id` 与 `id` 命中不同的人：拒绝，绝不猜。
    Ambiguous,
}

impl IdentityResolution {
    pub fn resolved_id(&self) -> Option<&str> {
        match self {
            IdentityResolution::Resolved(id) => Some(id.as_str()),
            _ => None,
        }
    }

    /// 失败即 None（供 fail-closed 调用点使用）。
    pub fn into_option(self) -> Option<String> {
        match self {
            IdentityResolution::Resolved(id) => Some(id),
            _ => None,
        }
    }
}

/// 纯判定：unique_id 优先；两列命中不同人 = 歧义。
pub fn classify(by_unique_id: Option<String>, by_id: Option<String>) -> IdentityResolution {
    match (by_unique_id, by_id) {
        (Some(u), Some(i)) if u != i => IdentityResolution::Ambiguous,
        (Some(u), _) => IdentityResolution::Resolved(u),
        (None, Some(i)) => IdentityResolution::Resolved(i),
        (None, None) => IdentityResolution::NotFound,
    }
}

/// 可嵌入 WHERE 的解析子查询，返回 `auth_person.id`（歧义/缺失为 NULL）：
/// 用法 `p.id = {resolve_expr("$1")}`。
///
/// `ph` 必须是代码内常量 `$N`，绝不来自用户输入（调用约定 + debug 断言）。
pub fn resolve_expr(ph: &str) -> String {
    debug_assert!(
        ph.strip_prefix('$')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        "resolve_expr ph must be $N, got {ph:?}"
    );
    format!(
        "(SELECT CASE \
           WHEN u.id IS NOT NULL AND i.id IS NOT NULL AND u.id <> i.id THEN NULL \
           ELSE COALESCE(u.id, i.id) END \
         FROM (SELECT (SELECT p.id FROM auth_person p WHERE p.unique_id = {ph} LIMIT 1) AS id) u, \
              (SELECT (SELECT p.id FROM auth_person p WHERE p.id = {ph} LIMIT 1) AS id) i)"
    )
}

/// 直接嵌入 `auth_person` 查询的谓词：`<alias>.id = {resolved caller}`。
///
/// 替代历史写法 `<alias>.unique_id = $N OR <alias>.id = $N`（跨列 OR 会在碰撞时
/// 把攻击者当成被撞者）。`alias` 只能是代码内常量表别名。
pub fn caller_id_is(alias: &str, ph: &str) -> String {
    debug_assert!(
        !alias.is_empty()
            && alias
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "caller_id_is alias must be a plain identifier, got {alias:?}"
    );
    format!("{alias}.id = {}", resolve_expr(ph))
}

/// 在 SeaORM 连接上解析；DB 错误、歧义、缺失一律 None（fail-closed）。
pub async fn resolve_person_id(db: &DatabaseConnection, ident: &str) -> Option<String> {
    let row = match db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            IDENTITY_LOOKUP_SQL,
            vec![ident.into()],
        ))
        .await
    {
        Ok(Some(row)) => row,
        _ => return None,
    };
    let by_unique_id: Option<String> = row.try_get("", "by_unique_id").ok()?;
    let by_id: Option<String> = row.try_get("", "by_id").ok()?;
    classify(by_unique_id, by_id).into_option()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{is_db_available, test_sea_orm_pool};

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn classify_prefers_unique_id_when_both_hit_the_same_person() {
        assert_eq!(
            classify(s("p1"), s("p1")),
            IdentityResolution::Resolved("p1".to_string())
        );
    }

    #[test]
    fn classify_resolves_single_column_hits() {
        assert_eq!(
            classify(s("p1"), None),
            IdentityResolution::Resolved("p1".to_string())
        );
        assert_eq!(
            classify(None, s("p2")),
            IdentityResolution::Resolved("p2".to_string())
        );
        assert_eq!(classify(None, None), IdentityResolution::NotFound);
    }

    #[test]
    fn classify_rejects_cross_column_collision() {
        assert_eq!(
            classify(s("attacker"), s("admin")),
            IdentityResolution::Ambiguous
        );
    }

    #[test]
    fn resolve_expr_uses_ph_and_no_or() {
        let expr = resolve_expr("$2");
        assert!(expr.contains("p.unique_id = $2"));
        assert!(expr.contains("p.id = $2"));
        assert!(!expr.contains("OR p.id"));
        assert!(!expr.contains("unique_id = $2 OR"));
    }

    /// 真库：碰撞时解析为 NULL，正常标识仍解析；旧 OR 会得到被撞者。
    #[tokio::test]
    async fn resolve_expr_is_fail_closed_on_cross_column_collision() {
        if !is_db_available().await {
            return;
        }
        let Ok(db) = test_sea_orm_pool().await else {
            return;
        };
        let owner = "t178-shared-owner";
        let owner_unique = "t178-shared-owner-u";
        let attacker = "t178-shared-attacker";
        for sql in [
            format!("DELETE FROM auth_person WHERE id IN ('{owner}', '{attacker}')"),
            format!(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ('{owner}', '{owner_unique}', 't178', 'x') ON CONFLICT (id) DO NOTHING"
            ),
            format!(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ('{attacker}', '{owner}', 't178', 'x') ON CONFLICT (id) DO NOTHING"
            ),
        ] {
            let _ = db
                .execute_raw(Statement::from_string(DbBackend::Postgres, sql))
                .await;
        }

        let resolve = |ident: &'static str| {
            let db = db.clone();
            async move {
                let expr = resolve_expr("$1");
                let sql = format!("SELECT ({expr}) AS pid");
                let row = db
                    .query_one_raw(Statement::from_sql_and_values(
                        DbBackend::Postgres,
                        sql,
                        vec![ident.into()],
                    ))
                    .await
                    .expect("resolve expr query");
                row.and_then(|r| r.try_get::<Option<String>>("", "pid").unwrap())
            }
        };

        // 碰撞：unique_id 命中 attacker、id 命中 owner → 歧义 → NULL。
        assert_eq!(resolve(owner).await, None, "collision must resolve to NULL");
        // 正常：unique_id 唯一命中。
        assert_eq!(resolve(owner_unique).await, Some(owner.to_string()));
        // 正常：id 唯一命中（无 unique 竞争者）。
        assert_eq!(resolve(attacker).await, Some(attacker.to_string()));

        let _ = db
            .execute_raw(Statement::from_string(
                DbBackend::Postgres,
                format!("DELETE FROM auth_person WHERE id IN ('{owner}', '{attacker}')"),
            ))
            .await;
    }
}
