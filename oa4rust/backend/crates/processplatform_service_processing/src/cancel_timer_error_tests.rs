// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t950：`cancel_timer` 的归属校验查询失败必须向上传播。
//!
//! 修前 `if let Ok(client) = pool.get().await { if let Ok(Some(row)) = ... }`
//! 在取连接/查询失败时静默跳过校验，随后照常取消任务（DB 故障即鉴权旁路）。
//! 本测试用无人监听的端口构造必然失败的池，并给 TimerRegistry 不接池
//! （内存侧取消恒成功），因此修前返回 Ok、修后返回 Err。

#[cfg(test)]
mod tests {
    use axum::extract::{Extension, Path};
    use deadpool_postgres::Pool;
    use shared::session::Session;

    use crate::cancel_timer;
    use crate::timer::TimerRegistry;

    /// 127.0.0.1:1 无人监听：`get()` 必然失败且由 create_timeout 兜住
    /// （与 `shared_http` 的 `failing_pool` 同法，见 session.rs 的
    /// `threshold_scan_surfaces_db_failure`）。
    fn failing_pool() -> Pool {
        let mut cfg = deadpool_postgres::tokio_postgres::Config::new();
        cfg.host("127.0.0.1");
        cfg.port(1);
        let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
        deadpool_postgres::Pool::builder(mgr)
            .runtime(deadpool_postgres::Runtime::Tokio1)
            .create_timeout(Some(std::time::Duration::from_millis(300)))
            .max_size(1)
            .build()
            .expect("failing pool build")
    }

    fn test_session() -> Session {
        let now = chrono::Utc::now().naive_utc();
        Session {
            token: "t950-tok".to_string(),
            person_unique: "t950-person".to_string(),
            created_at: now,
            expires_at: now + chrono::Duration::seconds(600),
        }
    }

    #[tokio::test]
    async fn cancel_timer_propagates_ownership_lookup_failure() {
        let pool = failing_pool();
        let timer = TimerRegistry::new();
        let result = cancel_timer(
            Extension(pool),
            Extension(timer),
            Some(Extension(test_session())),
            Path("t950-job".to_string()),
        )
        .await;
        assert!(
            result.is_err(),
            "DB 不可用时必须失败，不能跳过归属校验后返回取消成功"
        );
    }
}
