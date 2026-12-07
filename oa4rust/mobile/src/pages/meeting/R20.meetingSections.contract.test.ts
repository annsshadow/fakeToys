// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t78 / R20 行为级契约：meeting.vue 从平铺重组为
 * 「会议筛选（三页签+四态）→会议卡片列表（卡片+footer加载更多）→签到码弹窗」三分区。
 * 锚点切片 + 分区内真消费事件 + script 关键逻辑逐字 + 守卫锚点。
 * 删分区 / 交互旁路 / 分区乱序 / script 篡改即变红（R6-F1 / R11-F1）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const P = readFileSync(resolve(import.meta.dirname, './meeting.vue'), 'utf8')
const A_OPEN = `<view class="filter-section" role="region" aria-label="会议筛选">`
const B_OPEN = `<view class="list-section" role="region" aria-label="会议卡片列表">`
const C_OPEN = `<view v-if="codeText" class="code-section" role="region" aria-label="签到码弹窗">`

const script = P.slice(0, P.indexOf('<template>'))

function between(start: string, end: string): string {
  const a = P.indexOf(start)
  if (a < 0) return ''
  const b = P.indexOf(end, a + start.length)
  if (b < 0) return ''
  return P.slice(a, b)
}

describe('t78 R20 会议页三分区契约', () => {
  it('三分区 role=region+aria-label 锚点存在且顺序 筛选→列表→签到码', () => {
    expect(P, '会议筛选分区').toContain(A_OPEN)
    expect(P, '会议卡片列表分区').toContain(B_OPEN)
    expect(P, '签到码弹窗分区').toContain(C_OPEN)
    expect(P.indexOf(A_OPEN)).toBeLessThan(P.indexOf(B_OPEN))
    expect(P.indexOf(B_OPEN)).toBeLessThan(P.indexOf(C_OPEN))
    expect(P.indexOf(C_OPEN)).toBeLessThan(P.indexOf('</template>'))
  })

  it('筛选区三页签 switchTab + 四态 + 重试/换页签真消费', () => {
    const filter = between(A_OPEN, B_OPEN)
    expect(filter.length, '筛选区锚点切片').toBeGreaterThan(0)
    expect(filter).toContain(`<view class="tabs ai-brand-fill">`)
    expect(filter).toContain(`v-for="t in TABS"`)
    expect(filter).toContain(`@tap="switchTab(t.key)"`)
    expect(filter).toContain(`listView === 'loading'`)
    expect(filter).toContain(`listView === 'error'`)
    expect(filter).toContain(`listView === 'empty'`)
    expect(filter).toContain(`{{ loadError }}`)
    expect(filter).toContain(`{{ emptyText }}`)
    expect(filter).toContain(`@tap="load()"`)
    expect(filter).toContain(`@tap="switchTab(tab === 'mine' ? 'wait' : 'mine')"`)
  })

  it('卡片列表区 v-for rows + 六 handler + footer 加载更多真消费', () => {
    const list = between(B_OPEN, C_OPEN)
    expect(list.length, '列表区锚点切片').toBeGreaterThan(0)
    expect(list).toContain(`v-for="m in rows"`)
    for (const handler of ['accept(m)', 'reject(m)', 'allow(m)', 'deny(m)', 'checkin(m)', 'showCode(m)']) {
      expect(list, '卡片 handler: ' + handler).toContain(`@tap="${handler}"`)
    }
    expect(list).toContain(`{{ titleOf(m) }}`)
    expect(list).toContain(`{{ statusText(m) }}`)
    expect(list).toContain(`{{ fmtRange(m) }}`)
    expect(list).toContain(`@tap="loadMore"`)
    expect(list).not.toMatch(/(parts\[0\]|parts\[1\]|\.split\(' · '\))/)
  })

  it('签到码弹窗区 code-mask + codeText 真渲染并可关闭', () => {
    const code = P.slice(P.indexOf(C_OPEN), P.indexOf('</template>'))
    expect(code.length, '签到码区锚点切片').toBeGreaterThan(0)
    expect(code).toContain(`class="code-mask"`)
    expect(code).toContain(`class="code-dialog"`)
    expect(code).toContain(`{{ codeText }}`)
    expect(code).toContain(`@tap="codeText = ''"`)
  })

  it('script 关键逻辑逐字保留（零改）', () => {
    const anchors = [
      `type TabKey = 'wait' | 'confirm' | 'mine'`, `const TABS`, `const listGate = createLatestGate()`,
      `async function load(previousRows: MeetingRow[] = rows.value): Promise<void>`,
      `async function loadMore(): Promise<void>`, `function switchTab(key: TabKey): void`,
      `if (tab.value === key) return`, `async function act(`,
      `const typeOk = resp?.type === 'success'`, `if (typeOk && flag === true)`,
      `meetingApi.invitedWait()`, `meetingApi.waitConfirm()`, `meetingApi.applied(1, MEETING_PAGE_SIZE)`,
      `const accept = (m: MeetingRow)`, `const checkin = (m: MeetingRow)`,
      `async function showCode(m: MeetingRow)`, `codeText.value`,
    ]
    for (const a of anchors) expect(script, 'script 锚点: ' + a).toContain(a)
  })

  it('守卫锚点保留：品牌/令牌/骨架/a11y/无hex', () => {
    expect(P).toContain(`class="page ai-surface-gradient"`)
    expect(P).toContain(`<view class="tabs ai-brand-fill">`)
    expect(P).toContain(`class="tab ai-brand-fill"`)
    expect(P).toContain(`empty-guide-link ai-pressable`)
    expect(P).toContain(`o2-empty`)
    expect(P).toContain(`role="button"`)
    expect(P).toContain(`tabindex="0"`)
    expect(P).toContain(`@keydown.enter=`)
    expect(P).toContain(`@keydown.space.prevent=`)
    expect(P).not.toMatch(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/)
  })
})
