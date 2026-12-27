// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R27 PC 消息中心视图契约：/workbench/messages 权威 component。
 * 两分区叙事：待阅概览 → 消息列表；去即时通讯分区已裁撤；门面真消费、字段按名、四态诚实。
 * R6-F1 禁死控件、R11-F1 禁位置拆分、R15/R16c 禁错域伪造、R24-F1 四态链严格相邻。
 *
 * t871：除第 3 条外全部改为真挂载（真 @tanstack/vue-query + 真门面 + mock 传输层）后的
 * DOM/调用断言。第 3 条仍读 main.ts 源码：路由表写在 main.ts 里、没有导出，而 main.ts
 * 导入即创建并挂载整个应用，node/jsdom 单测里没有可驱动的路由对象；正则已放宽为容忍空白。
 */
// @vitest-environment jsdom
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, type App as VueApp } from 'vue'

import MessageCenterView from './MessageCenterView.vue'

const VDIR = import.meta.dirname
const MAIN = resolve(VDIR, '../main.ts')

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
  mode: 'ok' as 'ok' | 'error' | 'pending',
  rows: [] as any[],
  unread: 3 as number | null,
  pending: [] as Array<(value: unknown) => void>,
}))

vi.mock('@oa4rust/sdk', () => ({
  ApiError: class ApiError extends Error {
    status = 0
  },
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      if (H.mode === 'error') return Promise.reject(new Error('后端不可用'))
      if (H.mode === 'pending') return new Promise((res) => H.pending.push(res as (value: unknown) => void))
      if (path.includes('/inbox/unread/count') || path.includes('/instant/notice/unread/count')) {
        return Promise.resolve({ type: 'success', data: { count: H.unread } })
      }
      if (path.includes('/instant/notice/paging/')) {
        return Promise.resolve({ type: 'success', data: H.rows, count: H.rows.length })
      }
      return Promise.resolve({ type: 'success', data: { data: H.rows } })
    },
  },
  useSession: () => ({ state: { value: { user: { unique: 'current-user' } } } }),
}))

let mounted: { app: VueApp; host: HTMLElement } | null = null

async function mountView(): Promise<{ host: HTMLElement; qc: QueryClient }> {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } })
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(MessageCenterView)
  app.use(VueQueryPlugin, { queryClient: qc })
  app.mount(host)
  await nextTick()
  mounted = { app, host }
  return { host, qc }
}

async function waitFor(cond: () => boolean, label: string): Promise<void> {
  for (let i = 0; i < 200; i++) {
    await Promise.resolve()
    await nextTick()
    await new Promise((r) => setTimeout(r, 0))
    if (cond()) return
  }
  throw new Error('等待超时：' + label)
}

function findButton(root: ParentNode, label: string): HTMLButtonElement {
  const button = [...root.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === label)
  if (!button) throw new Error('找不到按钮：' + label)
  return button
}

beforeEach(() => {
  H.calls.length = 0
  H.pending.length = 0
  H.mode = 'ok'
  H.rows = []
  H.unread = 3
})

afterEach(() => {
  mounted?.app.unmount()
  mounted?.host.remove()
  mounted = null
  document.body.innerHTML = ''
})

describe('R27 PC 消息中心视图：两分区 + 门面真消费 + 字段按名 + 四态诚实', () => {
  it('1 两区块 role=region+aria-label 顺序正确（待阅概览→消息列表），去即时通讯分区已裁撤', async () => {
    const { host } = await mountView()
    const regions = [...host.querySelectorAll('[role="region"]')].map((el) => el.getAttribute('aria-label'))
    expect(regions).toEqual(['待阅概览', '消息列表'])
    expect(host.querySelector('[data-testid="message-center-view"]')).not.toBeNull()
    expect(host.querySelector('.im-section')).toBeNull()
    expect(host.querySelector('a[href="/im"]')).toBeNull()
    expect(host.textContent).not.toContain('去即时通讯')
  })

  it('2 待阅概览按名消费未读数与近期消息，字段按名无位置拆分（R11-F1）', async () => {
    H.unread = 3
    H.rows = [
      { id: 'a|b' },
      { id: 's-1', subject: '主题D' },
      { id: 't-1', title: '标题C', content: '正文C' },
      { id: 'n-1', content: '第四条' },
    ]
    const { host } = await mountView()
    await waitFor(() => host.querySelectorAll('.notice-digest li').length === 3, '概览 3 条')
    expect(host.querySelector('.unread-section .o2-panel-head__meta')?.textContent).toContain('3')
    const digest = [...host.querySelectorAll('.notice-digest li')].map((li) => li.textContent ?? '')
    expect(digest[0], 'id 必须原样展示，不能按分隔符取段').toContain('a|b')
    expect(digest[1], 'subject 优先于 id').toContain('主题D')
    expect(digest[2], 'title 优先于 content').toContain('标题C')
    expect(digest[2]).not.toContain('正文C')
  })

  it('2b 未读数缺失时诚实占位「—」', async () => {
    H.unread = null
    const { host } = await mountView()
    await waitFor(() => (host.querySelector('.unread-section .o2-panel-head__meta')?.textContent ?? '').includes('—'), '占位')
  })

  it('3 main.ts 路由权威 component，裁撤页与旧别名彻底删除，login 兜底保留（源码断言，见文件头理由）', () => {
    const main = readFileSync(MAIN, 'utf8')
    expect(main).toMatch(
      /path:\s*'\/workbench\/messages',\s*name:\s*'MessageCenterView',\s*component:\s*\(\)\s*=>\s*import\('\.\/views\/MessageCenterView\.vue'\),\s*meta:\s*\{\s*title:\s*'消息与通知'\s*\}/,
    )
    expect(main).not.toMatch(/path:\s*'\/workbench\/messages',\s*redirect:/)
    expect(main).not.toContain('IMChat')
    expect(existsSync(resolve(VDIR, 'IMChat.vue')), 'IMChat 视图已删').toBe(false)
    const redirects = [...main.matchAll(/redirect:\s*'([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '仅 AppShellHome 与 login 兜底两处合法 redirect').toEqual(['/login', '/workbench/today'])
    expect(main, '今日概览卡片路由被破坏').toMatch(/path:\s*'\/workbench\/today',\s*name:\s*'WorkbenchToday'/)
  })

  it('4 门面真消费：unreadCount/listRecentMessages 命中已注册端点，size 真消费禁字面与伪造', async () => {
    H.rows = [{ id: 'm-1', content: '一条消息' }]
    const { host } = await mountView()
    await waitFor(
      () =>
        H.calls.some((c) => c.path.endsWith('/inbox/unread/count')) &&
        H.calls.some((c) => c.path.endsWith('/paging/1/size/20')),
      '两次门面请求',
    )
    const paths = H.calls.map((c) => c.path)
    expect(paths).toContain('/message/assemble/communicate/message/inbox/unread/count')
    expect(paths).toContain('/message/assemble/communicate/message/inbox/paging/1/size/20')
    expect(paths).toContain('/message/assemble/communicate/instant/notice/unread/count')
    expect(paths).toContain('/message/assemble/communicate/instant/notice/paging/1/size/20')
    expect(
      paths.every(
        (p) =>
          p.startsWith('/message/assemble/communicate/message/inbox/') ||
          p.startsWith('/message/assemble/communicate/instant/notice/'),
      ),
      '不得直连其它端点',
    ).toBe(true)

    const select = host.querySelector('select') as HTMLSelectElement
    select.value = '5'
    select.dispatchEvent(new Event('change'))
    await waitFor(() => H.calls.some((c) => c.path.endsWith('/paging/1/size/5')), '按新 size 请求')
  })

  it('5 消息列表四态交给共享 AsyncState/EmptyState + 错误态重试 + 正常态 v-for（R24-F1）', async () => {
    H.mode = 'pending'
    const { host, qc } = await mountView()
    expect(host.querySelector('.list-section [role="status"]')?.textContent).toContain('加载中')

    H.mode = 'ok'
    H.rows = []
    for (const resolve of H.pending.splice(0)) resolve({ type: 'success', data: { data: [] } })
    await waitFor(() => host.textContent?.includes('暂无近期消息') === true, '空态')

    H.mode = 'error'
    await qc.invalidateQueries({ queryKey: ['r4', 'workbench'] })
    await waitFor(
      () => (host.querySelector('.list-section [role="alert"]')?.textContent ?? '').includes('近期消息加载失败'),
      '错误态',
    )

    H.mode = 'ok'
    H.rows = [{ id: 'm-1' }, { id: 'm-2' }]
    ;(host.querySelector('.list-section .o2-async--error button') as HTMLButtonElement).click()
    await waitFor(() => host.querySelectorAll('.message-rows li').length === 2, '正常态列表')
  })

  it('6 刷新交互真消费：顶栏「重新加载」让两个查询各再请求一次', async () => {
    const { host } = await mountView()
    await waitFor(() => H.calls.length >= 2, '首轮请求')
    const before = H.calls.length
    findButton(host, '重新加载').click()
    await waitFor(() => H.calls.length >= before + 2, '刷新后再次请求')
  })
})
