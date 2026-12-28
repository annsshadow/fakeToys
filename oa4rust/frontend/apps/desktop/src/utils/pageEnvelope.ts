// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 分页响应信封的统一拆包（单一真源）。
 *
 * 后端历史上存在两种分页形状：
 *  - 单层信封：`{ data: [...], count: N, size, type: "success" }`（ActionResult::legacy_success）
 *  - 嵌套信封：`{ data: { data: [...], count: N } }`（历史双信封）
 *
 * 视图层不得各写一套 `data.count ?? data.total ?? ...` 回退链，更不得用
 * `rows.length` 冒充总数：`total` 只取显式 count/total，取不到一律返回 `null`。
 */
export interface PageEnvelope<T = unknown> {
  rows: T[]
  /** 后端显式总数；信封未携带或非数字时为 null（绝不回退为 rows.length）。 */
  total: number | null
}

function toFiniteNumber(value: unknown): number | null {
  if (typeof value === 'number') return Number.isFinite(value) ? value : null
  if (typeof value === 'string' && value.trim() !== '') {
    const parsed = Number(value)
    return Number.isFinite(parsed) ? parsed : null
  }
  return null
}

function pickRows(response: unknown): unknown[] {
  if (Array.isArray(response)) return response
  if (!response || typeof response !== 'object') return []
  const root = response as Record<string, unknown>
  const rootData = root.data
  if (Array.isArray(rootData)) return rootData
  if (rootData && typeof rootData === 'object') {
    const inner = rootData as Record<string, unknown>
    if (Array.isArray(inner.data)) return inner.data
    if (Array.isArray(inner.rows)) return inner.rows
    if (Array.isArray(inner.list)) return inner.list
    if (Array.isArray(inner.items)) return inner.items
  }
  if (Array.isArray(root.rows)) return root.rows
  if (Array.isArray(root.list)) return root.list
  if (Array.isArray(root.items)) return root.items
  return []
}

function pickTotal(response: unknown): number | null {
  if (!response || typeof response !== 'object' || Array.isArray(response)) return null
  const root = response as Record<string, unknown>
  const rootData =
    root.data && typeof root.data === 'object' && !Array.isArray(root.data)
      ? (root.data as Record<string, unknown>)
      : null
  // 嵌套 data.count 优先于根级 count（历史双信封口径）；total 只作兜底。
  const candidates: unknown[] = [rootData?.count, rootData?.total, root.total, root.count]
  for (const candidate of candidates) {
    const parsed = toFiniteNumber(candidate)
    if (parsed !== null) return parsed
  }
  return null
}

/** 拆解分页响应：返回 `{ rows, total }`，total 缺失时为 null。 */
export function unwrapPage<T = unknown>(response: unknown): PageEnvelope<T> {
  return { rows: pickRows(response) as T[], total: pickTotal(response) }
}
