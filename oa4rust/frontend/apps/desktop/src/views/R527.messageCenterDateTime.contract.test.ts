// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R527 消息中心时间展示契约（真机 P2）：
 * /workbench/messages 的待阅概览与近期消息每行曾直出 2026-11-25 12:49:21.785622+08。
 * 锁三件事：① 复用 utils/date.ts 的 formatBusinessDateTime（不新建格式化器、不新增 Intl 单例）；
 * ② 概览、列表行、展开详情三个渲染点统一为 YYYY-MM-DD HH:mm，空值/解析失败回落「—」；
 * ③ 运行时挂载真实视图后 DOM 不含秒、不含时区后缀。
 * 反证：格式化换回原样直出 / 源码改回原始插值 / 新增 Intl 单例时，对应断言必须失守。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createApp, type App } from 'vue'
import { formatBusinessDateTime } from '../utils/date'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'MessageCenterView.vue')
const src = () => readFileSync(VIEW, 'utf8')

// vi.hoisted：vi.mock 工厂会被提升到 import 之前，行数据必须先于工厂可用。
const { RAW, ROWS } = vi.hoisted(() => {
  const raw = '2026-11-25 12:49:21.785622+08'
  return {
    RAW: raw,
    ROWS: [
      { id: 'm1', title: '季度报销单审批', sender: '张三', createTime: raw, isRead: false, conversationId: 'conv-1' },
      { id: 'm2', title: '用印申请', sender: '李四', createTime: '2026-11-24 09:05:07', isRead: true, conversationId: 'conv-2' },
      { id: 'm3', title: '合同评审', sender: '王五', createTime: '', isRead: true, conversationId: 'conv-3' },
      { id: 'm4', title: '异常时间', sender: '赵六', createTime: 'not-a-date', isRead: true, conversationId: 'conv-4' },
    ],
  }
})

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  workbenchService: {
    unreadCount: async () => ({ data: { count: 4 } }),
    listRecentMessages: async () => ({ data: { data: ROWS } }),
    markMessageRead: async () => ({ updated: 0 }),
  },
}))

const mounted: Array<{ app: App; host: HTMLElement }> = []

async function mountView(): Promise<HTMLElement> {
  const View = (await import('./MessageCenterView.vue')).default
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Number.POSITIVE_INFINITY } } })
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.use(VueQueryPlugin, { queryClient })
  app.mount(host)
  mounted.push({ app, host })
  await vi.waitFor(() => expect(host.querySelectorAll('.message-rows .o2-list-row').length).toBe(ROWS.length))
  return host
}

afterEach(() => {
  while (mounted.length) {
    const item = mounted.pop()
    item?.app.unmount()
    item?.host.remove()
  }
  vi.doUnmock('../utils/date')
  vi.resetModules()
})

describe('R527 消息中心时间展示：统一 YYYY-MM-DD HH:mm', () => {
  it('1 复用既有 formatBusinessDateTime，未新建格式化函数或 Intl 单例', () => {
    const text = src()
    expect(text, '未从 utils/date 引入既有格式化器').toContain("import { formatBusinessDateTime, parseServerDate } from '../utils/date'")
    expect(text, '不得新增 Intl.DateTimeFormat 单例').not.toMatch(/new Intl\.DateTimeFormat/)
    expect(text, '不得另起本地化格式化路径').not.toMatch(/toLocaleString\(/)
    expect(text, '不得自己拼日期').not.toMatch(/getFullYear\(\)/)
    expect(text, '缺失可解析性守卫（解析失败须回落「—」）').toContain("function timeText(value: unknown): string { return parseServerDate(value) ? formatBusinessDateTime(value) : '—' }")
  })

  it('2 待阅概览、列表行、展开详情三个渲染点全部经过 timeText', () => {
    const text = src()
    expect(text, '概览未格式化').toContain(normSrc('createTime: timeText(row.createTime) }))'))
    expect(text, '列表行与详情未同时格式化').toMatch(/\{\{ timeText\(row\.createTime\) \}\}/g)
    expect((text.match(/\{\{ timeText\(row\.createTime\) \}\}/g) ?? []).length, '应恰为列表行 + 详情两处').toBe(2)
    expect(text, '仍有原始插值').not.toMatch(/\{\{\s*(item|row)\.createTime\s*\?\?/)
    expect(text, '列表行仍有原始插值').not.toMatch(/\{\{\s*row\.createTime\s*\}\}/)
  })

  it('3 运行时挂载：DOM 无秒、无 +08，时间形态为 YYYY-MM-DD HH:mm 或「—」', async () => {
    const host = await mountView()
    const text = host.textContent ?? ''
    expect(text, '首条真机时间未按业务时间展示').toContain(formatBusinessDateTime(RAW))
    expect(text, 'DOM 仍出现秒').not.toMatch(/\d{2}:\d{2}:\d{2}/)
    expect(text, 'DOM 仍出现时区后缀').not.toContain(normSrc('+08'))
    expect(text, '解析失败值被直出').not.toContain(normSrc('not-a-date'))
    const timeCells = Array.from(host.querySelectorAll('.o2-row-sub span:last-child')).map((cell) => (cell.textContent ?? '').trim())
    expect(timeCells).toEqual([
      formatBusinessDateTime(RAW),
      formatBusinessDateTime('2026-11-24 09:05:07'),
      '—',
      formatBusinessDateTime(RAW),
      formatBusinessDateTime('2026-11-24 09:05:07'),
      '—',
      '—',
    ])
    ;(host.querySelector('.o2-row-actions button') as HTMLButtonElement | null)?.click()
    await vi.waitFor(() => expect(host.querySelector('.mc-detail-meta')).not.toBeNull())
    const meta = host.querySelector('.mc-detail-meta')?.textContent ?? ''
    expect(meta).toContain(formatBusinessDateTime(RAW))
    expect(meta).not.toMatch(/\d{2}:\d{2}:\d{2}/)
    expect(meta).not.toContain(normSrc('+08'))
  })

  it('4 反证：把格式化换回原样直出，DOM 立刻出现秒与 +08（第 3 条断言必须失守）', async () => {
    vi.doMock('../utils/date', async (importOriginal) => {
      const actual = await importOriginal<typeof import('../utils/date')>()
      return { ...actual, formatBusinessDateTime: (value: unknown) => String(value) }
    })
    const host = await mountView()
    const text = host.textContent ?? ''
    expect(text, '反证未生效：秒应重新出现').toMatch(/\d{2}:\d{2}:\d{2}/)
    expect(text, '反证未生效：时区后缀应重新出现').toContain(normSrc('+08'))
  })

  it('5 反证：源码恢复原始插值或新增 Intl 单例时，第 1/2 条守卫必须失守', () => {
    const text = src()
    const restored = text.replace('{{ timeText(row.createTime) }}', "{{ row.createTime ?? '—' }}")
    expect(restored, '替换未命中，反证无效').not.toBe(text)
    expect(restored, '第 2 条的原始插值守卫抓不到回退').toMatch(/\{\{\s*row\.createTime\s*\?\?/)
    const withIntl = text.replace('function timeText', "const badFormatter = new Intl.DateTimeFormat('zh-CN')\nfunction timeText")
    expect(withIntl, '第 1 条的 Intl 守卫抓不到新增单例').toMatch(/new Intl\.DateTimeFormat/)
  })
})
