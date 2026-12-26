// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//! 日历访问语义（t159）：SQL 版 `calendar` 与 ORM 版 `calendar_core_entity`
//! 共用的访问意图、分页上限、打开行查询与纯判定/白名单函数，避免两版口径漂移。
//!
//! 两版查的表不同（SQL 版 `CAL_CALENDAR`、ORM 版 `x_cal_calendar`），因此各给
//! 一条打开行 SQL；除表名外谓词逐字一致。读权限看 is_public、createor、target
//! 与 admin（身份 trim + 小写归一）；写权限只看 createor 与 admin，空属主仅 admin。

use crate::error::AppError;

/// 日历访问意图：Read = 可见即可；Write = 必须属主/admin。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarAccess {
    Read,
    Write,
}

/// 日历列表分页上限（公开/我的）。
pub const CALENDAR_LIST_LIMIT: i64 = 50;
/// 事件列表分页上限（与两版口径对齐）。
pub const CALENDAR_EVENT_PAGE_MAX: i64 = 100;

/// SQL 版打开中的日历行。
pub const CALENDAR_BY_ID_SQL: &str = "SELECT id, createor, target, is_public FROM CAL_CALENDAR WHERE id=$1 AND status='OPEN' AND deleted_at IS NULL";
/// ORM 版打开中的日历行（x_cal_calendar）：谓词与 SQL 版逐字一致，仅表名不同。
pub const X_CALENDAR_BY_ID_SQL: &str = "SELECT id, createor, target, is_public FROM x_cal_calendar WHERE id=$1 AND status='OPEN' AND deleted_at IS NULL";

/// 身份归一：trim + 小写；空身份绝不匹配。
fn identity_matches(owner: &str, actor: &str) -> bool {
    let owner = owner.trim();
    !owner.is_empty() && owner.to_lowercase() == actor.trim().to_lowercase()
}

/// 读可见：公开直读；否则属主或 admin。空属主（遗留行）仅 admin。
/// t159：`target` 指向 actor 的共享日历同样可读，与 list/my 谓词保持同口径。
pub fn calendar_visible(
    is_public: bool,
    owner: &str,
    target: &str,
    actor: &str,
    is_admin: bool,
) -> bool {
    if is_public || is_admin || identity_matches(target, actor) {
        return true;
    }
    identity_matches(owner, actor)
}

/// 写归属：属主或 admin。空属主（遗留行）仅 admin。
pub fn calendar_writable(owner: &str, actor: &str, is_admin: bool) -> bool {
    is_admin || identity_matches(owner, actor)
}

/// target 仅允许：空 / "person" / 本人；其他值需 admin。
pub fn calendar_target_allowed(target: &str, actor: &str) -> bool {
    let target = target.trim();
    target.is_empty()
        || target.eq_ignore_ascii_case("person")
        || target.eq_ignore_ascii_case(actor.trim())
}

/// visibility 白名单（缺省 PUBLIC，统一大写）。
pub fn normalize_visibility(raw: Option<&str>) -> Result<String, AppError> {
    match raw.map(|s| s.trim().to_ascii_uppercase()) {
        None => Ok("PUBLIC".to_string()),
        Some(v) if v == "PUBLIC" || v == "PRIVATE" => Ok(v),
        Some(other) => Err(AppError::BadRequest(format!(
            "unsupported visibility: {other}"
        ))),
    }
}

/// status 白名单（缺省沿用现值，统一大写）。
pub fn normalize_status(raw: Option<&str>) -> Result<Option<String>, AppError> {
    match raw.map(|s| s.trim().to_ascii_uppercase()) {
        None => Ok(None),
        Some(v) if v == "OPEN" || v == "CLOSED" => Ok(Some(v)),
        Some(other) => Err(AppError::BadRequest(format!("unsupported status: {other}"))),
    }
}
