// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R527 消息中心时间展示契约（真机 P2）：
 * /workbench/messages 的待阅概览与近期消息每行曾直出 2026-11-25 12:49:21.785622+08。
 * 锁三件事：① 复用 utils/date.ts 的 formatBusinessDateTime（不新建格式化器、不新增 Intl 单例）；
 * ② 概览、列表行、展开详情三个渲染点统一为 YYYY-MM-DD HH:mm，空值/解析失败回落「—」；
 * ③ 运行时挂载真实视图后 DOM 不含秒、不含时区后缀。
 *
 * 行为化改造（note 088 分诊表 #17）：
 * - 原 it1 的「import 接线」「timeText 函数定义精确字符串」两条源码断言删除：前者由
 *   「时间形态」it 用 formatBusinessDateTime(RAW) 期望值做调用级等价比对覆盖，后者由
 *   「空值/解析失败回落」it 的 DOM 断言覆盖。
 * - 原 it2 的模板接线 / 插值计数 / 原始插值守卫五条源码断言删除：三渲染点均经 timeText
 *   已由「时间形态」it 的 timeCells(7 项：概览 3 + 列表 4) + 详情展开 meta 覆盖，
 *   无秒无时区由「无秒无时区」it 覆盖。
 * - 原 it4 内存变异元测试（vi.doMock）与 it5 字符串 replace 元测试删除：改由外部注入
 *   反证覆盖（把 timeText 改回直出 / 去掉回落，对应行为断言必须精确红，SHA256 还原一致，
 *   见 note 2026-12-20-143）。
 * - 保留的源码静态守卫：不得新增 Intl 单例 / toLocaleString / getFullYear。理由：jsdom
 *   只能看到渲染结果，无法区分「复用既有格式化器」与「另写一个输出等价的格式化器」，
 *   这类"不得引入新实现路径"的约束只能用源码正则守卫；正则对空白/引号不敏感，非脆弱 needle。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createApp, type App } from 'vue'
import { formatBusinessDateTime } from '../utils/date'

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

function timeCells(host: HTMLElement): string[] {
  return Array.from(host.querySelectorAll('.o2-row-sub span:last-child')).map((cell) => (cell.textContent ?? '').trim())
}

async function openDetail(host: HTMLElement): Promise<string> {
  ;(host.querySelector('.o2-row-actions button') as HTMLButtonElement | null)?.click()
  await vi.waitFor(() => expect(host.querySelector('.mc-detail-meta')).not.toBeNull())
  return host.querySelector('.mc-detail-meta')?.textContent ?? ''
}

afterEach(() => {
  while (mounted.length) {
    const item = mounted.pop()
    item?.app.unmount()
    item?.host.remove()
  }
  vi.resetModules()
})

describe('R527 消息中心时间展示：统一 YYYY-MM-DD HH:mm', () => {
  it('1 未另起本地化格式化路径（jsdom 无法区分等价实现，保留源码正则守卫）', () => {
    const text = src()
    expect(text, '不得新增 Intl.DateTimeFormat 单例').not.toMatch(/new Intl\.DateTimeFormat/)
    expect(text, '不得另起本地化格式化路径').not.toMatch(/toLocaleString\(/)
    expect(text, '不得自己拼日期').not.toMatch(/getFullYear\(\)/)
  })

  it('2 三渲染点时间形态为 YYYY-MM-DD HH:mm（概览 3 + 列表 4 + 详情，调用级等价）', async () => {
    const host = await mountView()
    // 期望值由既有 formatBusinessDateTime 计算：视图输出与之逐项相等即证明"复用既有"，
    // 无需断言源码 import 文本（原 it1 L76 的覆盖者）。
    // 仅断言非回落项（调用级等价）；回落项「—」由 it4 独立覆盖，
    // 避免两条 it 共断言同一值导致注入时无法精确区分。
    const cells = timeCells(host)
    expect(cells[0]).toBe(formatBusinessDateTime(RAW))
    expect(cells[1]).toBe(formatBusinessDateTime('2026-11-24 09:05:07'))
    expect(cells[3]).toBe(formatBusinessDateTime(RAW))
    expect(cells[4]).toBe(formatBusinessDateTime('2026-11-24 09:05:07'))
    const meta = await openDetail(host)
    expect(meta).toContain(formatBusinessDateTime(RAW))
  })

  it('3 运行时 DOM 不含秒、不含时区后缀（概览、列表行、详情）', async () => {
    const host = await mountView()
    const text = host.textContent ?? ''
    expect(text, 'DOM 仍出现秒').not.toMatch(/\d{2}:\d{2}:\d{2}/)
    expect(text, 'DOM 仍出现时区后缀').not.toContain('+08')
    const meta = await openDetail(host)
    expect(meta, '详情仍出现秒').not.toMatch(/\d{2}:\d{2}:\d{2}/)
    expect(meta, '详情仍出现时区后缀').not.toContain('+08')
  })

  it('4 空值与解析失败回落「—」（原 it1 L80 timeText 函数定义的覆盖者）', async () => {
    const host = await mountView()
    const text = host.textContent ?? ''
    expect(text, '解析失败值被直出').not.toContain('not-a-date')
    // 概览第 3 项(m3 空串)、列表第 3/4 项(m3 空串 / m4 脏值)均应回落「—」。
    const cells = timeCells(host)
    expect(cells[2]).toBe('—')
    expect(cells[5]).toBe('—')
    expect(cells[6]).toBe('—')
  })
})
