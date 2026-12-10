// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const SOURCE = readFileSync(new URL('./process.vue', import.meta.url), 'utf8')

const META_KEYS = "['applicationName', 'taskStatus', 'workStatus', 'createTime']"
const META_EXPRESSION =
  "k === 'taskStatus' || k === 'workStatus' ? statusLabel(v) : k === 'createTime' ? formatDateTime(v) : v"

const SAMPLE: Record<string, string> = {
  applicationName: '审批应用',
  taskStatus: 'active',
  workStatus: 'running',
  createTime: '2026-12-10 16:44:15.192504',
}

function metaOfSlice(source: string): string {
  const start = source.indexOf('function metaOf(')
  expect(start, 'metaOf 必须存在').toBeGreaterThan(-1)
  const end = source.indexOf('\n}', start)
  return source.slice(start, end)
}

function pushExpression(source: string): string {
  const match = metaOfSlice(source).match(/parts\.push\((.*)\)/)
  expect(match, 'metaOf 必须仍向 parts 推入展示片段').toBeTruthy()
  return match?.[1] ?? ''
}

function runMeta(expression: string): string[] {
  const statusLabel = (value: string): string => `状态:${value}`
  const formatDateTime = (value: string): string => `时间:${value}`
  const body = [
    'const parts = []',
    `const row = ${JSON.stringify(SAMPLE)}`,
    `for (const k of ${META_KEYS}) {`,
    '  const v = row[k]',
    "  if (typeof v !== 'string' || !v) continue",
    `  parts.push(${expression})`,
    '}',
    'return parts',
  ].join('\n')
  const fn = new Function('statusLabel', 'formatDateTime', body) as (
    status: (value: string) => string,
    format: (value: string) => string,
  ) => string[]
  return fn(statusLabel, formatDateTime)
}

function createTimeFormatted(expression: string): boolean {
  const parts = runMeta(expression)
  return parts.length === 4 && parts[3].startsWith('时间:')
}

function statusNeverFormatted(expression: string): boolean {
  return runMeta(expression).filter((part) => part.startsWith('时间:状态:')).length === 0
}

function detailTimesFormatted(source: string): number {
  return (source.match(/formatDateTime\(textOf\(/g) ?? []).length
}

describe('R554 审批中心时间统一到分钟精度', () => {
  it('① metaOf 的 createTime 走 formatDateTime，状态仍走 statusLabel，应用名原样', () => {
    expect(pushExpression(SOURCE)).toContain(META_EXPRESSION)
    expect(runMeta(pushExpression(SOURCE))).toEqual([
      '审批应用',
      '状态:active',
      '状态:running',
      '时间:2026-12-10 16:44:15.192504',
    ])
    expect(statusNeverFormatted(pushExpression(SOURCE))).toBe(true)
  })

  it('② 详情分区两处 sec-time 均走 formatDateTime 且空值仍回「—」', () => {
    expect(SOURCE).toContain(
      "<text class=\"sec-time\">{{ formatDateTime(textOf(rc, ['createTime'])) || '—' }}</text>",
    )
    expect(SOURCE).toContain(
      "<text class=\"sec-time\">{{ formatDateTime(textOf(w, ['createTime'])) || '—' }}</text>",
    )
    expect(detailTimesFormatted(SOURCE)).toBe(2)
  })

  it('③ 四页签 IA 与无障碍锚点保持原样', () => {
    for (const key of ['pending', 'done', 'started', 'read']) {
      expect(SOURCE).toContain(`key: '${key}'`)
    }
    expect(SOURCE).toContain('role="button" tabindex="0" aria-label="发起流程"')
    expect(SOURCE).toContain('@keydown.space.prevent="goStart"')
  })

  it('④ 复用 @/utils/datetime 的单一格式化函数，不在页面里自写格式化', () => {
    expect(SOURCE).toContain("import { formatDateTime } from '@/utils/datetime'")
    expect(SOURCE).not.toMatch(/function\s+formatDateTime/)
    expect(SOURCE).not.toContain('toLocaleString')
  })

  it('反证①：metaOf 改回原样直出必须判红', () => {
    const reverted = SOURCE.replace("k === 'createTime' ? formatDateTime(v) : v", 'v')
    expect(reverted).not.toBe(SOURCE)
    expect(createTimeFormatted(pushExpression(reverted))).toBe(false)
  })

  it('反证②：只改 metaOf 不改详情必须判红', () => {
    const noDetail = SOURCE.replace(
      /formatDateTime\(textOf\(([a-z]+), \['createTime'\]\)\)/g,
      "textOf($1, ['createTime'])",
    )
    expect(noDetail).not.toBe(SOURCE)
    expect(detailTimesFormatted(noDetail)).toBe(0)
  })

  it('反证③：把状态也丢进 formatDateTime 必须判红', () => {
    const overreached = SOURCE.replace(
      META_EXPRESSION,
      "k === 'taskStatus' || k === 'workStatus' ? formatDateTime(statusLabel(v)) : k === 'createTime' ? formatDateTime(v) : v",
    )
    expect(overreached).not.toBe(SOURCE)
    expect(statusNeverFormatted(pushExpression(overreached))).toBe(false)
  })
})
