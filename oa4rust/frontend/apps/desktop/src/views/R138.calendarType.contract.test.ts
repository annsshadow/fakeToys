// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R138 契约：日程详情类型恒破折号修复（行为版，t745）。
 * 后端 calendar_get 用 serde rename 序列化键为 type，前端读 calendarType 故恒显破折号。
 *
 * 原文件提取模板类型插值表达式用 new Function 执行。本版真挂载 CalendarApp
 * （mock @oa4rust/sdk 传输层 + @tanstack/vue-query），点日历 chip 触发真实的
 * GET /calendar/calendar/{id}，再断言渲染出的「类型：… · 负责人：…」文本：
 *  - 后端真形状 type 必须显示真类型；
 *  - 旧形状 calendarType 兼容臂仍生效且优先；
 *  - 空形状显示破折号；
 *  - 详情读路径就是 /calendar/calendar/{id}，负责人字段来自 createor。
 *
 * 唯一保留的源码断言是 CalDetail 类型声明（type?: string、无 any）：类型信息在
 * 运行时不可观测，由 pnpm typecheck 覆盖，保留作为声明回归守卫。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string }>,
  detail: {} as Record<string, unknown>,
}))

const okEnvelope = (data: unknown) => ({ type: 'success', data })

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path === '/calendar/calendar/list/my') {
        return Promise.resolve(okEnvelope({ my_calendars: [{ id: 'cal-1', name: '我的工作日历' }] }))
      }
      if (path === '/calendar/calendar/list/public') return Promise.resolve(okEnvelope([]))
      if (path === '/calendar/calendar/cal-1') return Promise.resolve(okEnvelope(H.detail))
      if (path === '/calendar_assemble_control/message/list') return Promise.resolve(okEnvelope([]))
      return Promise.resolve(okEnvelope(null))
    },
    post: () => Promise.resolve(okEnvelope({})),
    put: () => Promise.resolve(okEnvelope([])),
  },
}))

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  return {
    useQuery: (opts: any) => {
      const data = ref<unknown>(null)
      void Promise.resolve().then(async () => {
        data.value = await opts.queryFn()
      })
      return { data, error: ref<unknown>(null), refetch: async () => {} }
    },
  }
})

async function flush(): Promise<void> {
  for (let i = 0; i < 3; i++) {
    await nextTick()
    await new Promise((r) => setTimeout(r, 0))
  }
}

async function mountApp(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: CalendarApp } = await import('./CalendarApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(CalendarApp)
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

async function click(el: Element | null): Promise<void> {
  if (!el) throw new Error('找不到要点击的元素')
  ;(el as HTMLElement).click()
  await flush()
}

/** 选中唯一日历，触发详情 GET 并返回「类型 · 负责人」那一行。 */
async function openDetail(host: HTMLElement): Promise<string> {
  await click(host.querySelector('.cal-chip'))
  return host.querySelector('.cal-meta')?.textContent ?? ''
}

beforeEach(() => {
  H.calls.length = 0
  H.detail = {}
  document.body.innerHTML = ''
})

describe('R138 CalendarApp 日程类型显示真列修复契约（行为）', () => {
  it('后端真形状 type 经模板插值显示真类型，并显示负责人', async () => {
    H.detail = { type: '会议', createor: '张三' }
    const { host, unmount } = await mountApp()
    const meta = await openDetail(host)
    expect(meta).toContain('类型：会议')
    expect(meta).toContain('负责人：张三')
    unmount()
  })

  it('旧形状 calendarType 兼容兜底仍生效（防删兼容臂）', async () => {
    H.detail = { calendarType: '旧分类' }
    const { host, unmount } = await mountApp()
    const meta = await openDetail(host)
    expect(meta).toContain('类型：旧分类')
    unmount()
  })

  it('空形状仍显示破折号兜底', async () => {
    H.detail = {}
    const { host, unmount } = await mountApp()
    const meta = await openDetail(host)
    expect(meta).toContain('类型：\u2014')
    expect(meta).toContain('负责人：\u2014')
    unmount()
  })

  it('两种形状并存时 calendarType 优先、type 兜底', async () => {
    H.detail = { calendarType: '旧分类', type: '会议' }
    const { host, unmount } = await mountApp()
    const meta = await openDetail(host)
    expect(meta).toContain('类型：旧分类')
    unmount()
  })

  it('详情读路径是真实 /calendar/calendar/{id} 端点', async () => {
    H.detail = { type: '会议' }
    const { host, unmount } = await mountApp()
    await openDetail(host)
    expect(H.calls.some((c) => c.method === 'get' && c.path === '/calendar/calendar/cal-1')).toBe(true)
    unmount()
  })

  it('CalDetail 类型声明含 type 可选字符串且不用 any（不可行为化：类型信息运行时不可观测，由 pnpm typecheck 覆盖，保留为声明回归守卫）', () => {
    const src = readFileSync(resolve(import.meta.dirname, 'CalendarApp.vue'), 'utf8')
    const script = src.slice(src.indexOf('<script'))
    const at = script.indexOf('interface CalDetail')
    const block = script.slice(at, script.indexOf('}', at) + 1)
    expect(block).toContain('type?: string')
    expect(block).not.toMatch(/:\s*any\b/)
  })
})
