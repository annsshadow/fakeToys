// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * AI / 导航 CTA 键盘可达性契约（test-first RED）。
 * 缺口：4 处「去XX →」导航 CTA 只有 @click，缺 role="button" / tabindex="0" /
 *   @keydown.enter 同名 handler（WCAG 2.1.1 键盘盲区）。
 * 同类 rank.vue:21 r4-ai-cta 已补四件套；R100 契约只覆盖固定 8 处，这 4 处漏网。
 * 定位：按 @click handler 反查开标签，不依赖行号（容忍上游插行漂移）。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const dir = dirname(fileURLToPath(import.meta.url))
const srcRoot = join(dir, '..')

function read(rel: string): string {
  return readFileSync(join(srcRoot, rel), 'utf8')
}

type Case = { name: string; file: string; cls: string; handler: string; tag: string }

const CASES: Case[] = [
  { name: 'reactions 查看权威结算 CTA', file: 'pages/reactions/reactions.vue', cls: 'r19-ai-cta', handler: 'rdiGoAuthority', tag: '<text' },
  { name: 'skills 去调整出战配置 CTA', file: 'subPackages/extra/pages/skills/skills.vue', cls: 'r23-ai-cta', handler: 'r23GoLoadout', tag: '<text' },
  { name: 'stage 继续挑战 CTA', file: 'pages/stage/stage.vue', cls: 'stage-hero-cta', handler: 'enter(activeLevelId)', tag: '<view' },
  { name: 'stage 去补强 CTA', file: 'pages/stage/stage.vue', cls: 'r21-coach-cta', handler: 'goCoachLevel', tag: '<text' },
]

function openingTag(src: string, c: Case): string {
  const click = '@click="' + c.handler + '"'
  const ci = src.indexOf(click)
  expect(ci, '找不到 ' + c.file + ' 的 @click="' + c.handler + '"').toBeGreaterThan(-1)
  const start = src.lastIndexOf(c.tag, ci)
  const end = src.indexOf('>', ci)
  expect(start, '标签起点').toBeGreaterThan(-1)
  expect(end, '标签终点').toBeGreaterThan(ci)
  return src.slice(start, end + 1)
}

describe('AI / 导航 CTA 键盘可达性契约', () => {
  for (const c of CASES) {
    it(c.name + ' 须 role=button + tabindex=0 + @keydown.enter 同名 handler', () => {
      const tag = openingTag(read(c.file), c)
      expect(tag, '须含 ' + c.cls + ' class').toContain(c.cls)
      expect(tag, '须补 role="button"').toContain('role="button"')
      expect(tag, '须补 tabindex="0"').toContain('tabindex="0"')
      expect(tag, '须补 @keydown.enter="' + c.handler + '"').toContain('@keydown.enter="' + c.handler + '"')
    })
  }

  it('4 处原 @click 入口全部保留（不变量）', () => {
    for (const c of CASES)
      expect(read(c.file), c.name + ' 原 @click 须保留').toContain('@click="' + c.handler + '"')
  })
})
