// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import type { VersionHistoryEntry } from '../types/api'

/**
 * 操作历史的行键：`timestamp` 由后端 `datetime.now().isoformat()` 生成（微秒精度，
 * 每追加一条操作一条），再拼上 action/version_id 兜底。不用渲染下标：换页/刷新后
 * 下标会把不同事件认成同一行（antd v6 也已弃用 rowKey 的 index 参数）。
 */
export const historyRowKey = (entry: VersionHistoryEntry) =>
  `${entry.timestamp}|${entry.action}|${entry.version_id}`
