// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R138 契约：日程详情类型恒破折号修复。
 * 后端 calendar_get 用 serde rename 序列化键为 type，前端读 calendarType 故恒显破折号。
 * 行为级：提取模板类型插值表达式真执行，喂后端真形状 {type:'会议'} 必须显示会议。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'CalendarApp.vue'), 'utf8')
const DASH = '\u2014'
const template = src.slice(src.indexOf('<template>'), src.lastIndexOf('</template>'))
const script = src.slice(src.indexOf('<script'))

const metaLine = template.split('\n').find((l) => l.includes('类型：') && l.includes('cal-meta'))
if (!metaLine) throw new Error('未找到类型 cal-meta 行')
const m = metaLine.match(/类型：\{\{([^}]+)\}\}/)
if (!m) throw new Error('未找到类型插值表达式')
const typeExpr = m[1].trim()
const renderType = (detail: Record<string, unknown>): string =>
  new Function('activeCalDetail', 'return (' + typeExpr + ')')(detail) as string

describe('R138 CalendarApp 日程类型显示真列修复契约', () => {
  it('后端真形状 type 经类型插值显示真类型（未修复必 RED）', () => {
    expect(renderType({ type: '会议', createor: '张三' })).toBe('会议')
  })

  it('旧形状 calendarType 兼容兜底仍生效（防删兼容臂）', () => {
    expect(renderType({ calendarType: '旧分类' })).toBe('旧分类')
  })

  it('空形状仍显示破折号兜底', () => {
    expect(renderType({})).toBe(DASH)
  })

  it('CalDetail 类型声明含 type 可选字符串且不用 any', () => {
    const at = script.indexOf('interface CalDetail')
    const block = script.slice(at, script.indexOf('}', at) + 1)
    expect(block).toContain('type?: string')
    expect(block).not.toMatch(/:\s*any\b/)
  })

  it('类型插值 calendarType 优先、type 兜底、破折号收尾', () => {
    expect(typeExpr).toContain('activeCalDetail.calendarType')
    expect(typeExpr).toContain('activeCalDetail.type')
    expect(typeExpr).toContain(DASH)
  })

  it('读路径与负责人字段不回退', () => {
    expect(script).toContain('/api/calendar/calendar/')
    expect(template).toContain('activeCalDetail.createor')
  })
})
