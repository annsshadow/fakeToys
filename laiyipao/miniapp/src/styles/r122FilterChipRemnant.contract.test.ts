// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R122 筛选/切换 chip 四件套范围遗漏契约（test-first RED）。
 * 真实 fs.readFileSync 读 5 页 vue + tokens.css + 2 个既有契约，禁止内嵌实现副本。
 * 补 R120 实施遗漏的 6 组带选中态可点 chip：四件套 role=button + tabindex=0
 * + @keydown.enter 同名 handler + :aria-pressed 同值表达式（@click 原样保留）。
 * stage 章节切换 R100 已补三件套，本轮仅补 aria-pressed（scope=pressed-only，不重复三件套）。
 * 定位按 class + @click handler 双锚点取开标签块（lastIndexOf 起始），不依赖行号。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const srcRoot = join(__dirname, '..')
const read = (p: string): string => readFileSync(join(srcRoot, p), 'utf8')
const BS = String.fromCharCode(92)

type ChipCase = {
  name: string
  file: string
  cls: string
  handler: string[]
  pressed: string[]
  stateKey: string
  scope: 'full' | 'pressed-only'
}

const CASES: ChipCase[] = [
  { name: 'announcements 公告时间筛选', file: 'subPackages/extra/pages/announcements/announcements.vue', cls: 'class="filter-chip"', handler: ['annFilter = f.key'], pressed: ['annFilter === f.key'], stateKey: 'active', scope: 'full' },
  { name: 'stage 章节切换', file: 'pages/stage/stage.vue', cls: 'class="chapter-chip"', handler: ['switchChapter(ch.id)'], pressed: ['curChapter === ch.id'], stateKey: 'active', scope: 'pressed-only' },
  { name: 'reactions 贡献视图切换', file: 'pages/reactions/reactions.vue', cls: 'class="r19-toggle-btn"', handler: ["rdiView = 'count'", "rdiView = 'damage'"], pressed: ["rdiView === 'count'", "rdiView === 'damage'"], stateKey: 'active', scope: 'full' },
  { name: 'bag 技能元素筛选', file: 'pages/bag/bag.vue', cls: 'class="chip tap"', handler: ['skillFilterEl = f.key'], pressed: ['skillFilterEl === f.key'], stateKey: 'hit', scope: 'full' },
  { name: 'bag 只看已拥有', file: 'pages/bag/bag.vue', cls: 'class="chip tap"', handler: ['skillOwnedOnly = !skillOwnedOnly'], pressed: ['skillOwnedOnly'], stateKey: 'hit', scope: 'full' },
  { name: 'me 我的页签', file: 'pages/me/me.vue', cls: 'class="chip tap"', handler: ['meTab = t.key'], pressed: ['meTab === t.key'], stateKey: 'hit', scope: 'full' }
]

const SRC: Record<string, string> = {}
for (const c of CASES) if (!SRC[c.file]) SRC[c.file] = read(c.file)

function chipBlock(src: string, cls: string, handler: string): string {
  const click = '@click="' + handler + '"'
  let from = 0
  for (let i = 0; i < 50; i++) {
    const ci = src.indexOf(click, from)
    if (ci < 0) break
    const ts = src.lastIndexOf('<text', ci)
    const vs = src.lastIndexOf('<view', ci)
    const start = Math.max(ts, vs)
    const end = src.indexOf('>', ci)
    if (start >= 0 && end > ci) {
      const block = src.slice(start, end + 1)
      if (block.includes(cls)) return block
    }
    from = ci + 1
  }
  return ''
}

describe('R122 筛选/切换 chip 四件套范围遗漏契约', () => {
  // ===== 6 缺口 it（RED 必失败）=====
  for (const c of CASES) {
    it('缺口 ' + c.name + ' 须补四件套', () => {
      for (let i = 0; i < c.handler.length; i++) {
        const block = chipBlock(SRC[c.file], c.cls, c.handler[i])
        expect(block, c.file + ' 须按 class+handler 双锚点定位 chip 开标签').not.toBe('')
        if (c.scope === 'pressed-only') {
          expect(block, c.name + ' 须 :aria-pressed 同值表达式').toContain(':aria-pressed="' + c.pressed[i] + '"')
        } else {
          expect(block, c.name + ' 须 role="button"').toContain('role="button"')
          expect(block, c.name + ' 须 tabindex="0"').toContain('tabindex="0"')
          expect(block, c.name + ' 须 @keydown.enter 复用同 handler').toContain('@keydown.enter="' + c.handler[i] + '"')
          expect(block, c.name + ' 须 :aria-pressed 同值表达式').toContain(':aria-pressed="' + c.pressed[i] + '"')
        }
      }
    })
  }

  // ===== 6 不变量 it（RED 全通过）=====
  it('不变量1：令牌三锚点未漂移', () => {
    const t = read('styles/tokens.css')
    expect(t).toMatch(new RegExp('--lyp-token-version' + BS + 's*:' + BS + 's*lyp-tokens-v1'))
    expect(t).toMatch(new RegExp('--lyp-r3-version' + BS + 's*:' + BS + 's*lyp-tokens-v3-r3'))
    expect(t).toMatch(new RegExp('--lyp-r6-version' + BS + 's*:' + BS + 's*lyp-tokens-r6'))
  })

  it('不变量2：5 页业务与令牌零 --r122-', () => {
    for (const f of Object.keys(SRC)) expect(SRC[f], f + ' 零 --r122-').not.toContain('--r122-')
    expect(read('styles/tokens.css')).not.toContain('--r122-')
  })

  it('不变量3：6 组原 @click + class + :class 状态类原样保留', () => {
    for (const c of CASES) {
      for (let i = 0; i < c.handler.length; i++) {
        const block = chipBlock(SRC[c.file], c.cls, c.handler[i])
        expect(block, c.name + ' 原 @click 须保留').toContain('@click="' + c.handler[i] + '"')
        expect(block, c.name + ' 原 class 须保留').toContain(c.cls)
        expect(block, c.name + ' 原 :class 状态类须保留').toContain(c.stateKey + ': ' + c.pressed[i])
      }
    }
  })

  it('不变量4：6 组 aria-pressed 禁静态 true/false', () => {
    for (const c of CASES) {
      for (let i = 0; i < c.handler.length; i++) {
        const block = chipBlock(SRC[c.file], c.cls, c.handler[i])
        expect(block, c.name + ' 禁静态 aria-pressed="true"').not.toContain('aria-pressed="true"')
        expect(block, c.name + ' 禁静态 aria-pressed="false"').not.toContain('aria-pressed="false"')
      }
    }
  })

  it('不变量5：stage 三件套(R100)保留 + R100/R120 既有契约仍在', () => {
    const stage = chipBlock(SRC['pages/stage/stage.vue'], 'class="chapter-chip"', 'switchChapter(ch.id)')
    expect(stage).toContain('role="button"')
    expect(stage).toContain('tabindex="0"')
    expect(stage).toContain('@keydown.enter="switchChapter(ch.id)"')
    for (const p of ['styles/r100ClickableView.contract.test.ts', 'styles/r120FilterChipKeyboard.contract.test.ts']) {
      expect(read(p).length, p + ' 须存在且非空').toBeGreaterThan(100)
    }
  })

  it('不变量6：reactions 贡献视图容器 aria-label 保留', () => {
    expect(SRC['pages/reactions/reactions.vue'], '容器 aria-label 须保留').toContain('class="r19-view-toggle" aria-label="贡献视图切换"')
  })
})
