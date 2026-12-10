// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t91 / R513 消息中心契约：H5 从「我的」进入消息中心，列出当前登录人的消息、
 * 显示未读数、逐条标记已读，并保证加载/失败/空态三态齐备。
 * 同时钉死 pages.json tabBar 段零改动（t68 对比度）与未读徽标 0 条不渲染。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

interface TabBar {
  color: string
  selectedColor: string
  backgroundColor: string
  borderStyle: string
  list: Array<{ pagePath: string; text: string }>
}

const src = (relative: string): string => readFileSync(resolve(import.meta.dirname, relative), 'utf8')
const pagesJson = JSON.parse(src('../../pages.json')) as {
  pages: Array<{ path: string; style?: { navigationBarTitleText?: string } }>
  tabBar: TabBar
}
const services = src('../../services/index.ts')
const page = src('./message.vue')
const mine = src('../mine/mine.vue')

// t68 定稿的 tabBar 段：本任务一个字都不许改。
const TABBAR: TabBar = {
  color: '#5f6b7a',
  selectedColor: '#4f46e5',
  backgroundColor: '#ffffff',
  borderStyle: 'black',
  list: [
    { pagePath: 'pages/index/index', text: '工作台' },
    { pagePath: 'pages/process/process', text: '审批' },
    { pagePath: 'pages/contacts/contacts', text: '通讯录' },
    { pagePath: 'pages/doc/doc', text: '内容' },
    { pagePath: 'pages/mine/mine', text: '我的' },
  ],
}

const MIN_RATIO = 4.5

function channel(v: number): number {
  const c = v / 255
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

function relativeLuminance(hex: string): number {
  const m = /^#([0-9a-f]{6})$/i.exec(hex.trim())
  if (!m) throw new Error('not a 6-digit hex color: ' + hex)
  const n = parseInt(m[1]!, 16)
  return 0.2126 * channel((n >> 16) & 0xff) + 0.7152 * channel((n >> 8) & 0xff) + 0.0722 * channel(n & 0xff)
}

function contrastRatio(a: string, b: string): number {
  const la = relativeLuminance(a)
  const lb = relativeLuminance(b)
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

function lowContrastEntries(tabBar: TabBar): string[] {
  return [tabBar.color, tabBar.selectedColor]
    .filter((fg) => contrastRatio(fg, tabBar.backgroundColor) < MIN_RATIO)
    .map((fg) => fg + ' on ' + tabBar.backgroundColor)
}

/** 写闭环：markRead 必须真调用，且成功后重拉（服务器权威态）。 */
function hasMarkReadClosure(source: string): boolean {
  return /await messageApi\.markConversationRead\(conversationId\)[\s\S]{0,240}?await load\(\)/.test(source)
}

/** 从 mine.vue 抽取真实徽标表达式并执行，避免测试复制一份期望实现。 */
function badgeExpression(source: string): string {
  const m = /function unreadBadgeText\(count: number\): string \{\s*return ([^\n]+)\s*\}/.exec(source)
  expect(m, 'mine.vue 必须提供 unreadBadgeText').not.toBeNull()
  return m![1]!
}

function badgeFor(expression: string, count: number): string {
  const fn = new Function('count', 'return (' + expression + ')') as unknown as (count: number) => string
  return fn(count)
}

describe('t91 R513 消息中心契约', () => {
  it('① pages.json 注册消息中心页，tabBar 段逐字未改', () => {
    expect(pagesJson.pages).toContainEqual({
      path: 'pages/message/message',
      style: { navigationBarTitleText: '消息中心' },
    })
    expect(pagesJson.tabBar).toEqual(TABBAR)
  })

  it('② services 接入 messageApi 三个收件箱端点，身份来自会话（不写死消费组）', () => {
    expect(services).toContain('/message/assemble/communicate/message/inbox/paging/')
    expect(services).toContain('/message/assemble/communicate/message/inbox/unread/count')
    expect(services).toContain('/message/assemble/communicate/message/inbox/read')
    expect(services).toContain('unreadCount: (_consume?: string) =>')
    expect(services).toContain('markConversationRead: (conversationId: string) =>')
    expect(services).toContain('{ conversationId },')
    expect(services).toContain('message: messageApi,')
    // 反证：把消费人写死成字面量必须被这条守卫命中（真实实现是 encodeURIComponent(consume)）。
    expect(services).not.toMatch(/\/message\/unread\/count\/[A-Za-z0-9_-]+['"]/)
  })

  it('③ 消息页三态齐备：骨架 / 错误横幅 + 重试 / 空态', () => {
    expect(page).toContain('class="ai-skeleton-list"')
    expect(page).toContain('class="o2-error-banner"')
    expect(page).toContain('class="o2-retry"')
    expect(page).toContain('@tap="load"')
    expect(page).toContain('class="o2-empty-guide"')
    expect(page).toContain('暂无消息')
  })

  it('④ 未读数 role=status，行状态只用中文（不直出英文枚举）', () => {
    expect(page).toContain('role="status"')
    expect(page).toContain("'未读 ' + unreadTotal.value + ' 条'")
    expect(page).toContain("'未读' : '已读'")
    expect(page).not.toMatch(/\{\{\s*(?:row\.)?(?:status|state|taskStatus)\s*\}\}/)
  })

  it('⑤ 每行可点展开且键盘可达（enter/space 复用同一 openRow）', () => {
    expect(page).toContain('role="button"')
    expect(page).toContain('tabindex="0"')
    expect(page).toContain('@keydown.enter.prevent="openRow(row)"')
    expect(page).toContain('@keydown.space.prevent="openRow(row)"')
    expect(page).toContain('expandedRow.value = expandedRow.value === row ? null : row')
  })

  it('⑥ 未读行才显示「标记已读」：真调用、成功后刷新、失败透传后端原文', () => {
    expect(page).toMatch(/v-if="isUnread\(row\)"[\s\S]{0,600}?标记已读/)
    expect(page).toContain('await messageApi.markConversationRead(conversationId)')
    expect(page).toContain('readIds.value = new Set([...readIds.value, conversationId])')
    expect(page).toContain("describeLoadError('标记已读失败', e)")
    expect(hasMarkReadClosure(page)).toBe(true)
  })

  it('⑦ 列表与详情统一走掩码（PII），标题兜底链完整', () => {
    expect(page).toContain('row.title ?? row.subject ?? row.content ?? row.id')
    expect(page).toContain('maskPii(row.sender)')
    expect(page).toContain('maskPii(row.content)')
    expect(page).toContain("'$1****$2'")
    expect(page).toContain("'$1***$2'")
  })

  it('⑧「我的」页有消息中心入口，未读>0 才渲染数字徽标', () => {
    expect(mine).toContain('aria-label="消息中心"')
    expect(mine).toContain('@tap="goMessages"')
    expect(mine).toContain("uni.navigateTo({ url: '/pages/message/message' })")
    expect(mine).toContain('v-if="unreadBadge"')
    expect(mine).toContain('class="entry-badge"')
    const expression = badgeExpression(mine)
    expect(badgeFor(expression, 0)).toBe('')
    expect(badgeFor(expression, 3)).toBe('3')
  })

  it('反证①：删掉 markRead 调用后写闭环判定失守', () => {
    const mutated = page.replace('await messageApi.markConversationRead(conversationId)', '')
    expect(mutated).not.toBe(page)
    expect(hasMarkReadClosure(mutated)).toBe(false)
  })

  it('反证②：tabBar 未激活色改回 #90979f 后对比度与逐字断言都失守', () => {
    const mutated: TabBar = { ...TABBAR, color: '#90979f' }
    expect(lowContrastEntries(TABBAR)).toEqual([])
    expect(lowContrastEntries(mutated)).toHaveLength(1)
    expect(contrastRatio('#90979f', TABBAR.backgroundColor)).toBeLessThan(MIN_RATIO)
    expect(mutated).not.toEqual(TABBAR)
  })

  it('反证③：徽标实现改成 0 也渲染时，⑧ 的 0 条断言失守', () => {
    const mutated = 'String(count)'
    expect(badgeFor(mutated, 0)).not.toBe('')
    expect(() => expect(badgeFor(mutated, 0)).toBe('')).toThrow()
  })
})
