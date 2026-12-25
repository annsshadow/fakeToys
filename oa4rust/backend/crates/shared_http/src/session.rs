// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use base64::Engine;
use chrono::{Duration, NaiveDateTime, Utc};
use deadpool_postgres::Pool;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::config::{AuthConfig, DEFAULT_SESSION_TTL_SECONDS};
use crate::error::AppError;

// ──────────────────────────────────────────────────────────────────────────────
// session
//
// 会话存储（内存 + PostgreSQL 持久化）。单实例部署（2026-10-28 决策），
// 无跨实例缓存/吊销通道。SessionManager 由 main.rs 构造单一实例注入各 router
// 与认证中间件。
// ──────────────────────────────────────────────────────────────────────────────

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub person_unique: String,
    pub created_at: NaiveDateTime,
    pub expires_at: NaiveDateTime,
}

#[derive(Clone)]
pub struct SessionManager {
    pub sessions: Arc<RwLock<std::collections::HashMap<String, Session>>>,
    pub pool: Option<Pool>,
    pub hmac_secret: Option<String>,
    pub auth_config: AuthConfig,
    // 第 46 轮：无效 token 的负缓存（短 TTL + 容量上限）。
    // 伪造/过期 token 每次重放都直查 auth_session 会打穿连接池；
    // 负缓存让「已确认无效」的 token 在 TTL 内被快速拒绝。合法 token
    // 命中后进内存 sessions（正结果不缓存），无安全回归。
    negative_cache: Arc<std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>>,
    // O9：人员禁用状态缓存（TTL 30s）。改前 locked 只在登录时检查：
    // 禁用用户的在途会话一直有效到自然过期（O9 IDOR 矩阵实测：禁用身份
    // 在全部受保护路由上照常 200）。
    person_status_cache:
        Arc<tokio::sync::RwLock<std::collections::HashMap<String, (bool, std::time::Instant)>>>,
}

/// 负缓存 TTL：无效 token 在 5 秒内的重放不再查库。
const NEGATIVE_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(5);
/// 负缓存容量上限：超限先清过期项，仍满则逐出最旧条目（简单 LRU）。
const NEGATIVE_CACHE_MAX: usize = 1024;

/// O9：禁用状态缓存 TTL（有意取舍 = 30s，测试 `person_status_cache_ttl_is_pinned` 钉住）。
/// 调大 = 禁用后最坏生效延迟变大（安全回退），调小 = 每请求查库频次变高（性能）。
/// 变更必须同步改测试断言并在台账写明理由。
pub(crate) const PERSON_STATUS_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(30);

/// 缓存项是否新鲜（未过 TTL）。抽成纯函数以便边界测试不真等 30s。
fn person_status_entry_fresh(at: std::time::Instant) -> bool {
    at.elapsed() < PERSON_STATUS_CACHE_TTL
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    pub fn new() -> Self {
        Self::with_config(AuthConfig {
            public_origin: "http://localhost:3000".to_string(),
            cookie_secure: false,
            session_ttl_seconds: DEFAULT_SESSION_TTL_SECONDS,
        })
    }

    pub fn with_config(auth_config: AuthConfig) -> Self {
        let manager = Self {
            sessions: Arc::new(RwLock::new(std::collections::HashMap::new())),
            pool: None,
            hmac_secret: std::env::var("SESSION_HMAC_SECRET").ok(),
            auth_config,
            negative_cache: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            person_status_cache: Arc::new(tokio::sync::RwLock::new(
                std::collections::HashMap::new(),
            )),
        };
        manager.start_threshold_scanner().start_session_sweeper()
    }

    pub fn with_pool(pool: Pool) -> Self {
        Self::with_pool_and_config(
            pool,
            AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: DEFAULT_SESSION_TTL_SECONDS,
            },
        )
    }

    pub fn with_pool_and_config(pool: Pool, auth_config: AuthConfig) -> Self {
        let manager = Self {
            sessions: Arc::new(RwLock::new(std::collections::HashMap::new())),
            pool: Some(pool),
            hmac_secret: std::env::var("SESSION_HMAC_SECRET").ok(),
            auth_config,
            person_status_cache: Arc::new(tokio::sync::RwLock::new(
                std::collections::HashMap::new(),
            )),
            negative_cache: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        };
        manager.start_threshold_scanner().start_session_sweeper()
    }

    /// 周期性清理内存中已过期、且不会再被访问到的会话条目。
    /// validate_session 只在会话被再次访问时惰性清除；不活跃的过期条目
    /// 若无人清扫会随运行时长无限累积（内存泄漏）。
    fn start_session_sweeper(self) -> Self {
        let sweeper = self.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
            loop {
                interval.tick().await;
                sweeper.cleanup_expired_sessions().await;
            }
        });
        self
    }

    fn start_threshold_scanner(self) -> Self {
        let scanner = self.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            loop {
                interval.tick().await;
                // t618：错误必须可见。此前两层 `if let Ok(..)` 把取连接/查询失败全部吞掉，
                // DB 故障时阈值失效传播（改密/封禁后的会话吊销）会永久停摆且零信号。
                if let Err(error) = scanner.scan_threshold_once().await {
                    tracing::warn!(error = %error, "threshold scan failed; retry next tick");
                }
            }
        });
        self
    }

    /// 跑一轮阈值扫描：把 `auth_token_threshold` 里登记的人全部广播登出。
    ///
    /// 抽成独立方法是为了可验证「失败会浮上来而不是被吞掉」（t618）：
    /// 返回 `Err` 时调用方只记录并下轮重试，不改变既有注销语义。
    pub(crate) async fn scan_threshold_once(&self) -> Result<usize, AppError> {
        let Some(pool) = &self.pool else {
            return Ok(0);
        };
        let client = pool
            .get()
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let rows = client
            .query(
                "SELECT DISTINCT person_unique FROM auth_token_threshold",
                &[],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let mut n = 0usize;
        for row in rows {
            let person_unique: String = row.get("person_unique");
            self.broadcast_logout(&person_unique).await;
            n += 1;
        }
        Ok(n)
    }

    fn sign_token(&self, token: &str) -> String {
        if let Some(secret) = &self.hmac_secret {
            let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
            mac.update(token.as_bytes());
            let signature = mac.finalize().into_bytes();
            format!(
                "{}.{}",
                token,
                base64::engine::general_purpose::URL_SAFE.encode(signature)
            )
        } else {
            token.to_string()
        }
    }

    fn verify_and_extract(&self, signed_token: &str) -> Option<String> {
        if let Some(secret) = &self.hmac_secret {
            let parts: Vec<&str> = signed_token.split('.').collect();
            if parts.len() != 2 {
                return None;
            }
            let token = parts[0];
            let sig = parts[1];
            let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
            mac.update(token.as_bytes());
            let expected = base64::engine::general_purpose::URL_SAFE.decode(sig).ok()?;
            if mac.verify_slice(&expected).is_ok() {
                Some(token.to_string())
            } else {
                None
            }
        } else {
            Some(signed_token.to_string())
        }
    }

    pub async fn create_session(
        &self,
        person_unique: String,
        token: String,
    ) -> Result<Session, AppError> {
        let now = Utc::now().naive_utc();
        if self.check_token_threshold(now, &person_unique).await {
            return Err(AppError::BadRequest("too many active sessions".to_string()));
        }

        let expires_at = now + Duration::seconds(self.auth_config.session_ttl_seconds as i64);
        let session = Session {
            token: token.clone(),
            person_unique,
            created_at: now,
            expires_at,
        };

        self.sessions
            .write()
            .await
            .insert(token.clone(), session.clone());

        Self::persist_to_db(
            &self.pool,
            &self.hmac_secret,
            &token,
            &session,
            &now,
            &expires_at,
        )
        .await;
        Ok(session)
    }

    async fn persist_to_db(
        pool: &Option<Pool>,
        hmac_secret: &Option<String>,
        token: &str,
        session: &Session,
        now: &NaiveDateTime,
        expires_at: &NaiveDateTime,
    ) {
        if let Some(pool) = pool {
            if let Ok(client) = pool.get().await {
                let signed_token = if let Some(secret) = hmac_secret {
                    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
                    mac.update(token.as_bytes());
                    let signature = mac.finalize().into_bytes();
                    format!(
                        "{}.{}",
                        token,
                        base64::engine::general_purpose::URL_SAFE.encode(signature)
                    )
                } else {
                    token.to_string()
                };
                // 列类型是 TIMESTAMP（迁移 017/schema 实测）：必须绑 NaiveDateTime。
                // 此前按 `%Y-%m-%d %H:%M:%S` 字符串绑定，tokio-postgres 对 timestamp
                // 列报 WrongType，而 `let _ =` 把错误吞掉——会话从未真正写进 PG。
                let _ = client
                    .execute(
                        "INSERT INTO auth_session (token, person_id, expires_at, created_at) \
                     VALUES ($1, $2, $3, $4) \
                     ON CONFLICT (token) DO UPDATE SET expires_at = $3",
                        &[&signed_token, &session.person_unique, expires_at, now],
                    )
                    .await;
                // 顺带清理已过期会话行（每次登录一次的廉价簿记，失败仅延迟清理不破坏
                // 登录，属有意 best-effort）：过期行此前仅在显式登出/删人时删除，
                // 长期运行下 auth_session 无限增长。
                let _ = client
                    .execute("DELETE FROM auth_session WHERE expires_at < NOW()", &[])
                    .await;
            }
        }
    }

    pub async fn check_token_threshold(
        &self,
        token_created_at: NaiveDateTime,
        person_unique: &str,
    ) -> bool {
        let pool = match &self.pool {
            Some(p) => p,
            None => return false,
        };

        let client = match pool.get().await {
            Ok(c) => c,
            Err(_) => return false,
        };

        // threshold_time 列是 TIMESTAMP（迁移 017）：此前按 String 读，
        // 行存在时 `Row::get` 直接 panic（安全控制反而变成 500 源）。
        let threshold: Option<NaiveDateTime> = match client
            .query_opt(
                "SELECT threshold_time FROM auth_token_threshold WHERE person_unique = $1",
                &[&person_unique],
            )
            .await
        {
            Ok(Some(row)) => Some(row.get("threshold_time")),
            _ => return false,
        };

        if let Some(threshold) = threshold {
            token_created_at < threshold
        } else {
            false
        }
    }

    /// O9：人员是否被禁用（locked 或已删除）。带 30s TTL 缓存：
    /// 禁用生效延迟 ≤30s，而正常请求每 30s 才多一次单行查询。
    ///
    /// 失败语义（t153）：
    /// - 未配置连接池（纯内存/单测）→ 放行：这是「未配置」，不是数据库错误；
    /// - 已配置池但取连接/查询失败，或查无此人 → 拒绝（fail-closed），
    ///   且**不写缓存**：下一次请求重试，而不是把错误或「无行」缓存成放行 30 秒；
    /// - 查到 locked / deleted_at → 拒绝并缓存；正常 → 放行并缓存。
    ///
    /// 【有意的取舍】30s 是「禁用传播延迟」与「每请求一次单行查库」的折中：
    /// 管理员禁用某人后，其在途会话最坏还能用 30 秒——这是接受的代价；
    /// 若要求立即生效，需改 fail-closed 实时查询（每请求一次 DB），不支持。
    /// 该值由 `PERSON_STATUS_CACHE_TTL` 钉住并有测试断言，不允许悄悄调大。
    async fn person_is_disabled(&self, person_unique: &str) -> bool {
        {
            let cache = self.person_status_cache.read().await;
            if let Some((disabled, at)) = cache.get(person_unique) {
                if person_status_entry_fresh(*at) {
                    return *disabled;
                }
            }
        }
        let Some(pool) = &self.pool else {
            return false;
        };
        let row = match pool.get().await {
            Ok(client) => match client
                .query_opt(
                    // t188 T2：会话串可能是 unique_id（login）或 id（bind）。
                    // 统一经 shared_db::identity 解析（unique_id 优先、歧义拒绝），
                    // 绝不跨列 OR 猜测；解析不到 → 无行 → fail-closed。
                    &format!(
                        "SELECT locked, deleted_at FROM auth_person WHERE id = {}",
                        shared_db::identity::resolve_expr("$1")
                    ),
                    &[&person_unique],
                )
                .await
            {
                Ok(row) => row,
                // 查询失败：无法确认此人是否被禁用 → 拒绝，且不缓存。
                Err(_) => return true,
            },
            // 取连接失败：同上，fail-closed。
            Err(_) => return true,
        };
        let Some(r) = row else {
            // 无行（会话指向的人不存在/已删）：拒绝且不缓存。
            return true;
        };
        // locked 可空 BOOLEAN：非 Option 解码遇 NULL 会 panic；
        // NULL 无显式禁用信号，按未禁用（与列 DEFAULT false 同义）。
        let disabled = r.get::<_, Option<bool>>("locked").unwrap_or(false)
            || r.get::<_, Option<NaiveDateTime>>("deleted_at").is_some();
        self.person_status_cache.write().await.insert(
            person_unique.to_string(),
            (disabled, std::time::Instant::now()),
        );
        disabled
    }

    pub async fn validate_session(&self, token: &str) -> Option<Session> {
        let session = {
            let sessions = self.sessions.read().await;
            sessions.get(token).cloned()
        };

        match session {
            Some(s) if s.expires_at > Utc::now().naive_utc() => {
                // O9：内存命中也要过禁用闸（≤30s 缓存延迟）
                if self.person_is_disabled(&s.person_unique).await {
                    self.remove_session(token).await;
                    return None;
                }
                Some(s)
            }
            Some(s) => {
                tracing::debug!(
                    token_prefix = %&token[..token.len().min(8)],
                    in_memory_expires_at = %s.expires_at,
                    now = %Utc::now().naive_utc(),
                    "session validation: in-memory session expired"
                );
                self.remove_session(token).await;
                None
            }
            None => {
                // 第 46 轮：先查负缓存（已确认无效的 token 在 TTL 内直接拒绝）。
                let now = std::time::Instant::now();
                {
                    let neg = self.negative_cache.lock().unwrap();
                    if let Some(at) = neg.get(token) {
                        if now.duration_since(*at) < NEGATIVE_CACHE_TTL {
                            return None;
                        }
                    }
                }
                if let Some(pg_pool) = &self.pool {
                    if let Ok(client) = pg_pool.get().await {
                        let signed_token = self.sign_token(token);
                        match client
                            .query_opt(
                                "SELECT token, person_id, created_at, expires_at \
                                 FROM auth_session \
                                 WHERE token = $1 AND expires_at > NOW()",
                                &[&signed_token],
                            )
                            .await
                        {
                            Ok(Some(row)) => {
                                let raw_token =
                                    self.verify_and_extract(&row.get::<_, String>("token"))?;
                                // created_at/expires_at 列是 TIMESTAMP：按 NaiveDateTime 读。
                                // 此前按 String 读会在有行时 panic（同 threshold_time 问题）。
                                // created_at 可空（DEFAULT CURRENT_TIMESTAMP 不挡显式 NULL）：
                                // 非 Option 解码遇 NULL 会 panic；未知创建时间按最早时间
                                // 降级（fail-closed：仍会被阈值失效逻辑清掉）。
                                let created_at: NaiveDateTime = row
                                    .get::<_, Option<NaiveDateTime>>("created_at")
                                    .unwrap_or_default();
                                let expires_at: NaiveDateTime = row.get("expires_at");
                                let session = Session {
                                    token: raw_token,
                                    person_unique: row.get("person_id"),
                                    created_at,
                                    expires_at,
                                };
                                // O9：PG 命中也要过禁用闸
                                if self.person_is_disabled(&session.person_unique).await {
                                    self.remove_session(&session.token).await;
                                    return None;
                                }
                                self.sessions
                                    .write()
                                    .await
                                    .insert(token.to_string(), session.clone());
                                return Some(session);
                            }
                            Ok(None) => {
                                // 查询成功且确认无行 → token 无效，写负缓存（第 46 轮）。
                                self.negative_cache_put(token, now);
                            }
                            Err(_) => {
                                // 连接/查询失败：fail-closed 但不写负缓存（临时故障不该
                                // 让后续重放在 TTL 内被快速拒绝，掩盖故障恢复）。
                            }
                        }
                    }
                }
                None
            }
        }
    }

    /// 第 46 轮：把确认无效的 token 写入负缓存（容量清理：先清过期，
    /// 仍满则逐出最旧条目）。
    fn negative_cache_put(&self, token: &str, now: std::time::Instant) {
        let mut neg = self.negative_cache.lock().unwrap();
        if neg.len() >= NEGATIVE_CACHE_MAX {
            neg.retain(|_, at| now.duration_since(*at) < NEGATIVE_CACHE_TTL);
        }
        if neg.len() >= NEGATIVE_CACHE_MAX {
            if let Some(oldest) = neg
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(k, _)| k.clone())
            {
                neg.remove(&oldest);
            }
        }
        neg.insert(token.to_string(), now);
    }

    pub async fn remove_session(&self, token: &str) {
        self.sessions.write().await.remove(token);

        if let Some(pg_pool) = &self.pool {
            if let Ok(client) = pg_pool.get().await {
                let signed_token = self.sign_token(token);
                let _ = client
                    .execute(
                        "DELETE FROM auth_session WHERE token = $1",
                        &[&signed_token],
                    )
                    .await;
            }
        }
    }

    pub async fn remove_sessions_by_person(&self, person_unique: &str) {
        let tokens_to_remove: Vec<String> = {
            let sessions = self.sessions.write().await;
            sessions
                .iter()
                .filter(|(_, s)| s.person_unique == person_unique)
                .map(|(t, _)| t.clone())
                .collect()
        };
        for token in &tokens_to_remove {
            self.sessions.write().await.remove(token);
        }

        if let Some(pg_pool) = &self.pool {
            if let Ok(client) = pg_pool.get().await {
                if let Err(e) = client
                    .execute(
                        "DELETE FROM auth_session WHERE person_id = $1",
                        &[&person_unique],
                    )
                    .await
                {
                    tracing::warn!(person = %person_unique, error = %e, "failed to batch-delete auth_session rows");
                }
            }
        }
    }

    /// 按 token 阈值注销本进程内早于阈值的会话。
    ///
    /// 单实例部署（2026-10-28 决策）：只做本地内存清理，不再向消息总线广播。
    /// 函数名保留是为了不改变 `auth::safe_logout` 的调用面。
    pub async fn broadcast_logout(&self, person_unique: &str) {
        let pool = match &self.pool {
            Some(p) => p,
            None => {
                tracing::debug!(person = %person_unique, "single-instance mode: skipping broadcast");
                return;
            }
        };

        let client = match pool.get().await {
            Ok(c) => c,
            Err(_) => return,
        };

        // threshold_time 列是 TIMESTAMP（迁移 017）：此前按 String 读会在有行时 panic。
        let threshold: NaiveDateTime = match client
            .query_opt(
                "SELECT threshold_time FROM auth_token_threshold WHERE person_unique = $1",
                &[&person_unique],
            )
            .await
        {
            Ok(Some(row)) => row.get("threshold_time"),
            _ => return,
        };

        let expired_tokens: Vec<String> = {
            let sessions = self.sessions.read().await;
            sessions
                .iter()
                .filter(|(_, s)| s.person_unique == person_unique && s.created_at < threshold)
                .map(|(t, _)| t.clone())
                .collect()
        };
        for token in &expired_tokens {
            self.sessions.write().await.remove(token);
        }

        tracing::debug!(person = %person_unique, expired_count = expired_tokens.len(), "single-instance mode: invalidated local sessions before threshold");
    }

    pub async fn cleanup_expired_sessions(&self) {
        let now = Utc::now().naive_utc();
        let expired: Vec<String> = {
            let sessions = self.sessions.read().await;
            sessions
                .iter()
                .filter(|(_, s)| s.expires_at < now)
                .map(|(t, _)| t.clone())
                .collect()
        };
        if expired.is_empty() {
            return;
        }
        for token in &expired {
            self.sessions.write().await.remove(token);
        }
        tracing::info!(expired_count = expired.len(), "cleaned up expired sessions");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // t210：auth_person.locked 与 auth_session.created_at 在 migrations 中可空，
    // validate_session 的 PG 分支用非 Option 解码，NULL 行会 panic。
    // 每个测试独立 scratch 库（可并行），避免依赖 DATABASE_URL 指向的库已迁移。
    fn t210_pool_to(dbname: &str) -> Pool {
        let url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://oa4rust:scratch@localhost:55571/oa4rust_test".into());
        let mut cfg = url
            .parse::<deadpool_postgres::tokio_postgres::Config>()
            .expect("DATABASE_URL 解析失败");
        cfg.dbname(dbname);
        let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
        Pool::builder(mgr).max_size(4).build().unwrap()
    }

    async fn t210_fresh_scratch(dbname: &str) -> Pool {
        let admin = t210_pool_to("postgres");
        let c = admin.get().await.expect("admin 连接");
        c.execute(
            &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
            &[],
        )
        .await
        .expect("drop scratch");
        c.execute(&format!("CREATE DATABASE {dbname}"), &[])
            .await
            .expect("create scratch");
        drop(c);
        let pool = t210_pool_to(dbname);
        shared_db::migrate::run_migrations(&pool)
            .await
            .expect("scratch 库迁移");
        pool
    }

    async fn t210_drop_scratch(dbname: &str) {
        if let Ok(c) = t210_pool_to("postgres").get().await {
            let _ = c
                .execute(
                    &format!("DROP DATABASE IF EXISTS {dbname} WITH (FORCE)"),
                    &[],
                )
                .await;
        }
    }

    #[tokio::test]
    async fn t210_null_created_at_does_not_panic_validate_session() {
        let db = "oa_t210_sh_session_created_at";
        let pool = t210_fresh_scratch(db).await;
        {
            let c = pool.get().await.expect("scratch 连接");
            // t153：禁用闸要求 auth_person 行存在，否则会话被拒，
            // 这个用例就测不到 created_at 的 NULL 解码。
            c.execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ('t210-person-id', 't210-person', 'p', 'x')",
                &[],
            )
            .await
            .expect("seed person");
            c.execute(
                "INSERT INTO auth_session (token, person_id, created_at, expires_at) \
                 VALUES ('t210-token', 't210-person', NULL, NOW() + interval '1 hour')",
                &[],
            )
            .await
            .expect("seed created_at IS NULL");
        }
        let manager = SessionManager::with_pool(pool);
        // 旧实现 panic at session.rs:412。
        let sess = manager
            .validate_session("t210-token")
            .await
            .expect("created_at 为 NULL 时不得 panic");
        assert_eq!(
            sess.created_at,
            NaiveDateTime::default(),
            "NULL created_at 必须按最早时间降级（fail-closed）"
        );
        t210_drop_scratch(db).await;
    }

    #[tokio::test]
    async fn t210_null_locked_does_not_panic_validate_session() {
        let db = "oa_t210_sh_session_locked";
        let pool = t210_fresh_scratch(db).await;
        {
            let c = pool.get().await.expect("scratch 连接");
            c.execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
                 VALUES ('t210-person', 't210-person', 'p', 'x', NULL)",
                &[],
            )
            .await
            .expect("seed locked IS NULL");
            c.execute(
                "INSERT INTO auth_session (token, person_id, created_at, expires_at) \
                 VALUES ('t210-token', 't210-person', NOW(), NOW() + interval '1 hour')",
                &[],
            )
            .await
            .expect("seed auth_session");
        }
        let manager = SessionManager::with_pool(pool);
        // 旧实现 panic at session.rs:344。
        let sess = manager
            .validate_session("t210-token")
            .await
            .expect("locked 为 NULL 时不得 panic");
        assert_eq!(sess.person_unique, "t210-person");
        t210_drop_scratch(db).await;
    }

    // ──────────────────────────────────────────────────────────────────────
    // 为什么这一组只测「无 pool（纯内存）」路径
    //
    // SessionManager 有两层存储：内存 HashMap → PostgreSQL。PG 分支要求真实
    // 外部服务，单测里只能靠 mock 才有意义（而 mock 掉连接层等于不测连接层）。
    // 剩下的**内存层**恰恰是最容易出错、也最容易漏测的部分：
    // 过期判定、惰性清除、按人批量注销——这三条都直接决定「登出到底有没有生效」。
    //
    // 之前这里只有 17% 覆盖，原因不是难写，而是构造函数会 spawn 后台任务
    // （sweeper / threshold scanner），必须在 tokio 运行时里才不 panic，
    // 而调用方从没在测试里建过它。
    // ──────────────────────────────────────────────────────────────────────

    fn manager_with_ttl(ttl_seconds: u64) -> SessionManager {
        SessionManager::with_config(AuthConfig {
            public_origin: "http://localhost:3000".to_string(),
            cookie_secure: false,
            session_ttl_seconds: ttl_seconds,
        })
    }

    fn session_at(
        token: &str,
        person: &str,
        created: NaiveDateTime,
        expires: NaiveDateTime,
    ) -> Session {
        Session {
            token: token.to_string(),
            person_unique: person.to_string(),
            created_at: created,
            expires_at: expires,
        }
    }

    async fn count(manager: &SessionManager) -> usize {
        manager.sessions.read().await.len()
    }

    /// O9：禁用用户（locked=true）的会话必须被拒绝——内存命中臂与 PG 臂都要过闸。
    /// 改前实测（IDOR 矩阵）：禁用身份在全部受保护路由照常 200。
    #[tokio::test]
    async fn disabled_person_session_is_rejected() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        // 夹具：一个 locked、一个正常。t153：主键与登录名**不同**，
        // 否则 id==unique_id 会掩盖「闸只按 unique_id 查」的缺陷。
        for (uid, pid, locked) in [
            ("o9-sess-lock", "o9-sess-lock-id", true),
            ("o9-sess-free", "o9-sess-free-id", false),
        ] {
            client
                .execute(
                    "DELETE FROM auth_person WHERE unique_id = $1 AND id <> $2",
                    &[&uid, &pid],
                )
                .await
                .unwrap();
            client
                .execute(
                    "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
                     VALUES ($1, $2, $2, 'noop', $3) \
                     ON CONFLICT (id) DO UPDATE SET locked = EXCLUDED.locked, unique_id = EXCLUDED.unique_id",
                    &[&pid, &uid, &locked],
                )
                .await
                .unwrap();
        }

        // 手动拼装带池管理器（不 spawn sweeper）
        let manager = SessionManager {
            sessions: Arc::new(RwLock::new(std::collections::HashMap::new())),
            pool: Some(pool.clone()),
            hmac_secret: None,
            auth_config: AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: 7200,
            },
            negative_cache: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            person_status_cache: Arc::new(tokio::sync::RwLock::new(
                std::collections::HashMap::new(),
            )),
        };

        let locked_sess = manager
            .create_session("o9-sess-lock".to_string(), "o9-tok-lock".to_string())
            .await
            .unwrap();
        let free_sess = manager
            .create_session("o9-sess-free".to_string(), "o9-tok-free".to_string())
            .await
            .unwrap();

        // 内存命中臂：locked 必须被拒
        assert!(
            manager.validate_session("o9-tok-lock").await.is_none(),
            "禁用用户的会话必须无效（内存臂）"
        );
        // 且会话被逐出（不是每次请求都查库）
        assert!(
            manager.sessions.read().await.get("o9-tok-lock").is_none(),
            "禁用会话必须被逐出"
        );
        // 正常用户不受影响（内存臂 + 缓存臂）
        assert!(manager.validate_session("o9-tok-free").await.is_some());

        // PG 臂：从内存抹掉后强制走 PG
        manager.sessions.write().await.remove(&free_sess.token);
        assert!(
            manager.validate_session("o9-tok-free").await.is_some(),
            "PG 臂正常用户必须通过"
        );
        let _ = locked_sess;

        // 清理
        for uid in ["o9-sess-lock", "o9-sess-free"] {
            client
                .execute("DELETE FROM auth_person WHERE unique_id = $1", &[&uid])
                .await
                .unwrap();
        }
        client
            .execute(
                "DELETE FROM auth_session WHERE person_id LIKE 'o9-sess-%'",
                &[],
            )
            .await
            .unwrap();
    }

    /// 带池管理器（不 spawn sweeper），供 t153 禁用闸用例复用。
    fn manager_with_pool(pool: Option<Pool>) -> SessionManager {
        SessionManager {
            sessions: Arc::new(RwLock::new(std::collections::HashMap::new())),
            pool,
            hmac_secret: None,
            auth_config: AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: 7200,
            },
            negative_cache: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            person_status_cache: Arc::new(tokio::sync::RwLock::new(
                std::collections::HashMap::new(),
            )),
        }
    }

    /// t153：无池是「未配置」而非错误，纯内存会话必须放行（GREEN 对照）。
    #[tokio::test]
    async fn disabled_gate_without_pool_stays_open() {
        let manager = manager_with_ttl(7200);
        manager
            .create_session("o9-open".to_string(), "o9-tok-open".to_string())
            .await
            .unwrap();
        assert!(
            manager.validate_session("o9-tok-open").await.is_some(),
            "未配置连接池时必须放行"
        );
    }

    /// t153：有池但查无此人 → 拒绝（改前放行），且「无行」不写入 30s 缓存。
    #[tokio::test]
    async fn disabled_gate_unknown_person_is_rejected() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM auth_person WHERE unique_id = 'o9-gate-ghost'",
                &[],
            )
            .await
            .unwrap();
        let manager = manager_with_pool(Some(pool.clone()));
        manager
            .create_session("o9-gate-ghost".to_string(), "o9-tok-ghost".to_string())
            .await
            .unwrap();
        assert!(
            manager.validate_session("o9-tok-ghost").await.is_none(),
            "会话指向不存在的登录名时必须拒绝"
        );
        assert!(
            manager.sessions.read().await.get("o9-tok-ghost").is_none(),
            "被拒绝的会话必须被逐出"
        );
        assert!(
            !manager
                .person_status_cache
                .read()
                .await
                .contains_key("o9-gate-ghost"),
            "无行结果不得写入缓存"
        );
        client
            .execute(
                "DELETE FROM auth_session WHERE person_id = 'o9-gate-ghost'",
                &[],
            )
            .await
            .unwrap();
    }

    /// t153：数据库查询错误 → 拒绝（fail-closed），且错误结果不写入 30s 缓存。
    /// 用独立 scratch 库重命名 auth_person，避免干扰并行测试。
    #[tokio::test]
    async fn disabled_gate_db_error_fails_closed_and_not_cached() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let scratch = "t153_gate_err";
        let pool = t210_fresh_scratch(scratch).await;
        let client = pool.get().await.unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ('t153-err-id', 't153-err', 'err', 'noop')",
                &[],
            )
            .await
            .unwrap();
        let manager = manager_with_pool(Some(pool.clone()));
        manager
            .create_session("t153-err".to_string(), "t153-tok-err".to_string())
            .await
            .unwrap();
        // 确保下面从库里读，而不是复用更早写入的缓存。
        manager.person_status_cache.write().await.clear();
        client
            .execute(
                "ALTER TABLE auth_person RENAME TO auth_person_t153_bak",
                &[],
            )
            .await
            .unwrap();
        assert!(
            manager.validate_session("t153-tok-err").await.is_none(),
            "查询错误必须 fail-closed"
        );
        assert!(
            !manager
                .person_status_cache
                .read()
                .await
                .contains_key("t153-err"),
            "错误结果不得缓存"
        );
        client
            .execute(
                "ALTER TABLE auth_person_t153_bak RENAME TO auth_person",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "UPDATE auth_person SET locked = true WHERE unique_id = 't153-err'",
                &[],
            )
            .await
            .unwrap();
        assert!(
            manager.validate_session("t153-tok-err").await.is_none(),
            "若错误被缓存为放行，这里会错误放行"
        );
        drop(client);
        t210_drop_scratch(scratch).await;
    }

    /// t153：deleted_at 非空的人员会话必须拒绝，且拒绝结果写入缓存。
    #[tokio::test]
    async fn disabled_gate_rejects_soft_deleted_person() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM auth_person WHERE unique_id = 'o9-gate-del'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash, deleted_at) \
                 VALUES ('o9-gate-del-id', 'o9-gate-del', 'del', 'noop', NOW())",
                &[],
            )
            .await
            .unwrap();
        let manager = manager_with_pool(Some(pool.clone()));
        manager
            .create_session("o9-gate-del".to_string(), "o9-tok-del".to_string())
            .await
            .unwrap();
        assert!(
            manager.validate_session("o9-tok-del").await.is_none(),
            "软删人员的会话必须拒绝"
        );
        assert!(
            manager
                .person_status_cache
                .read()
                .await
                .get("o9-gate-del")
                .map(|(disabled, _)| *disabled)
                .unwrap_or(false),
            "禁用结果应写入缓存"
        );
        client
            .execute(
                "DELETE FROM auth_person WHERE unique_id = 'o9-gate-del'",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "DELETE FROM auth_session WHERE person_id = 'o9-gate-del'",
                &[],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn new_manager_has_no_sessions_and_rejects_unknown_token() {
        // 空管理器不能「凭 token 猜出会话」——未知 token 必须返回 None 而不是新建。
        let manager = SessionManager::new();
        assert_eq!(count(&manager).await, 0);
        assert!(manager.validate_session("never-issued").await.is_none());
        assert_eq!(
            count(&manager).await,
            0,
            "拒绝未知 token 时不应写入任何条目"
        );
    }

    // O9：禁用缓存 TTL 边界钉——值必须恒为 30s（有意取舍：禁用传播延迟
    // 上限 vs 每请求查库频次）。任何人调大这条测试必须同步改，并在台账写理由；
    // 它存在就是为了防止 TTL 悄悄变成 5 分钟。
    #[test]
    fn person_status_cache_ttl_is_pinned() {
        assert_eq!(
            super::PERSON_STATUS_CACHE_TTL,
            std::time::Duration::from_secs(30),
            "禁用缓存 TTL 被改动——这是有意的安全/性能取舍，变更必须在台账写明理由"
        );
    }

    // O9：fresh 判定边界——不真等 30s，直接构造时间点验证 <TTL 新鲜、>TTL 过期。
    #[test]
    fn person_status_entry_fresh_boundary() {
        let now = std::time::Instant::now();
        assert!(super::person_status_entry_fresh(now));
        assert!(super::person_status_entry_fresh(
            now - std::time::Duration::from_secs(29)
        ));
        assert!(!super::person_status_entry_fresh(
            now - std::time::Duration::from_secs(31)
        ));
    }

    // 第 46 轮：负缓存容量清理 —— 塞满后新条目逐出最旧，长度保持在上限内。
    #[tokio::test]
    async fn negative_cache_evicts_oldest_when_full() {
        let manager = SessionManager::new();
        let base = std::time::Instant::now();
        for i in 0..NEGATIVE_CACHE_MAX {
            manager.negative_cache_put(
                &format!("tok-{:04}", i),
                base + std::time::Duration::from_secs(i as u64),
            );
        }
        assert_eq!(
            manager.negative_cache.lock().unwrap().len(),
            NEGATIVE_CACHE_MAX
        );

        // 再插入一条（时间最新）→ 最早插入的 tok-0000 必须被逐出。
        manager.negative_cache_put(
            "newest",
            base + std::time::Duration::from_secs(NEGATIVE_CACHE_MAX as u64 + 1),
        );
        let neg = manager.negative_cache.lock().unwrap();
        assert!(neg.len() <= NEGATIVE_CACHE_MAX, "负缓存长度不能超过上限");
        assert!(
            !neg.contains_key("tok-0000"),
            "最旧条目应被逐出（简单 LRU）"
        );
        assert!(neg.contains_key("newest"), "新条目应保留");
    }

    #[tokio::test]
    async fn default_matches_new() {
        // Default 与 new 必须等价，否则 `#[derive(Default)]` 的调用方会拿到不同配置。
        let manager = SessionManager::default();
        assert_eq!(
            manager.auth_config.session_ttl_seconds,
            DEFAULT_SESSION_TTL_SECONDS
        );
        assert!(manager.pool.is_none());
    }

    #[tokio::test]
    async fn create_session_applies_configured_ttl_not_hardcoded_default() {
        // TTL 必须来自 AuthConfig。写死 7200 的症状是「改了配置但会话时长不变」，
        // 而这在功能上完全看不出来。
        let manager = manager_with_ttl(60);
        let session = manager
            .create_session("person-a".to_string(), "tok-a".to_string())
            .await
            .expect("no pool means no threshold rejection");

        assert_eq!(session.token, "tok-a");
        assert_eq!(session.person_unique, "person-a");
        assert_eq!((session.expires_at - session.created_at).num_seconds(), 60);
    }

    #[tokio::test]
    async fn create_then_validate_roundtrips_the_same_session() {
        let manager = manager_with_ttl(600);
        manager
            .create_session("person-a".to_string(), "tok-a".to_string())
            .await
            .unwrap();

        let got = manager
            .validate_session("tok-a")
            .await
            .expect("valid session");
        assert_eq!(got.person_unique, "person-a");
        assert_eq!(got.token, "tok-a");
    }

    #[tokio::test]
    async fn validate_evicts_expired_entry_instead_of_leaving_it() {
        // 惰性清除：过期会话被访问时必须**顺手删掉**。
        // 不删的话，不活跃会话会随运行时长无限累积（内存泄漏），
        // 而症状只是「内存慢慢涨」，几乎不可能在功能测试里发现。
        let manager = manager_with_ttl(0); // ttl=0 → expires_at == created_at → 立刻过期
        manager
            .create_session("person-a".to_string(), "tok-a".to_string())
            .await
            .unwrap();
        assert_eq!(count(&manager).await, 1, "创建时先写入内存");

        assert!(manager.validate_session("tok-a").await.is_none());
        assert_eq!(count(&manager).await, 0, "过期会话必须被清除");
    }

    #[tokio::test]
    async fn validate_keeps_valid_entry_cached() {
        // 有效会话不能被误删（过度清除的表现是「随机掉登录」）。
        let manager = manager_with_ttl(600);
        manager
            .create_session("person-a".to_string(), "tok-a".to_string())
            .await
            .unwrap();

        assert!(manager.validate_session("tok-a").await.is_some());
        assert_eq!(count(&manager).await, 1);
    }

    #[tokio::test]
    async fn remove_session_removes_only_the_target_token() {
        let manager = manager_with_ttl(600);
        for (person, token) in [("p1", "t1"), ("p2", "t2")] {
            manager
                .create_session(person.to_string(), token.to_string())
                .await
                .unwrap();
        }

        manager.remove_session("t1").await;

        assert!(manager.validate_session("t1").await.is_none());
        assert!(manager.validate_session("t2").await.is_some());
        assert_eq!(count(&manager).await, 1);
    }

    #[tokio::test]
    async fn remove_sessions_by_person_spares_other_people() {
        // 「删人」必须只清掉这个人的全部会话，不能牵连别人。
        let manager = manager_with_ttl(600);
        for (person, token) in [("alice", "a1"), ("alice", "a2"), ("bob", "b1")] {
            manager
                .create_session(person.to_string(), token.to_string())
                .await
                .unwrap();
        }

        manager.remove_sessions_by_person("alice").await;

        assert!(manager.validate_session("a1").await.is_none());
        assert!(manager.validate_session("a2").await.is_none());
        assert!(
            manager.validate_session("b1").await.is_some(),
            "bob 的会话被误删"
        );
        assert_eq!(count(&manager).await, 1);
    }

    #[tokio::test]
    async fn broadcast_logout_without_pool_is_a_noop() {
        // 单实例模式下没有 threshold 表可查：必须**保持现状**而不是清空会话。
        // 清空的话，单实例部署里每次调用都会把所有人踢下线。
        let manager = manager_with_ttl(600);
        manager
            .create_session("alice".to_string(), "a1".to_string())
            .await
            .unwrap();

        manager.broadcast_logout("alice").await;

        assert_eq!(count(&manager).await, 1);
        assert!(manager.validate_session("a1").await.is_some());
    }

    #[tokio::test]
    async fn check_token_threshold_without_pool_never_rejects() {
        // 无池时阈值检查返回 false（不拒绝登录）。返回 true 会让所有登录失败。
        let manager = manager_with_ttl(600);
        assert!(
            !manager
                .check_token_threshold(Utc::now().naive_utc(), "anyone")
                .await
        );
    }

    #[tokio::test]
    async fn cleanup_expired_sessions_drops_only_expired_entries() {
        let manager = manager_with_ttl(600);
        let now = Utc::now().naive_utc();
        {
            let mut map = manager.sessions.write().await;
            map.insert(
                "stale".to_string(),
                session_at(
                    "stale",
                    "p1",
                    now - Duration::seconds(120),
                    now - Duration::seconds(60),
                ),
            );
            map.insert(
                "live".to_string(),
                session_at(
                    "live",
                    "p1",
                    now - Duration::seconds(10),
                    now + Duration::seconds(60),
                ),
            );
        }

        manager.cleanup_expired_sessions().await;

        let map = manager.sessions.read().await;
        assert!(!map.contains_key("stale"), "过期条目未被清扫");
        assert!(map.contains_key("live"), "未过期条目被误清扫");
    }

    #[tokio::test]
    async fn cleanup_on_empty_manager_is_harmless() {
        // 清扫器每 300s 跑一次，空表是常态：不能因为「没有过期项」就 panic 或写日志爆炸。
        let manager = manager_with_ttl(600);
        manager.cleanup_expired_sessions().await;
        assert_eq!(count(&manager).await, 0);
    }

    #[tokio::test]
    async fn managers_do_not_share_state() {
        // 每个实例独立持有 HashMap。共享（比如误用 static）会让并行测试互相串扰，
        // 也会让「登出只影响自己」这个语义在单实例多租户下失效。
        let a = manager_with_ttl(600);
        let b = manager_with_ttl(600);
        a.create_session("p".to_string(), "t".to_string())
            .await
            .unwrap();

        assert_eq!(count(&a).await, 1);
        assert_eq!(count(&b).await, 0);
        assert!(b.validate_session("t").await.is_none());
    }

    // ──────────────────────────────────────────────────────────────────────
    // PG 分支（真库）。无库时显式 skip（沿用 response.rs 的守卫惯例），
    // 2026-10-29 覆盖率轮补测：此前 62% 的缺口几乎全在这里——持久化、
    // 阈值拦截、库回退重建、删行、按人批量删、阈值注销，这些路径
    // 直接决定「重启后会话还在吗 / 踢人到底踢没踢掉」。
    // ──────────────────────────────────────────────────────────────────────

    /// 固定 HMAC 秘钥的带池管理器：签名格式可预测，测试才能直查 auth_session。
    /// 字段是 `pub`，测试内直接赋值即可（不走 env，避免测试间串扰）。
    fn db_manager(ttl_seconds: u64, secret: Option<&str>) -> SessionManager {
        let mut manager = SessionManager::with_pool_and_config(
            crate::testing::test_pool(),
            AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: ttl_seconds,
            },
        );
        manager.hmac_secret = secret.map(|s| s.to_string());
        manager
    }

    /// 手动拼装、**不 spawn 后台 sweeper/threshold scanner** 的带池管理器。
    /// 阈值类用例必须用它：扫描器首 tick 立即执行，会在断言窗口内并发清内存，
    /// 让「count==1」这类断言变成竞态。
    fn pool_manager(ttl_seconds: u64, secret: Option<&str>) -> SessionManager {
        SessionManager {
            sessions: Arc::new(RwLock::new(std::collections::HashMap::new())),
            pool: Some(crate::testing::test_pool()),
            hmac_secret: secret.map(|s| s.to_string()),
            auth_config: AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: ttl_seconds,
            },
            negative_cache: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            person_status_cache: Arc::new(tokio::sync::RwLock::new(
                std::collections::HashMap::new(),
            )),
        }
    }

    async fn db() -> deadpool_postgres::Object {
        crate::testing::test_pool().get().await.unwrap()
    }

    async fn cleanup(prefix: &str) {
        let client = db().await;
        let _ = client
            .execute(
                "DELETE FROM auth_session WHERE person_id LIKE $1 || '%'",
                &[&prefix.to_string()],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM auth_token_threshold WHERE person_unique LIKE $1 || '%'",
                &[&prefix.to_string()],
            )
            .await;
    }

    async fn row_count(token: &str) -> i64 {
        let client = db().await;
        client
            .query_one(
                "SELECT COUNT(*) FROM auth_session WHERE token = $1",
                &[&token.to_string()],
            )
            .await
            .unwrap()
            .get::<_, i64>(0)
    }

    #[tokio::test]
    async fn pg_create_session_persists_signed_row() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-s1").await;
        let manager = db_manager(600, Some("cov-hmac-secret"));
        let created = manager
            .create_session("cov-s1".to_string(), "cov-tok-1".to_string())
            .await
            .unwrap();

        // 签名格式：token.<base64url(hmac)>；持久化行用的是签名后的完整串
        let signed = manager.sign_token("cov-tok-1");
        assert_ne!(signed, "cov-tok-1", "有秘钥时持久化 token 必须带签名");
        assert_eq!(row_count(&signed).await, 1);

        let client = db().await;
        let row = client
            .query_one(
                "SELECT person_id, expires_at::text, date_trunc('second', created_at)::text AS created_sec \
                 FROM auth_session WHERE token = $1",
                &[&signed],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, String>("person_id"), "cov-s1");
        // created_at 以 NaiveDateTime 绑定（微秒精度入库），按秒截断后与内存值对齐
        assert_eq!(
            row.get::<_, String>("created_sec"),
            created.created_at.format("%Y-%m-%d %H:%M:%S").to_string()
        );
        cleanup("cov-s1").await;
        assert_eq!(row_count(&signed).await, 0, "清理必须真的删掉行");
    }

    #[tokio::test]
    async fn pg_persist_without_secret_writes_raw_token() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-s9").await;
        let manager = db_manager(600, None);
        manager
            .create_session("cov-s9".to_string(), "cov-tok-9".to_string())
            .await
            .unwrap();
        // 无秘钥时持久化的就是裸 token（历史上未配 SESSION_HMAC_SECRET 的部署形态）
        assert_eq!(row_count("cov-tok-9").await, 1);
        cleanup("cov-s9").await;
    }

    #[tokio::test]
    async fn pg_threshold_future_blocks_login_and_past_allows() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-t1").await;
        let manager = pool_manager(600, None);

        let client = db().await;
        let future = (Utc::now() + Duration::hours(1)).naive_utc();
        client
            .execute(
                "INSERT INTO auth_token_threshold (person_unique, threshold_time) VALUES ($1, $2)",
                &[&"cov-t1".to_string(), &future],
            )
            .await
            .unwrap();

        let err = manager
            .create_session("cov-t1".to_string(), "cov-tok-t".to_string())
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("too many active sessions"),
            "阈值在未来的登录必须被拦截，实际：{err}"
        );
        assert_eq!(
            row_count("cov-tok-t").await,
            0,
            "被拦截的登录不得持久化会话"
        );

        // 阈值过掉之后（登出/改密场景：把阈值拨到过去），同一人重新登录必须放行
        let past = (Utc::now() - Duration::hours(1)).naive_utc();
        client
            .execute(
                "UPDATE auth_token_threshold SET threshold_time = $2 WHERE person_unique = $1",
                &[&"cov-t1".to_string(), &past],
            )
            .await
            .unwrap();
        manager
            .create_session("cov-t1".to_string(), "cov-tok-t2".to_string())
            .await
            .unwrap();
        assert_eq!(row_count("cov-tok-t2").await, 1);
        cleanup("cov-t1").await;
    }

    #[tokio::test]
    async fn pg_validate_session_falls_back_to_db_and_rehydrates() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-v1").await;
        // t153：禁用闸按 unique_id 查 auth_person，无行的会话会被拒绝；
        // 这里补上会话主人的行（id ≠ unique_id，顺带覆盖两个唯一索引不同的情形）。
        let client = db().await;
        client
            .execute("DELETE FROM auth_person WHERE unique_id = 'cov-v1'", &[])
            .await
            .unwrap();
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ('cov-v1-id', 'cov-v1', 'cov-v1', 'noop')",
                &[],
            )
            .await
            .unwrap();
        drop(client);
        let manager_a = db_manager(600, Some("cov-hmac-secret"));
        manager_a
            .create_session("cov-v1".to_string(), "cov-tok-2".to_string())
            .await
            .unwrap();

        // 新进程（内存空、同一库同一秘钥）——重启后凭 token 恢复会话
        let manager_b = db_manager(600, Some("cov-hmac-secret"));
        assert_eq!(count(&manager_b).await, 0);
        let restored = manager_b.validate_session("cov-tok-2").await.unwrap();
        assert_eq!(restored.person_unique, "cov-v1");
        assert_eq!(restored.token, "cov-tok-2", "恢复出来的是裸 token");
        assert_eq!(count(&manager_b).await, 1, "库回退命中后必须回填内存缓存");

        // 秘钥不同 → 签名对不上 → 库里有行也查不到（跨部署秘钥轮换的安全性）
        let manager_c = db_manager(600, Some("other-secret"));
        assert!(manager_c.validate_session("cov-tok-2").await.is_none());
        cleanup("cov-v1").await;
        db().await
            .execute("DELETE FROM auth_person WHERE unique_id = 'cov-v1'", &[])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn pg_validate_session_ignores_expired_db_row() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-v2").await;
        let manager = db_manager(600, None);
        let signed = manager.sign_token("cov-tok-3");
        let client = db().await;
        let past = (Utc::now() - Duration::hours(1)).naive_utc();
        client
            .execute(
                "INSERT INTO auth_session (token, person_id, expires_at, created_at) \
                 VALUES ($1, $2, $3, $3)",
                &[&signed, &"cov-v2".to_string(), &past],
            )
            .await
            .unwrap();

        // 库里有行但已过期：SELECT 的 expires_at > NOW() 过滤掉，不得恢复
        assert!(manager.validate_session("cov-tok-3").await.is_none());
        cleanup("cov-v2").await;
    }

    #[tokio::test]
    async fn pg_remove_session_deletes_db_row() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-r1").await;
        let manager = db_manager(600, Some("cov-hmac-secret"));
        manager
            .create_session("cov-r1".to_string(), "cov-tok-4".to_string())
            .await
            .unwrap();
        assert_eq!(row_count(&manager.sign_token("cov-tok-4")).await, 1);

        manager.remove_session("cov-tok-4").await;
        assert_eq!(
            row_count(&manager.sign_token("cov-tok-4")).await,
            0,
            "登出必须同时删掉 PG 行，否则重启后凭旧 token 复活"
        );
        cleanup("cov-r1").await;
    }

    #[tokio::test]
    async fn pg_remove_sessions_by_person_deletes_only_that_persons_rows() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-m1").await;
        cleanup("cov-m2").await;
        let manager = db_manager(600, Some("cov-hmac-secret"));
        manager
            .create_session("cov-m1".to_string(), "cov-tok-5".to_string())
            .await
            .unwrap();
        manager
            .create_session("cov-m2".to_string(), "cov-tok-6".to_string())
            .await
            .unwrap();

        manager.remove_sessions_by_person("cov-m1").await;
        assert_eq!(row_count(&manager.sign_token("cov-tok-5")).await, 0);
        assert_eq!(
            row_count(&manager.sign_token("cov-tok-6")).await,
            1,
            "删人只删该人的会话，不得波及其它人"
        );
        cleanup("cov-m1").await;
        cleanup("cov-m2").await;
    }

    #[tokio::test]
    async fn pg_broadcast_logout_clears_memory_sessions_before_threshold() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        cleanup("cov-b1").await;
        let manager = pool_manager(600, None);
        let client = db().await;
        // 真实时序（safe_logout）：先有会话，登出时才写入阈值 = 登出时刻。
        // 会话 created_at = now < threshold = now+1s → 广播后必须被清。
        manager
            .create_session("cov-b1".to_string(), "cov-tok-7".to_string())
            .await
            .unwrap();
        assert_eq!(count(&manager).await, 1);

        let threshold = (Utc::now() + Duration::seconds(1)).naive_utc();
        client
            .execute(
                "INSERT INTO auth_token_threshold (person_unique, threshold_time) VALUES ($1, $2)",
                &[&"cov-b1".to_string(), &threshold],
            )
            .await
            .unwrap();

        manager.broadcast_logout("cov-b1").await;
        assert_eq!(
            count(&manager).await,
            0,
            "阈值注销必须清掉本进程内早于阈值的会话"
        );

        // 无阈值行的人：直接返回，不得 panic
        manager.broadcast_logout("cov-b1-nobody").await;
        // 阈值行被删（query_opt 返回 None）：直接返回，不得 panic
        client
            .execute(
                "DELETE FROM auth_token_threshold WHERE person_unique = $1",
                &[&"cov-b1".to_string()],
            )
            .await
            .unwrap();
        manager.broadcast_logout("cov-b1").await;
        cleanup("cov-b1").await;
    }

    // ── 2026-10-29 覆盖率轮第四刀：with_pool 构造器 + 扫描器首 tick ──
    #[tokio::test]
    async fn with_pool_uses_default_config_and_stores_pool() {
        let manager = SessionManager::with_pool(crate::testing::test_pool());
        assert!(manager.pool.is_some(), "with_pool 必须带上池");
        assert_eq!(
            manager.auth_config.session_ttl_seconds,
            crate::config::DEFAULT_SESSION_TTL_SECONDS,
            "with_pool 用默认 TTL（重载构造器的职责是覆盖它）"
        );
    }

    #[tokio::test]
    async fn threshold_scanner_picks_up_pending_rows_on_first_tick() {
        if !crate::testing::is_db_available().await {
            eprintln!("SKIP: no database available (set DATABASE_URL)");
            return;
        }
        let pool = crate::testing::test_pool();
        let client = pool.get().await.unwrap();
        client
            .execute(
                "DELETE FROM auth_token_threshold WHERE person_unique LIKE 'cov-scan%'",
                &[],
            )
            .await
            .unwrap();
        // 阈值行先于管理器构造：扫描器首 tick（构造后的第一个 yield 处触发）
        // 必然查到这行并广播——覆盖「有行 → 逐个 broadcast」的循环体。
        // 阈值拨到过去：广播不会误清之后创建的会话（created_at > threshold）。
        let past = (chrono::Utc::now() - chrono::Duration::hours(1)).naive_utc();
        client
            .execute(
                "INSERT INTO auth_token_threshold (person_unique, threshold_time) VALUES ($1, $2)",
                &[&"cov-scan-p1".to_string(), &past],
            )
            .await
            .unwrap();

        let manager = SessionManager::with_pool_and_config(
            pool,
            AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: 600,
            },
        );
        manager
            .create_session("cov-scan-p1".to_string(), "cov-scan-tok".to_string())
            .await
            .unwrap();
        assert_eq!(count(&manager).await, 1, "过去阈值不得清掉新会话");
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        client
            .execute(
                "DELETE FROM auth_token_threshold WHERE person_unique LIKE 'cov-scan%'",
                &[],
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn failing_pool_threshold_check_fails_open_and_persist_is_silent() {
        // 失败池：check_token_threshold 的 pool.get Err 臂 → false（不拦登录）；
        // persist_to_db 的 `if let Ok(client)` 静默跳过（best-effort 契约）——
        // 会话仍进内存、create_session 仍 Ok：单实例降级语义的钉子。
        let manager = SessionManager::with_pool_and_config(
            crate::testing::failing_pool(),
            AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: 600,
            },
        );
        let created = manager
            .create_session("cov-fp".to_string(), "cov-fp-tok".to_string())
            .await
            .unwrap();
        assert_eq!(created.person_unique, "cov-fp");
        // t153：禁用闸对取连接错误改为 fail-closed（见
        // disabled_gate_db_error_fails_closed_and_not_cached），因此 validate 不再成功；
        // 这里改钉原意「会话已进内存」并显式钉住新的失败语义（收紧而非放宽）。
        assert_eq!(count(&manager).await, 1, "单实例降级：会话仍进内存");
        assert!(
            manager.validate_session("cov-fp-tok").await.is_none(),
            "t153：数据库错误时禁用闸必须 fail-closed"
        );
    }

    #[tokio::test]
    async fn failing_pool_logout_and_broadcast_degrade_gracefully() {
        let manager = SessionManager::with_pool_and_config(
            crate::testing::failing_pool(),
            AuthConfig {
                public_origin: "http://localhost:3000".to_string(),
                cookie_secure: false,
                session_ttl_seconds: 600,
            },
        );
        manager
            .create_session("cov-fp2".to_string(), "cov-fp2-tok".to_string())
            .await
            .unwrap();
        // remove_session / remove_sessions_by_person / broadcast_logout 在池失败时
        // 仍要完成内存侧清理（本地登出生效），只是 PG 侧静默跳过
        manager.remove_session("cov-fp2-tok").await;
        assert_eq!(count(&manager).await, 0, "登出的内存侧必须生效");
        manager
            .create_session("cov-fp3".to_string(), "cov-fp3-tok".to_string())
            .await
            .unwrap();
        manager.remove_sessions_by_person("cov-fp3").await;
        assert_eq!(count(&manager).await, 0);
        manager
            .create_session("cov-fp4".to_string(), "cov-fp4-tok".to_string())
            .await
            .unwrap();
        // 池失败时 broadcast_logout 在 pool.get 处提前返回（不做内存清理）：
        // 这是有意的降级链——safe_logout 先调 remove_sessions_by_person（内存侧
        // 独立生效，上面已验证），广播只是冗余的第二道；钉住该契约防误改。
        manager.broadcast_logout("cov-fp4").await;
        assert_eq!(
            count(&manager).await,
            1,
            "池失败时广播登出降级为 no-op，内存清理由 remove_sessions_by_person 负责"
        );
    }
    /// t618：DB 不可用时阈值扫描必须返回 Err（上层据此 warn + 下轮重试），
    /// 而不是像旧实现那样被 `if let Ok(..)` 静默吞掉。
    #[tokio::test]
    async fn threshold_scan_surfaces_db_failure() {
        let mut cfg = deadpool_postgres::tokio_postgres::Config::new();
        cfg.host("127.0.0.1");
        cfg.port(1); // 无人监听：get() 必然失败
        let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
        let pool = deadpool_postgres::Pool::builder(mgr)
            .runtime(deadpool_postgres::Runtime::Tokio1)
            .create_timeout(Some(std::time::Duration::from_millis(300)))
            .max_size(1)
            .build()
            .unwrap();
        let manager = SessionManager::with_pool(pool);
        let result = manager.scan_threshold_once().await;
        assert!(
            result.is_err(),
            "DB 不可用时必须返回错误而不是静默空转（实际 {result:?}）"
        );
    }
}
