// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 审批动作的状态机判据（t407）。
//!
//! `retract` / `terminate` / `rollback` / `urge` 四个动作在 handler 里各有归属与事务，
//! 但「当前 work 状态能不能做这个动作」此前只靠 UPDATE 的 WHERE 隐含，没有显式判据：
//! 对已结束的 work 再 terminate 会重复写 `x_record`，对已撤销的 work 再 retract 会
//! 重复取消任务。这里把判据抽成纯函数，便于单独证伪。

use crate::AppError;

/// 审批动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkAction {
    Retract,
    Terminate,
    Rollback,
    Urge,
}

impl WorkAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Retract => "retract",
            Self::Terminate => "terminate",
            Self::Rollback => "rollback",
            Self::Urge => "urge",
        }
    }
}

/// work 的终态：任何动作都不能再改它。
pub fn is_terminal_work_status(status: &str) -> bool {
    matches!(
        status,
        "completed" | "terminated" | "retracted" | "cancelled" | "rejected" | "rerouted"
    )
}

/// 状态机判据：不可执行时返回 `AppError::Forbidden`（HTTP 403），而不是静默成功。
///
/// - retract / terminate / rollback：终态上禁止（否则重复副作用）；
/// - urge：终态上禁止（催办一个已结束的单据没有意义）。
///
/// 未知状态按「非终态」处理：宁可让请求走到后续 SQL（那里有 FOR UPDATE 与真实
/// 状态写），也不要把一个圆心状态误判成终态而拒绝真实动作。
pub fn validate_work_action(action: WorkAction, work_status: &str) -> Result<(), AppError> {
    if is_terminal_work_status(work_status) {
        return Err(AppError::Forbidden);
    }
    let _ = action; // 四个动作当前同一判据；保留参数以便将来分化。
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_statuses_reject_every_action() {
        for status in [
            "completed",
            "terminated",
            "retracted",
            "cancelled",
            "rejected",
            "rerouted",
        ] {
            for action in [
                WorkAction::Retract,
                WorkAction::Terminate,
                WorkAction::Rollback,
                WorkAction::Urge,
            ] {
                assert!(
                    validate_work_action(action, status).is_err(),
                    "{action:?} 在终态 {status} 必须被拒"
                );
            }
        }
    }

    #[test]
    fn active_statuses_allow_actions() {
        for status in ["pending", "processing", "active", ""] {
            for action in [
                WorkAction::Retract,
                WorkAction::Terminate,
                WorkAction::Rollback,
                WorkAction::Urge,
            ] {
                assert!(
                    validate_work_action(action, status).is_ok(),
                    "{action:?} 在 {status:?} 应放行"
                );
            }
        }
    }

    /// 接线守卫：判据写好了但 handler 不调用 = 白写。这里直接读 lib.rs 源码钉住
    /// terminate / retract 两条路径都过了状态机判据（与仓库其它 source-grep 守卫同型）。
    #[test]
    fn handlers_call_the_state_machine_guard() {
        let source = include_str!("lib.rs");
        for action in ["Terminate", "Retract"] {
            assert!(
                source.contains(&format!("WorkAction::{action}")),
                "lib.rs 的 {action} 路径必须过状态机判据"
            );
        }
    }
}
