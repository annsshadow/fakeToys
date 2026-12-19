// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R121 result-count 结果数实时播报语义契约（test-first RED）。
 * 真实 fs.readFileSync 读 7 页 vue + common.css + admin 9 视图 + 3 个既有契约，禁止内嵌实现副本。
 * 缺口：7 处 .result-count 开标签缺 aria-live="polite" 与 role="status"。
 * 定位按 class="result-count" 锚点取所在开标签，不依赖行号。
 * 队长裁定：两属性都补（aria-live 为权威逐字要求，role=status 对齐 admin 正面范式）。
 * 纯展示层，不碰 engine/replay/hash/score/settle/loot/tokens/后端。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const srcRoot = join(__dirname, '..')
const repoRoot = join(srcRoot, '..', '..', '..')
const read = (p: string): string => readFileSync(join(srcRoot, p), 'utf8')
const readRepo = (p: string): string => readFileSync(join(repoRoot, p), 'utf8')
const BS = String.fromCharCode(92)
const rx = (parts: string[]): RegExp => new RegExp(parts.join(''), 'i')

type PageCase = { name: string; file: string }

const CASES: PageCase[] = [
  { name: '公告页', file: 'subPackages/extra/pages/announcements/announcements.vue' },
  { name: '敌人图鉴', file: 'subPackages/extra/pages/enemies/enemies.vue' },
  { name: '装备图鉴', file: 'pages/equipment/equipment.vue' },
  { name: '宝石图鉴', file: 'subPackages/extra/pages/gems/gems.vue' },
  { name: '反应图鉴', file: 'pages/reactions/reactions.vue' },
  { name: '技能图鉴', file: 'subPackages/extra/pages/skills/skills.vue' },
  { name: '皮肤图鉴', file: 'subPackages/extra/pages/skins/skins.vue' },
]

const ADMIN: string[] = [
  'BattlesView.vue', 'ContentView.vue', 'DefensesView.vue',
  'EconomyView.vue', 'EquipmentView.vue', 'LevelsView.vue',
  'RecomputesView.vue', 'SkillsView.vue', 'UsersView.vue',
]

const ANCHOR = 'class="result-count"'
const LIVE = 'aria-live="polite"'
const STATUS = 'role="status"'

function tpl(s: string): string {
  const end = s.lastIndexOf('</template>')
  return end > 0 ? s.slice(0, end) : s
}

function tagAt(s: string, anchor: string): string {
  const t = tpl(s)
  const i = t.indexOf(anchor)
  if (i < 0) return ''
  const start = t.lastIndexOf('<', i)
  const end = t.indexOf('>', i)
  if (start < 0 || end < 0 || end < i) return ''
  return t.slice(start, end + 1)
}

describe('R121 七页结果数实时播报语义', () => {
  for (const c of CASES) {
    it('缺口：' + c.name + ' result-count 开标签补 aria-live=polite + role=status', () => {
      const s = read(c.file)
      const tag = tagAt(s, ANCHOR)
      expect(tag, c.file + ' 须含 result-count 开标签').not.toBe('')
      expect(tag, c.file + ' 须含 aria-live polite').toContain(LIVE)
      expect(tag, c.file + ' 须含 role status').toContain(STATUS)
    })
  }

  it('不变量：admin 九视图 result-count 保留 aria-live=polite', () => {
    const bad: string[] = []
    for (const name of ADMIN) {
      const s = readRepo('laiyipao/admin/src/views/' + name)
      const tag = tagAt(s, 'result-count')
      if (tag.indexOf(LIVE) < 0) bad.push(name)
    }
    expect(bad, 'admin 视图不得被本轮改动').toEqual([])
  })

  it('不变量：common.css .result-count 两处样式锚点不动', () => {
    const css = read('styles/common.css')
    expect(css).toMatch(rx([BS + '.result-count', BS + 's*', BS + '{', '[', '^', '}', ']*', 'font-size', BS + 's*', ':', BS + 's*', 'var', BS + '(', '--fs-xs', BS + ')']))
    expect(css).toContain('letter-spacing: 0.5rpx')
    const blocks = css.match(new RegExp(BS + '.result-count' + BS + 's*' + BS + '{', 'g')) || []
    expect(blocks.length).toBe(2)
  })

  it('不变量：R61/R101/R104 既有 aria-live 断言保留', () => {
    expect(read('styles/r61FormA11y.contract.test.ts')).toContain(LIVE)
    expect(read('styles/r101SemanticA11y.contract.test.ts')).toContain(LIVE)
    expect(read('styles/r104LoadingA11y.contract.test.ts')).toContain(LIVE)
  })

  it('不变量：七页业务 vue 零 --r121- 令牌', () => {
    const bad = CASES.filter((c: PageCase) => read(c.file).indexOf('--r121-') >= 0).map((c: PageCase) => c.file)
    expect(bad, '业务代码不得引入轮次令牌').toEqual([])
  })

  it('不变量：七页 result-count 文本节点与原有 class 保留', () => {
    for (const c of CASES) {
      const s = tpl(read(c.file))
      expect(s.indexOf(ANCHOR) >= 0, c.file + ' 须保留 result-count').toBe(true)
      expect(s.indexOf('共 ') >= 0, c.file + ' 须保留结果数文案').toBe(true)
    }
  })
})
