// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 视觉 polish（t448）的契约。
 *
 * 三条判据：
 *  1. 三页**真的用了**新类（结构性断言，不是只改 CSS 没人用）；
 *  2. 共享样式只引用 tokens.css 的令牌，页面不写魔法颜色；
 *  3. 每个动效类都在 `prefers-reduced-motion: reduce` 块里被关断。
 *
 * 截图无法生成（无浏览器），所以用源码/类名断言代替视觉快照。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const dir = dirname(fileURLToPath(import.meta.url))
const read = (rel: string) => readFileSync(join(dir, rel), 'utf8')
const tokens = read('tokens.css')
const common = read('common.css')
const pages = {
  index: read('../pages/index/index.vue'),
  stage: read('../pages/stage/stage.vue'),
  battle: read('../pages/battle/battle.vue'),
}

// 第二期（t456）：剩余高频页复用同一套 .polish-*，不另造体系。
const phaseTwo = {
  shop: read('../subPackages/extra/pages/shop/shop.vue'),
  rank: read('../subPackages/extra/pages/rank/rank.vue'),
  bag: read('../pages/bag/bag.vue'),
  me: read('../pages/me/me.vue'),
}

/** 取出所有 reduced-motion 媒体块的内容（括号配对，不按正则偷懒）。 */
function reducedMotionBlocks(css: string): string[] {
  const blocks: string[] = []
  const marker = '@media (prefers-reduced-motion: reduce)'
  let from = 0
  for (;;) {
    const at = css.indexOf(marker, from)
    if (at < 0) return blocks
    const open = css.indexOf('{', at)
    let depth = 0
    for (let i = open; i < css.length; i++) {
      if (css[i] === '{') depth++
      else if (css[i] === '}') {
        depth--
        if (depth === 0) {
          blocks.push(css.slice(open + 1, i))
          from = i + 1
          break
        }
      }
    }
  }
}
const reduced = reducedMotionBlocks(common).join('\n')

describe('t448 视觉 polish：共享令牌', () => {
  it('polish 令牌都在 tokens.css 里', () => {
    for (const name of [
      '--polish-sheen',
      '--polish-glow',
      '--polish-glow-gold',
      '--polish-hatch',
      '--polish-sheen-duration',
    ]) {
      expect(tokens, name).toContain(name + ':')
    }
  })

  it('共享样式只引用令牌，不写死颜色', () => {
    const section = common.slice(common.indexOf('.polish-surface'))
    for (const cls of ['.polish-lift', '.polish-sheen::after', '.polish-locked::before']) {
      const at = section.indexOf(cls)
      expect(at, cls).toBeGreaterThanOrEqual(0)
      const rule = section.slice(at, section.indexOf('}', at) + 1)
      expect(rule, cls).toMatch(/var\(--/)
    }
  })
})

describe('t448 视觉 polish：三页结构性使用', () => {
  it('首页 hero 有光泽层与按压反馈，且保留原类名', () => {
    expect(pages.index).toMatch(/class="action-card card-hero tap[^"]*polish-sheen/)
    expect(pages.index).toMatch(/class="action-card card-hero tap[^"]*polish-press/)
  })

  it('关卡选择：关卡格有按压，锁定/首领有各自视觉态', () => {
    expect(pages.stage).toContain('level-cell polish-surface polish-press')
    expect(pages.stage).toContain("'polish-locked': lv.id > store.unlockedLevel")
    expect(pages.stage).toContain("'polish-lift-gold': lv.is_boss")
    expect(pages.stage).toContain('stars polish-star')
  })

  it('结算面板有入场动画与表面层', () => {
    expect(pages.battle).toContain('class="sheet polish-surface polish-rise"')
    expect(pages.battle).toContain('stars-big polish-star')
  })
})

describe('t448 视觉 polish：reducedMotion 关断', () => {
  for (const cls of ['.polish-sheen', '.polish-rise', '.polish-press']) {
    it(`${cls} 在 reduced-motion 块里被关断`, () => {
      expect(reduced, cls).toContain(cls)
      const at = reduced.indexOf(cls)
      const rule = reduced.slice(at, reduced.indexOf('}', at) + 1)
      expect(rule).toMatch(/animation:\s*none/)
      expect(rule).toMatch(/transition:\s*none/)
    })
  }
})

describe('t456 视觉 polish 第二期：高频页复用同一体系', () => {
  for (const [name, source] of Object.entries(phaseTwo)) {
    it(`${name}：KPI 头有表面 + 抬升 + 入场`, () => {
      expect(source, name).toMatch(/class="r3-kpi[^"]*polish-surface/)
      expect(source, name).toMatch(/class="r3-kpi[^"]*polish-lift/)
      expect(source, name).toMatch(/class="r3-kpi[^"]*polish-rise/)
    })

    it(`${name}：AI 卡复用同一套`, () => {
      expect(source, name).toMatch(/class="r3-ai[^"]*polish-surface/)
      expect(source, name).toMatch(/class="r3-ai[^"]*polish-rise/)
    })
  }

  it('排行榜奖牌用星标高光、商城可点行有按压反馈', () => {
    expect(phaseTwo.rank).toContain('class="medal polish-star"')
    expect(phaseTwo.shop).toContain('class="shop-row list-row polish-press"')
  })
})
