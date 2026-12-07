// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R65.processWorkTabA11y.contract.test.ts: 钉住 ProcessWork.vue 三 tab item-card li 的键盘可达，
// 并钉住内层 @click.stop button 的 keydown.stop 隔离（防 Enter/Space 冒泡到 li 双触发，R527 教训）。
// 行为级活断言：按行定位 li / 内层 button，逐字比对 @keydown 与 @click handler，
// 任一处缺属性/错 handler/漏 stop 即转红（R41-F1/R43-F1 反空洞）。
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(fileURLToPath(new URL('./ProcessWork.vue', import.meta.url)), 'utf8')
const LINES = SRC.split('\n')
const sha = (s: string) => createHash('sha256').update(s, 'utf8').digest('hex')

// 与 R61 同文件 HEAD==WT 分段 SHA（R61 之后本文件仅本轮 template 变更，script/style 零改）
const HEAD_SCRIPT_SHA = '6bec452cee4affd3fd348b8e90ab8f3a84f38e0341e6e97a2d125539b51ab4f7'
const STYLE_SHA = '0a48fa053a0c59a4b8dadb0de5565394831c686a897e22ceca0defcfbbdafe13'

function attr(line: string, name: string): string | null {
  const key = name + '="'
  const i = line.indexOf(key)
  if (i < 0) return null
  const j = line.indexOf('"', i + key.length)
  return j < 0 ? null : line.slice(i + key.length, j)
}

/** 三处 tab item-card li（行文本相同，靠出现 3 次 + class 锚点定位，不依赖唯一行号）。 */
function itemCards(): string[] {
  const hits = LINES.filter((l) => l.includes('class="item-card item-body modern-card"') && l.includes('@click="openWork(item)"'))
  expect(hits.length, '三 tab item-card li 应恰好 3 行，实际 ' + hits.length).toBe(3)
  return hits
}

/** 三处内层 @click.stop button（办理 / 查看 ×2）。 */
function innerButtons(): string[] {
  const hits = LINES.filter((l) => l.includes('@click.stop="openWork(item)"'))
  expect(hits.length, '内层 @click.stop button 应恰好 3 行，实际 ' + hits.length).toBe(3)
  return hits
}

describe('R65 ProcessWork 三 tab item-card li 键盘可达 + 内层 button 防双触发', () => {
  it('① 三处 li 补 role=button + tabindex=0 + 动态 aria-label（含 displayTitle(item)）', () => {
    for (const line of itemCards()) {
      expect(line, 'li 缺 role="button"').toContain('role="button"')
      expect(line, 'li 缺 tabindex="0"').toContain('tabindex="0"')
      const label = attr(line, ':aria-label')
      expect(label, 'li 缺动态 aria-label').not.toBeNull()
      expect(label, 'aria-label 应含 displayTitle(item)').toContain('displayTitle(item)')
    }
  })

  it('② 三处 li @keydown.enter.prevent handler 逐字 == 同行 @click', () => {
    for (const line of itemCards()) {
      const click = attr(line, '@click')
      const enter = attr(line, '@keydown.enter.prevent')
      expect(click, 'li 缺 @click').not.toBeNull()
      expect(enter, 'li 缺 @keydown.enter.prevent').not.toBeNull()
      expect(enter, 'enter handler 应与 @click 逐字一致').toBe(click)
    }
  })

  it('③ 三处 li @keydown.space.prevent handler 逐字 == 同行 @click', () => {
    for (const line of itemCards()) {
      const click = attr(line, '@click')
      const space = attr(line, '@keydown.space.prevent')
      expect(click, 'li 缺 @click').not.toBeNull()
      expect(space, 'li 缺 @keydown.space.prevent').not.toBeNull()
      expect(space, 'space handler 应与 @click 逐字一致').toBe(click)
    }
  })

  it('④ 三处内层 button @click.stop 原样保留 + keydown.stop 隔离防双触发', () => {
    for (const line of innerButtons()) {
      expect(line, '内层 @click.stop 原 handler 应逐字保留').toContain('@click.stop="openWork(item)"')
      expect(line, '内层 button 缺 @keydown.enter.stop（防冒泡双触发）').toContain('@keydown.enter.stop')
      expect(line, '内层 button 缺 @keydown.space.stop（防冒泡双触发）').toContain('@keydown.space.stop')
    }
  })

  it('⑤ 键盘可达范围精确：三 li + 内层三 button；R61 详情 li/:131/submit 未误改', () => {
    const kbdCards = LINES.filter((l) => l.includes('class="item-card item-body modern-card"') && l.includes('@keydown.enter.prevent') && l.includes('role="button"'))
    expect(kbdCards.length, '键盘可达 item-card 应恰好 3').toBe(3)
    const r61 = LINES.filter((l) => l.includes('class="clickable"') && l.includes('@keydown.enter.prevent') && l.includes('role="button"'))
    expect(r61.length, 'R61 两处详情 li 应保持恰 2').toBe(2)
    const rec = LINES.filter((l) => l.includes('v-for="rec in records"'))
    expect(rec.length).toBe(1)
    expect(rec[0], '流转记录 li 不应有 @click').not.toContain('@click')
    expect(rec[0], '流转记录 li 不应补 role').not.toContain('role="button"')
    const submit = LINES.filter((l) => l.includes('type="submit"'))
    expect(submit.length, 'submit 原生 button 应保留').toBeGreaterThanOrEqual(1)
  })

  it('⑥ script/style SHA256 HEAD==WT 逐字零改 + openWork GET 幂等锚点', () => {
    const a = SRC.indexOf('<template>')
    const b = SRC.indexOf('</template>') + '</template>'.length
    const c = SRC.indexOf('<style scoped>')
    expect(sha(SRC.slice(0, a) + SRC.slice(b, c)), 'script/head 段被改').toBe(HEAD_SCRIPT_SHA)
    expect(sha(SRC.slice(c)), 'style 段被改').toBe(STYLE_SHA)
    expect(SRC, 'openWork 只读 GET 锚点零改').toContain('/api/processplatform/assemble/surface/data/work/${id}')
  })
})
