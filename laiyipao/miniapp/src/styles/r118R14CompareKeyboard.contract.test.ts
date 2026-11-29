// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R118 R14 对比弹层键盘闭环契约（test-first RED）。
 * 真实 fs.readFileSync 读 battles/reactions 两页 / tokens.css / R112 契约 / battle.vue / skills.vue / equipment.vue，禁止内嵌实现副本。
 * 12 缺口（两页各 6）：mask dialog+ref+esc+tab、两 setup ref、open 触发源+nextTick+focus、
 *   close 焦点归还、内联关闭统一、trapR14CompareTab。
 * 6 不变量：两步确认、失败保留原配置+请重试、令牌+零--r118-、R112/R73/R103 不动、v-if/@click.stop、CTA 标识。
 * 焦点边界（队长裁定）：CTA 为 UNI-TEXT，H5 focus() 不生效，移入优先 focus 弹层根 view(UNI-VIEW)；
 *   归还目标 CTA 若落 BODY，按 R103 先例由契约静态守源码，QA 如实披露不冒充真浏览器 PASS。
 *   dialog 语义/ESC 关闭/Tab 陷阱属 DOM 层，必须真浏览器坐实。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const srcRoot = join(__dirname, '..')
const readSrc = (p: string) => readFileSync(join(srcRoot, p), 'utf-8')
const BS = String.fromCharCode(92)
const hasRef = (s: string, n: string) => new RegExp(n + BS + 's*=' + BS + 's*ref').test(s)

/** 按唯一 class 锚点定位开标签（从 <tag 到 >），不依赖行号。 */
function tagBefore(src: string, needle: string, tag: string) {
  const k = src.indexOf(needle)
  if (k < 0) return ''
  const start = src.lastIndexOf('<' + tag, k)
  if (start < 0 || start > k) return ''
  const end = src.indexOf('>', k)
  return end < 0 ? src.slice(start) : src.slice(start, end + 1)
}
/** 括号配对取函数体（含大括号），不依赖行号。 */
function blockAfter(text: string, keyword: string) {
  const k = text.indexOf(keyword)
  if (k < 0) return ''
  const open = text.indexOf('{', k)
  if (open < 0) return ''
  let depth = 0
  for (let i = open; i < text.length; i++) {
    const ch = text[i]
    if (ch === '{') depth++
    else if (ch === '}') { depth--; if (depth === 0) return text.slice(open, i + 1) }
  }
  return ''
}

const PAGES = [
  { name: 'battles', source: 'battle' },
  { name: 'reactions', source: 'reactions' }
]

describe('R118 R14 对比弹层键盘闭环契约', () => {
  const tokens = readSrc('styles/tokens.css')
  const r112 = readSrc('styles/r112R7CompareKeyboard.contract.test.ts')
  const battle = readSrc('pages/battle/battle.vue')

  for (const pg of PAGES) {
    const src = readSrc('pages/' + pg.name + '/' + pg.name + '.vue')
    const tpl = src.slice(0, src.lastIndexOf('</template>'))
    const mask = () => tagBefore(tpl, 'class="r7-compare-mask"', 'view')
    const openBody = () => blockAfter(src, 'function r14OpenCompare')
    const closeBody = () => blockAfter(src, 'function closeR14Compare')
    const trapBody = () => blockAfter(src, 'function trapR14CompareTab')

    it(pg.name + ' G1 mask 补 dialog 语义 + ref + ESC/Tab 守卫', () => {
      const tag = mask()
      expect(tag, '须定位 r7-compare-mask 开标签').not.toBe('')
      expect(tag, '须有 role=dialog').toContain('role="dialog"')
      expect(tag, '须有 aria-modal=true').toContain('aria-modal="true"')
      expect(tag, '须有 aria-label 当前 vs 推荐·确认替换').toContain('aria-label="当前 vs 推荐·确认替换"')
      expect(tag, '须有 ref=r14CompareRef').toContain('ref="r14CompareRef"')
      expect(tag, '须有 ESC 关闭').toContain('@keydown.esc="closeR14Compare"')
      expect(tag, '须有 Tab 陷阱').toContain('@keydown.tab="trapR14CompareTab"')
      expect(tag, '遮罩 @click 须改调 closeR14Compare').toContain('@click="closeR14Compare"')
    })

    it(pg.name + ' G2 setup 增 r14CompareRef/r14TriggerEl 两 ref', () => {
      for (const n of ['r14CompareRef', 'r14TriggerEl']) {
        expect(hasRef(src, n), n + ' 须以 ref(null) 声明').toBe(true)
      }
    })

    it(pg.name + ' G3 open 记录触发源 + nextTick 移入焦点到弹层根 view', () => {
      const body = openBody()
      expect(body, 'r14OpenCompare 必须存在').not.toBe('')
      expect(body, '须记录 document.activeElement 触发源').toContain('document.activeElement')
      expect(body, '须存入 r14TriggerEl').toContain('r14TriggerEl.value')
      expect(body, '须用 nextTick').toContain('nextTick')
      expect(body, '焦点目标须为 r14CompareRef.value').toContain('r14CompareRef.value')
      expect(body, '须调用 focus').toContain('focus(')
    })

    it(pg.name + ' G4 新增 closeR14Compare 关弹层后 focus 归还触发源', () => {
      const body = closeBody()
      expect(body, 'closeR14Compare 必须存在').not.toBe('')
      expect(body, '须关闭弹层').toContain('r14CompareOpen.value = false')
      expect(body, '须从 r14TriggerEl 取回触发源').toContain('r14TriggerEl.value')
      expect(body, '须 focus 归还').toContain('focus(')
    })

    it(pg.name + ' G5 三处内联关闭统一改调 closeR14Compare', () => {
      expect(tpl.split('r14CompareOpen = false').length - 1, '模板不得残留内联关闭').toBe(0)
      expect(tpl.split('closeR14Compare').length - 1, '遮罩/取消/完成至少 3 处引用 closeR14Compare').toBeGreaterThanOrEqual(3)
    })

    it(pg.name + ' G6 新增 trapR14CompareTab 复刻 R112/R103 首尾循环', () => {
      const body = trapBody()
      expect(body, 'trapR14CompareTab 必须存在').not.toBe('')
      expect(body, '须以 r14CompareRef.value 取根节点').toContain('r14CompareRef.value')
      expect(body, '须查询可聚焦节点').toContain('querySelectorAll')
      expect(body, '须含 tabindex 选择器').toContain('[tabindex="0"]')
      expect(body, '须含 role=button 选择器').toContain('[role="button"]')
    })
  }

  it('I1 不变量：两步确认（open 只预览、confirm 才写入）', () => {
    for (const pg of PAGES) {
      const src = readSrc('pages/' + pg.name + '/' + pg.name + '.vue')
      const open = blockAfter(src, 'function r14OpenCompare')
      const confirm = blockAfter(src, 'function r14ConfirmApply')
      expect(open, pg.name + ' open 须设 r14CompareOpen=true').toContain('r14CompareOpen.value = true')
      expect(open, pg.name + ' open 不得写入').not.toContain('applyAdviceAction')
      expect(confirm, pg.name + ' confirm 须写入').toContain('applyAdviceAction')
    }
  })

  it('I2 不变量：写入失败保留原配置 + 请重试', () => {
    for (const pg of PAGES) {
      const src = readSrc('pages/' + pg.name + '/' + pg.name + '.vue')
      const confirm = blockAfter(src, 'function r14ConfirmApply')
      expect(confirm).toContain('r14Applying.value = true')
      expect(confirm).toContain('r14ApplyError.value')
      expect(confirm, pg.name + ' 须有请重试').toContain('重试')
      expect(confirm, pg.name + ' 须声明原配置未改动').toContain('未改动')
    }
  })

  it('I3 不变量：令牌三锚点 + 零 --r118-', () => {
    expect(tokens).toContain('--lyp-token-version: lyp-tokens-v1')
    expect(tokens).toContain('--lyp-r3-version: lyp-tokens-v3-r3')
    expect(tokens).toContain('--lyp-r6-version: lyp-tokens-r6')
    for (const pg of PAGES) {
      const src = readSrc('pages/' + pg.name + '/' + pg.name + '.vue')
      expect(src + tokens, '业务源码不得新增 --r118-').not.toContain('--r118-')
    }
  })

  it('I4 不变量：R112 正面范式 / R73 图例 / R103 时间线闭环不动', () => {
    expect(r112, 'R112 契约须保留 R7 语义断言').toContain('@keydown.tab="trapR7CompareTab"')
    for (const name of ['skills', 'equipment']) {
      const src = readSrc('pages/' + name + '/' + name + '.vue')
      const tag = tagBefore(src, 'class="r7-compare-mask"', 'view')
      expect(tag, name + ' 正面范式 mask 须保留').toContain('role="dialog"')
      expect(tag, name + ' 正面范式 mask 须保留 aria-modal').toContain('aria-modal="true"')
    }
    const legend = tagBefore(battle, 'class="legend-overlay"', 'view')
    expect(legend).not.toBe('')
    expect(legend).toContain('role="dialog"')
    expect(legend).toContain('@keydown.tab="trapLegendTab"')
    const timeline = tagBefore(battle, 'class="r29-timeline-overlay"', 'view')
    expect(timeline).not.toBe('')
    expect(timeline).toContain('role="dialog"')
    expect(timeline).toContain('@keydown.esc="closeReactionTimeline"')
    expect(timeline).toContain('@keydown.tab="trapTimelineTab"')
    expect(blockAfter(battle, 'function trapLegendTab'), 'trapLegendTab 须保留').not.toBe('')
    expect(blockAfter(battle, 'function trapTimelineTab'), 'trapTimelineTab 须保留').not.toBe('')
  })

  it('I5 不变量：mask v-if 与内层 @click.stop 保留', () => {
    for (const pg of PAGES) {
      const src = readSrc('pages/' + pg.name + '/' + pg.name + '.vue')
      expect(tagBefore(src, 'class="r7-compare-mask"', 'view'), pg.name + ' mask v-if 须保留').toContain('v-if="r14CompareOpen"')
      expect(src, pg.name + ' 内层 @click.stop 须保留').toContain('@click.stop')
    }
  })

  it('I6 不变量：CTA 与数据源标识保留', () => {
    for (const pg of PAGES) {
      const src = readSrc('pages/' + pg.name + '/' + pg.name + '.vue')
      expect(src, pg.name + ' CTA id 须保留').toContain('id="r14-advice-action-btn"')
      expect(src, pg.name + ' source 标识须保留').toContain('data-r14-source="' + pg.source + '"')
      expect(src, pg.name + ' 数据端点须保留').toContain('fetchAdviceAction')
    }
  })
})