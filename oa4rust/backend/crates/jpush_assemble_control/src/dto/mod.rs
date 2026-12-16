// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! jpush_assemble_control 的行 DTO 与契约测试工具。
//! 仅覆盖形状稳定、SELECT 精确、复用≥3 的推送配置行族（JpushRow）。

pub(crate) mod contract;
pub(crate) mod jpush_row;

pub(crate) use jpush_row::JpushRow;
