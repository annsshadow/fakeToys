// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(resolve(import.meta.dirname, './bbs/new.vue'), 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

const SCRIPT = SRC.slice(0, SRC.indexOf('<template>'))
const STYLE = SRC.slice(SRC.indexOf('<style'))
const HEAD_SCRIPT = 'c96f14d839c7c23d3d15cf2e63d1d0ddb2ce19a993420fb6b04a396ae4a02fe1'
const HEAD_STYLE = '7bde63957871e5dcceed99ccf2d9b0283dddb270a262e9ad9319aab379c8969f'

const A_OPEN = '<view class="field" role="region" aria-label="版块选择">'
const B_OPEN = '<view class="content-section" role="region" aria-label="主题内容">'
const C_OPEN = '<view class="submit ai-brand-fill" role="region" aria-label="发布操作" :class="{ disabled: !canSubmit() }" @tap="submit">'
const TPL_END = '</template>'

function between(start: string, end: string): string {
  const a = SRC.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = SRC.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return SRC.slice(a + start.length, b)
}

const selectionSlice = between(A_OPEN, B_OPEN)
const contentSlice = between(B_OPEN, C_OPEN)
const publishSlice = between(C_OPEN, TPL_END)

describe('R36 移动发布主题页三分区（new.vue）', () => {
  it('三分区 role=region 恰好3个、aria-label 顺序 版块选择→主题内容→发布操作、切片严格归属', () => {
    expect((SRC.match(/role="region"/g) ?? []).length).toBe(3)
    expect(SRC).toContain('aria-label="版块选择"')
    expect(SRC).toContain('aria-label="主题内容"')
    expect(SRC).toContain('aria-label="发布操作"')
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(selectionSlice).toContain('aria-label="版块"')
    expect(selectionSlice).not.toContain('v-model="title"')
    expect(selectionSlice).not.toContain('v-model="content"')
    expect(contentSlice).toContain('v-model="title"')
    expect(contentSlice).toContain('v-model="content"')
    expect(contentSlice).not.toContain('aria-label="版块"')
    expect(contentSlice).not.toContain('@change="onForumChange"')
    expect(publishSlice).toContain('发布主题')
    expect(publishSlice).not.toContain('v-model=')
  })

  it('交互真消费非死控件：picker/input/textarea/submit 全原样保留', () => {
    expect(selectionSlice).toContain(':range="forums.map((f) => f.name)"')
    expect(selectionSlice).toContain('@change="onForumChange"')
    expect(selectionSlice).toContain('forumName()')
    expect(selectionSlice).toContain('请选择版块')
    expect(contentSlice).toContain('v-model="title"')
    expect(contentSlice).toContain('maxlength="100"')
    expect(contentSlice).toContain('aria-label="标题"')
    expect(contentSlice).toContain('v-model="content"')
    expect(contentSlice).toContain('aria-label="内容"')
    expect(C_OPEN).toContain(':class="{ disabled: !canSubmit() }"')
    expect(C_OPEN).toContain('@tap="submit"')
    expect(publishSlice).toContain("submitting ? '发布中…' : '发布主题'")
  })

  it('发帖任务流顺序严格递增：版块 picker → 标题 input → 内容 textarea → 发布 submit', () => {
    const p = SRC.indexOf(':range="forums.map((f) => f.name)"')
    const t = SRC.indexOf('v-model="title"')
    const ct = SRC.indexOf('v-model="content"')
    const s = SRC.indexOf('@tap="submit"')
    expect(p).toBeGreaterThanOrEqual(0)
    expect(t).toBeGreaterThan(p)
    expect(ct).toBeGreaterThan(t)
    expect(s).toBeGreaterThan(ct)
  })

  it('script 与 style 逐字零改（sha256 与 HEAD 一致）、newSubmitGuard 业务锚点保留、script 无 role=region', () => {
    expect(sha256(SCRIPT)).toBe(HEAD_SCRIPT)
    expect(sha256(STYLE)).toBe(HEAD_STYLE)
    expect(SCRIPT).toContain("onceAction('bbs-topic-create')")
    expect(SCRIPT).toContain("feedback.success('发布成功')")
    expect(SCRIPT).toContain("feedback.error('发布失败，请重试')")
    expect(SCRIPT).toContain('}, 600)')
    expect(SCRIPT).toContain('const canSubmit = () =>')
    expect(SCRIPT).toContain('bbsApi.forumList()')
    expect(SCRIPT).toContain('bbsApi.topicCreate(')
    expect(SCRIPT).not.toContain('role="region"')
  })

  it('三分区结构严格：唯一带 role 的 field、content-section 恰好包住标题+内容两个 field', () => {
    expect((SRC.match(/<view class="field" role="region"/g) ?? []).length).toBe(1)
    expect((SRC.match(/<view class="content-section" role="region"/g) ?? []).length).toBe(1)
    expect((contentSlice.match(/<view class="field">/g) ?? []).length).toBe(2)
    expect(selectionSlice).not.toContain('content-section')
    expect(contentSlice.indexOf('v-model="title"')).toBeLessThan(contentSlice.indexOf('v-model="content"'))
  })

  it('守卫锚点保留：page ai-surface-gradient / submit ai-brand-fill / 禁 #hex / style 无 role', () => {
    expect(SRC).toContain('<view class="page ai-surface-gradient">')
    expect(C_OPEN).toContain('ai-brand-fill')
    expect(STYLE).not.toContain('role="region"')
    expect(STYLE).not.toContain('role=region')
    expect(SRC).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
  })
})
