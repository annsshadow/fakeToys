// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! t998：completed_time 写无时区 TIMESTAMP 列时必须用 UTC 裸墙钟。
//!
//! 本库无时区列的统一口径是 UTC（同 crate 大量 `Utc::now().naive_utc()`，
//! 且 docs/plans/f2e-endpoint-tracker.md 记 `x_record.create_time` 为 UTC 裸时间）。
//! 用 `Local::now().naive_local()` 会在非 UTC 主机上写出偏移过的墙钟。
//! 注意：本测试在 TZ=UTC 的运行环境里对 Local 实现不具判别力（两者相同），
//! 在 +08 等非 UTC 环境里修前必红。

#[cfg(test)]
mod tests {
    /// 返回值必须落在「现在」的 UTC 墙钟附近，而不是本地墙钟。
    #[test]
    fn completed_time_uses_utc_wall_clock() {
        let before = chrono::Utc::now().naive_utc();
        let text = crate::completed_time_now();
        let after = chrono::Utc::now().naive_utc();
        let parsed = chrono::NaiveDateTime::parse_from_str(&text, "%Y-%m-%d %H:%M:%S")
            .expect("completed_time 必须是 YYYY-MM-DD HH:MM:SS");
        assert!(
            parsed >= before - chrono::Duration::seconds(1)
                && parsed <= after + chrono::Duration::seconds(1),
            "completed_time 不是 UTC 墙钟：{parsed} 不在 [{before}, {after}] 内"
        );
    }
}
