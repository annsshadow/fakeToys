// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 考勤行映射的强类型 DTO（t59）。
//!
//! 字段名保持 legacy 驼峰（前端按这些键取值）；可空文本列用 `String` +
//! `unwrap_or_default`（NULL → `""`），严格复刻旧手写 `Map::from_iter` 的语义。
//! 契约测试（测试名含 `dto_contract`）逐字段断言 serde 键 == SELECT 别名、
//! from_row 列 == DTO 字段、NULL → ""。

pub(crate) mod appeal_row;
pub(crate) mod attendance_admin_row;
pub(crate) mod attendance_detail_row;
pub(crate) mod group_row;
pub(crate) mod schedule_setting_row;
pub(crate) mod self_holiday_row;
pub(crate) mod setting_row;
pub(crate) mod shift_row;
pub(crate) mod statistic_day_row;
pub(crate) mod statistic_month_row;
pub(crate) mod statistic_show_top_unit_row;
pub(crate) mod statistic_show_unit_row;
pub(crate) mod statistical_cycle_row;
pub(crate) mod unit_day_row;
pub(crate) mod workday_config_row;

pub(crate) use appeal_row::AppealRow;
pub(crate) use attendance_admin_row::AttendanceAdminRow;
pub(crate) use attendance_detail_row::AttendanceDetailRow;
pub(crate) use group_row::GroupRow;
pub(crate) use schedule_setting_row::ScheduleSettingRow;
pub(crate) use self_holiday_row::SelfHolidayRow;
pub(crate) use setting_row::SettingRow;
pub(crate) use shift_row::ShiftRow;
pub(crate) use statistic_day_row::StatisticDayRow;
pub(crate) use statistic_month_row::StatisticMonthRow;
pub(crate) use statistic_show_top_unit_row::StatisticShowTopUnitRow;
pub(crate) use statistic_show_unit_row::StatisticShowUnitRow;
pub(crate) use statistical_cycle_row::StatisticalCycleRow;
pub(crate) use unit_day_row::UnitDayRow;
pub(crate) use workday_config_row::WorkdayConfigRow;

#[cfg(test)]
pub(crate) mod contract;
