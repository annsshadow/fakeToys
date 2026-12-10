// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t146 渲染级契约：草稿箱「创建时间」与回收站「删除时间」统一为 formatBusinessDateTime（YYYY-MM-DD HH:mm），
 * 空值各自保留既有占位（草稿箱「—」、回收站「-」）。
 * 做法：从源码取出两个函数的真实函数体，在受控作用域里用真实格式化器求值；
 * 反证把函数体改回直出 / toLocaleString / 去掉占位，证明正向断言确实会红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatBusinessDateTime, parseServerDate } from '../utils/date'

const VDIR = import.meta.dirname
const RAW_DRAFT = '2026-12-10 09:44:13.727996+08'
const RAW_RECYCLE = '2026-12-10 14:33:53'

function source(file: string): string {
  return readFileSync(resolve(VDIR, file), 'utf8')
}

/** 取出 function <name>(...)...{ body } 的函数体；两个函数体内都没有嵌套花括号。 */
function functionBody(src: string, name: string): string {
  const match = src.match(new RegExp('function ' + name + '\\([^)]*\\)[^{]*\\{([\\s\\S]*?)\\n\\}'))
  return match ? match[1] : ''
}

function runDraft(body: string, row: Record<string, unknown> | null): string {
  const fn = new Function('formatBusinessDateTime', 'row', body) as (f: typeof formatBusinessDateTime, r: Record<string, unknown> | null) => string
  return fn(formatBusinessDateTime, row)
}

function runRecycle(body: string, d?: string): string {
  const fn = new Function('formatBusinessDateTime', 'parseServerDate', 'd', body) as (f: typeof formatBusinessDateTime, p: typeof parseServerDate, v?: string) => string
  return fn(formatBusinessDateTime, parseServerDate, d)
}

/** 正向守卫：返回空串表示达标，否则是失败原因。 */
function draftGuard(body: string): string {
  const rendered = runDraft(body, { createTime: RAW_DRAFT })
  if (rendered !== '2026-12-10 09:44') return '草稿时间格式不符：' + rendered
  if (/\d{2}:\d{2}:\d{2}/.test(rendered)) return '草稿时间仍有秒级三连'
  if (/\.\d+/.test(rendered) || rendered.includes('+08')) return '草稿时间仍有微秒或时区后缀'
  if (runDraft(body, { createTime: null }) !== '—') return '草稿空值未回落「—」'
  if (runDraft(body, { xcreateTime: RAW_DRAFT }) !== '2026-12-10 09:44') return '草稿 xcreateTime 未走同一实现'
  return ''
}

function recycleGuard(body: string): string {
  const rendered = runRecycle(body, RAW_RECYCLE)
  if (rendered !== '2026-12-10 14:33') return '回收站时间格式不符：' + rendered
  if (rendered.includes('/')) return '回收站仍是斜杠格式'
  if (/\d{2}:\d{2}:\d{2}/.test(rendered)) return '回收站时间仍有秒级三连'
  if (runRecycle(body, undefined) !== '-') return '回收站空值未回落「-」'
  return ''
}

describe('t146 草稿箱与回收站时间统一到分钟', () => {
  const draftSrc = source('DraftBoxView.vue')
  const recycleSrc = source('RecycleApp.vue')
  const draftBody = functionBody(draftSrc, 'draftTime')
  const recycleBody = functionBody(recycleSrc, 'formatDate')

  it('①草稿箱 draftTime：微秒+时区 → YYYY-MM-DD HH:mm，xcreateTime 同源', () => {
    expect(draftBody, '未找到 draftTime 函数体').not.toBe('')
    expect(draftGuard(draftBody)).toBe('')
    expect(draftSrc, '未复用 formatBusinessDateTime').toContain('formatBusinessDateTime')
  })

  it('②回收站 formatDate：toLocaleString 斜杠格式 → YYYY-MM-DD HH:mm', () => {
    expect(recycleBody, '未找到 formatDate 函数体').not.toBe('')
    expect(recycleGuard(recycleBody)).toBe('')
    expect(recycleBody.replace(/\/\/.*$/gm, ''), '仍在使用 toLocaleString').not.toContain('toLocaleString')
  })

  it('③空值占位各自保留：草稿箱「—」、回收站「-」', () => {
    expect(runDraft(draftBody, {})).toBe('—')
    expect(runDraft(draftBody, { createTime: '' })).toBe('—')
    expect(runRecycle(recycleBody, '')).toBe('-')
    expect(runRecycle(recycleBody, undefined)).toBe('-')
  })
})

describe('t146 反证：函数体被变异后正向守卫必须失败', () => {
  const draftSrc = source('DraftBoxView.vue')
  const recycleSrc = source('RecycleApp.vue')
  const draftBody = functionBody(draftSrc, 'draftTime')
  const recycleBody = functionBody(recycleSrc, 'formatDate')

  it('基线：真实函数体通过', () => {
    expect(draftGuard(draftBody)).toBe('')
    expect(recycleGuard(recycleBody)).toBe('')
  })

  it('反证①：draftTime 改回直出 createTime', () => {
    const mutated = "\n  return String(row.createTime ?? row.xcreateTime ?? '').trim() || '—'\n"
    expect(mutated).not.toBe(draftBody)
    expect(draftGuard(mutated), '直出后守卫必须失败').not.toBe('')
    expect(runDraft(mutated, { createTime: RAW_DRAFT })).toContain('09:44:13')
  })

  it('反证②：formatDate 改回 toLocaleString(zh-CN)', () => {
    const mutated = "\n  if (!d) return '-'\n  const date = parseServerDate(d)\n  return date ? date.toLocaleString('zh-CN') : String(d)\n"
    expect(recycleGuard(mutated), '斜杠格式下守卫必须失败').not.toBe('')
    expect(runRecycle(mutated, RAW_RECYCLE)).toContain('/')
  })

  it('反证③：formatDate 去掉空值占位', () => {
    const mutated = "\n  return formatBusinessDateTime(d)\n"
    expect(recycleGuard(mutated), '去掉占位后守卫必须失败').not.toBe('')
    expect(runRecycle(mutated, undefined)).not.toBe('-')
  })
})
