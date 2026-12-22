// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R120 筛选/切换 chip 键盘可达性契约（test-first RED）。
 * 真实 fs.readFileSync 读 10 页 vue + tokens.css + common.css + 4 个既有契约，禁止内嵌实现副本。
 * 缺口：16 组带选中态 chip 开标签仅 @click + :class active/hit，
 * 缺 role="button" / tabindex="0" / @keydown.enter 同名 handler / :aria-pressed 同值表达式。
 * 定位按 class + @click handler 双锚点取开标签块（lastIndexOf 起始），不依赖行号。
 * 队长裁定：aria-pressed 必须纳入（toggle button 标准语义）；敌人页元素克制行同为可点击切换控件，纳入契约。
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
  handler: string
  pressed: string
  stateKey: 'active' | 'hit'
}

const CASES: ChipCase[] = [
  { name: 'rank 榜单切换', file: 'subPackages/extra/pages/rank/rank.vue', cls: 'class="tab r3-chip"', handler: 'switchTab(t.key)', pressed: 'curType === t.key', stateKey: 'active' },
  { name: 'bag 页签', file: 'pages/bag/bag.vue', cls: 'class="chip r3-chip tap"', handler: 'bagTab = t.key', pressed: 'bagTab === t.key', stateKey: 'active' },
  { name: 'enemies 类别筛选', file: 'subPackages/extra/pages/enemies/enemies.vue', cls: 'class="chip r3-chip tap"', handler: 'categoryFilter = c.key', pressed: 'categoryFilter === c.key', stateKey: 'active' },
  { name: 'enemies 元素克制行', file: 'subPackages/extra/pages/enemies/enemies.vue', cls: 'class="chip tap"', handler: 'counterElement = el', pressed: 'counterElement === el', stateKey: 'hit' },
  { name: 'equipment 全部', file: 'pages/equipment/equipment.vue', cls: 'class="r3-chip"', handler: "r3Slot = ''", pressed: "r3Slot === ''", stateKey: 'active' },
  { name: 'equipment 部位', file: 'pages/equipment/equipment.vue', cls: 'class="r3-chip"', handler: 'r3Slot = b.slot', pressed: 'r3Slot === b.slot', stateKey: 'active' },
  { name: 'reactions 全部', file: 'pages/reactions/reactions.vue', cls: 'class="r3-chip"', handler: "r3Element = ''", pressed: "r3Element === ''", stateKey: 'active' },
  { name: 'reactions 元素', file: 'pages/reactions/reactions.vue', cls: 'class="r3-chip"', handler: 'r3Element = el', pressed: 'r3Element === el', stateKey: 'active' },
  { name: 'shop 全部', file: 'subPackages/extra/pages/shop/shop.vue', cls: 'class="r3-chip"', handler: "r3Group = ''", pressed: "r3Group === ''", stateKey: 'active' },
  { name: 'shop 分组', file: 'subPackages/extra/pages/shop/shop.vue', cls: 'class="r3-chip"', handler: 'r3Group = g.key', pressed: 'r3Group === g.key', stateKey: 'active' },
  { name: 'skills 全部', file: 'subPackages/extra/pages/skills/skills.vue', cls: 'class="r3-chip"', handler: "r3Element = ''", pressed: "r3Element === ''", stateKey: 'active' },
  { name: 'skills 元素', file: 'subPackages/extra/pages/skills/skills.vue', cls: 'class="r3-chip"', handler: 'r3Element = el', pressed: 'r3Element === el', stateKey: 'active' },
  { name: 'skins 全部', file: 'subPackages/extra/pages/skins/skins.vue', cls: 'class="r3-chip"', handler: "keyword = ''", pressed: '!keyword', stateKey: 'active' },
  { name: 'skins 稀有度', file: 'subPackages/extra/pages/skins/skins.vue', cls: 'class="r3-chip"', handler: 'keyword = rarityLabel(r)', pressed: 'keyword === rarityLabel(r)', stateKey: 'active' },
  { name: 'battles 结果筛选', file: 'pages/battles/battles.vue', cls: 'class="filter-chip r3-chip"', handler: 'filter = f.key', pressed: 'filter === f.key', stateKey: 'active' },
  { name: 'mastery 流派页签', file: 'subPackages/extra/pages/mastery/mastery.vue', cls: 'class="tab-chip"', handler: 'curFamily = f.family', pressed: 'curFamily === f.family', stateKey: 'active' }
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

describe('R120 筛选/切换 chip 键盘可达性契约', () => {
  // ===== 16 缺口 it（RED 必失败）：四件套齐全 =====
  for (const c of CASES) {
    it('缺口 ' + c.name + ' 须 role+tabindex+keydown.enter+aria-pressed 四件套', () => {
      const block = chipBlock(SRC[c.file], c.cls, c.handler)
      expect(block, c.file + ' 须能按 class+handler 双锚点定位 chip 开标签').not.toBe('')
      expect(block, c.name + ' 须 role="button"').toContain('role="button"')
      expect(block, c.name + ' 须 tabindex="0"').toContain('tabindex="0"')
      expect(block, c.name + ' 须 @keydown.enter 复用同 handler').toContain('@keydown.enter="' + c.handler + '"')
      expect(block, c.name + ' 须 :aria-pressed 同 active 表达式').toContain(':aria-pressed="' + c.pressed + '"')
    })
  }

  // ===== 7 不变量 it（RED 全通过）=====
  it('不变量1：R81 容器 r3-filter aria-label 保留', () => {
    const containers = [
      { f: 'subPackages/extra/pages/skills/skills.vue', a: 'class="r3-filter" aria-label="按元素筛选技能"' },
      { f: 'pages/equipment/equipment.vue', a: 'class="r3-filter" aria-label="按部位筛选装备"' },
      { f: 'pages/reactions/reactions.vue', a: 'class="r3-filter" aria-label="按元素筛选反应"' },
      { f: 'subPackages/extra/pages/shop/shop.vue', a: 'class="r3-filter" aria-label="商品分类筛选"' }
    ]
    for (const c of containers) expect(SRC[c.f], c.f + ' 容器 aria-label 须保留').toContain(c.a)
  })

  it('不变量2：令牌三锚点未漂移', () => {
    const t = read('styles/tokens.css')
    expect(t).toMatch(new RegExp('--lyp-token-version' + BS + 's*:' + BS + 's*lyp-tokens-v1'))
    expect(t).toMatch(new RegExp('--lyp-r3-version' + BS + 's*:' + BS + 's*lyp-tokens-v3-r3'))
    expect(t).toMatch(new RegExp('--lyp-r6-version' + BS + 's*:' + BS + 's*lyp-tokens-r6'))
  })

  it('不变量3：10 页业务与令牌零 --r120-', () => {
    for (const f of Object.keys(SRC)) expect(SRC[f], f + ' 零 --r120-').not.toContain('--r120-')
    expect(read('styles/tokens.css')).not.toContain('--r120-')
  })

  it('不变量4：chip 选中态表达式未改（与 aria-pressed 同值锚点）', () => {
    for (const c of CASES) {
      const block = chipBlock(SRC[c.file], c.cls, c.handler)
      expect(block, c.name + ' 须保留 ' + c.stateKey + ' 状态类锚点').toContain(c.stateKey + ': ' + c.pressed)
      expect(block, c.name + ' 不得用静态 aria-pressed="true"').not.toContain('aria-pressed="true"')
      expect(block, c.name + ' 不得用静态 aria-pressed="false"').not.toContain('aria-pressed="false"')
    }
  })

  it('不变量5：R111 --accent-ink 与活动态消费点未动', () => {
    const t = read('styles/tokens.css')
    expect(t).toMatch(new RegExp('--accent-ink' + BS + 's*:' + BS + 's*#ff8659' + BS + 's*;', 'i'))
    const common = read('styles/common.css')
    const i = common.indexOf('.r3-filter .r3-chip.active')
    expect(i, 'common.css 须含 .r3-filter .r3-chip.active').toBeGreaterThanOrEqual(0)
    const open = common.indexOf('{', i)
    const close = common.indexOf('}', open)
    expect(common.slice(open, close), '活动态文字仍用 var(--accent-ink)').toContain('var(--accent-ink)')
  })

  it('不变量6：R81/R99/R110/R111 既有契约仍在', () => {
    for (const p of [
      'styles/r81SkillCollectionProgress.contract.test.ts',
      'styles/r99LinkKeyboard.contract.test.ts',
      'styles/r110ClearSearchKeyboard.contract.test.ts',
      'styles/r111AccentInkToken.contract.test.ts'
    ]) expect(read(p).length, p + ' 须存在且非空').toBeGreaterThan(100)
  })

  it('不变量7：16 组原 @click 与 class 原样保留', () => {
    for (const c of CASES) {
      const block = chipBlock(SRC[c.file], c.cls, c.handler)
      expect(block, c.name + ' 原 @click 须保留').toContain('@click="' + c.handler + '"')
      expect(block, c.name + ' 原 class 须保留').toContain(c.cls)
    }
  })
})