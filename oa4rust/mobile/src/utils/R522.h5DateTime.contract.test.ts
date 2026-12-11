// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t128 / R522：H5 时间戳统一格式化为 YYYY-MM-DD HH:mm（去微秒），解析失败回落原串。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatDateTime } from './datetime'

const SRC = resolve(import.meta.dirname, '..')
const recycle = readFileSync(resolve(SRC, 'pages/recycle/recycle.vue'), 'utf8')
const start = readFileSync(resolve(SRC, 'pages/process/start.vue'), 'utf8')
const MICROSECOND = /\.\d{3,}/

describe('H5 时间戳统一格式化（R522）', () => {
  it('① 回收站删除时间：带微秒的服务端串输出 YYYY-MM-DD HH:mm', () => {
    expect(formatDateTime('2026-11-22 03:39:09.735046')).toBe('2026-11-22 03:39')
  })

  it('② 发起流程创建时间：带微秒的服务端串输出 YYYY-MM-DD HH:mm', () => {
    expect(formatDateTime('2026-11-20 17:26:42.776359')).toBe('2026-11-20 17:26')
  })

  it('③ 两页都引用同一工具，不各自再写一份格式化', () => {
    for (const source of [recycle, start]) {
      expect(source).toContain("import { formatDateTime } from '@/utils/datetime'")
      expect(source).toMatch(/formatDateTime\(/)
      expect(source).not.toMatch(/toLocaleString\(/)
    }
  })

  it('④ 解析失败回落原串：不出现 Invalid Date，也不变成空', () => {
    for (const raw of ['not-a-date', '2026-02-30 10:00', '2026-11-07 25:00:00']) {
      expect(formatDateTime(raw)).toBe(raw)
      expect(formatDateTime(raw)).not.toContain('Invalid')
      expect(formatDateTime(raw)).not.toBe('')
    }
    expect(formatDateTime('')).toBe('')
    expect(formatDateTime(undefined)).toBe('')
  })

  it('反证① recycle.vue 不再直出原始 t：退回 String(t) 就泄漏微秒', () => {
    const at = recycle.indexOf('function metaOf')
    const metaOf = recycle.slice(at, at + 320)
    expect(metaOf).toContain('formatDateTime(String(t))')
    const mutated = metaOf.replace('formatDateTime(String(t))', 'String(t)')
    expect(mutated).not.toBe(metaOf)
    expect(mutated).not.toContain('formatDateTime(')
    const raw = '2026-11-22 03:39:09.735046'
    expect(raw).toMatch(MICROSECOND)
    expect(formatDateTime(raw)).not.toMatch(MICROSECOND)
  })

  it('反证② process/start.vue 不再原样塞 row.createTime：退回旧写法就带微秒', () => {
    expect(start).not.toMatch(/createTime: String\(row\.createTime \?\? ''\)/)
    expect(start).toMatch(/createTime: formatDateTime\(String\(row\.createTime \?\? ''\)\)/)
    const mutated = start.replace(
      "createTime: formatDateTime(String(row.createTime ?? ''))",
      "createTime: String(row.createTime ?? '')",
    )
    expect(mutated).toMatch(/createTime: String\(row\.createTime \?\? ''\)/)
    expect('2026-11-20 17:26:42.776359').toMatch(MICROSECOND)
  })

  it('反证③ 输出恒为分钟精度，不含微秒小数', () => {
    for (const raw of ['2026-11-22 03:39:09.735046', '2026-11-20 17:26:42.776359']) {
      expect(formatDateTime(raw)).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/)
      expect(formatDateTime(raw)).not.toMatch(MICROSECOND)
    }
  })
})
