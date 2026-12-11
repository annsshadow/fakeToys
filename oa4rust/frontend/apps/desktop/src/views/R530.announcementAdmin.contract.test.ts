// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R530：公告管理页契约。
 * 正向：ann_list 只经 /ai/assemble/control/ann/list 读取、时间格式化到分钟、
 * 必填校验拦截空标题、发布/删除真实调用后端且删除必须二次确认。
 * 反证：取消确认不得发请求、列表失败不得渲染假数据、删除失败必须如实报错且行保留。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  rows: [] as Array<Record<string, any>>,
  failList: false,
  failDelete: false,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'get', path })
      if (H.failList) return Promise.reject(new Error('网络不可用'))
      return Promise.resolve({ type: 'success', data: [...H.rows], message: '', count: H.rows.length, size: 0, position: 0 })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ verb: 'post', path, body })
      if (path === '/ai/assemble/control/ann/create') {
        const input = body as { title: string; content: string }
        const row = { id: 'ann-new', title: input.title, content: input.content, creator: 'admin', create_time: '2026-12-10 10:00:00' }
        H.rows.unshift(row)
        return Promise.resolve({ type: 'success', data: { id: row.id } })
      }
      const del = /^\/ai\/assemble\/control\/ann\/delete\/(.+)$/.exec(path)
      if (del) {
        if (H.failDelete) return Promise.reject(new Error('后端删除失败'))
        H.rows = H.rows.filter((r) => r.id !== decodeURIComponent(del[1]!))
        return Promise.resolve({ type: 'success', data: { deleted: true } })
      }
      return Promise.resolve({ type: 'success', data: {} })
    },
  },
}))

beforeEach(() => {
  H.calls.length = 0
  H.failList = false
  H.failDelete = false
  H.rows = [{ id: 'a-1', title: '系统维护通知', content: '今晚维护', creator: 'admin', create_time: '2026-12-10 09:05:00' }]
})

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./AnnouncementAdmin.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}

async function waitFor(cond: () => boolean, label: string): Promise<void> {
  for (let i = 0; i < 300; i++) {
    await Promise.resolve()
    await nextTick()
    if (cond()) return
  }
  throw new Error('等待超时：' + label)
}

function findButton(root: ParentNode, label: string): HTMLButtonElement {
  const button = [...root.querySelectorAll('button')].find((b) => (b.textContent ?? '').trim() === label)
  if (!button) throw new Error('找不到按钮：' + label)
  return button
}

function click(el: Element): void {
  el.dispatchEvent(new MouseEvent('click', { bubbles: true }))
}

function setInput(el: HTMLInputElement | HTMLTextAreaElement, value: string): void {
  el.value = value
  el.dispatchEvent(new Event('input', { bubbles: true }))
}

describe('R530 公告管理页契约', () => {
  it('①列表只经 ann/list 读取，发布人与时间格式化到分钟', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '公告行出现')
    expect(H.calls).toEqual([{ verb: 'get', path: '/ai/assemble/control/ann/list' }])
    const text = host.querySelector('[data-testid="announcement-row"]')?.textContent ?? ''
    expect(text).toContain('系统维护通知')
    expect(text).toContain('发布人：admin')
    expect(text, '时间必须 YYYY-MM-DD HH:mm').toContain('2026-12-10 09:05')
    expect(text, '不得展示秒').not.toContain('09:05:00')
    app.unmount()
    host.remove()
  })

  it('②空列表展示专业空态而非假数据', async () => {
    H.rows = []
    const { host, app } = await mountView()
    await waitFor(() => (host.textContent ?? '').includes('暂无公告'), '空态出现')
    expect(host.querySelectorAll('[data-testid="announcement-row"]').length).toBe(0)
    app.unmount()
    host.remove()
  })

  it('③空标题被必填校验拦截，合法标题才 POST create', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '首屏加载')
    click(findButton(host, '发布公告'))
    await waitFor(() => (host.textContent ?? '').includes('标题不能为空'), '必填提示')
    expect(H.calls.filter((c) => c.verb === 'post'), '空标题不得发请求').toEqual([])
    setInput(host.querySelector('#ann-title') as HTMLInputElement, '停机公告')
    setInput(host.querySelector('#ann-content') as HTMLTextAreaElement, '周六 02:00 停机')
    click(findButton(host, '发布公告'))
    await waitFor(() => H.calls.some((c) => c.path === '/ai/assemble/control/ann/create'), 'create 请求')
    const create = H.calls.find((c) => c.path === '/ai/assemble/control/ann/create')
    expect(create?.body).toEqual({ title: '停机公告', content: '周六 02:00 停机' })
    await waitFor(() => (host.textContent ?? '').includes('停机公告'), '新行出现')
    app.unmount()
    host.remove()
  })

  it('④删除必须二次确认，确认后调用 delete/{id} 且行消失', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '首屏加载')
    click(findButton(host.querySelector('[data-testid="announcement-row"]')!, '删除'))
    await waitFor(() => !!host.querySelector('[data-testid="announcement-confirm"]'), '确认框出现')
    click(findButton(host.querySelector('[data-testid="announcement-confirm"]')!, '确认删除'))
    await waitFor(() => H.calls.some((c) => c.path === '/ai/assemble/control/ann/delete/a-1'), 'delete 请求')
    await waitFor(() => !host.querySelector('[data-testid="announcement-row"]'), '行消失')
    expect(H.calls.find((c) => c.path.startsWith('/ai/assemble/control/ann/delete/'))?.path).toBe('/ai/assemble/control/ann/delete/a-1')
    app.unmount()
    host.remove()
  })

  it('⑤取消确认不得发删除请求且行保留', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '首屏加载')
    click(findButton(host.querySelector('[data-testid="announcement-row"]')!, '删除'))
    await waitFor(() => !!host.querySelector('[data-testid="announcement-confirm"]'), '确认框出现')
    click(findButton(host.querySelector('[data-testid="announcement-confirm"]')!, '取消'))
    await waitFor(() => !host.querySelector('[data-testid="announcement-confirm"]'), '确认框关闭')
    expect(H.calls.filter((c) => c.verb === 'post'), '取消不得发请求').toEqual([])
    expect(host.querySelectorAll('[data-testid="announcement-row"]').length).toBe(1)
    app.unmount()
    host.remove()
  })

  it('⑥列表失败展示错误原文，不得渲染空态冒充成功', async () => {
    H.failList = true
    const { host, app } = await mountView()
    await waitFor(() => (host.textContent ?? '').includes('网络不可用'), '错误态出现')
    expect(host.querySelectorAll('[data-testid="announcement-row"]').length).toBe(0)
    expect(host.textContent, '失败时不得显示「暂无公告」').not.toContain('暂无公告')
    app.unmount()
    host.remove()
  })

  it('⑦删除失败如实报错且行保留', async () => {
    H.failDelete = true
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '首屏加载')
    click(findButton(host.querySelector('[data-testid="announcement-row"]')!, '删除'))
    await waitFor(() => !!host.querySelector('[data-testid="announcement-confirm"]'), '确认框出现')
    click(findButton(host.querySelector('[data-testid="announcement-confirm"]')!, '确认删除'))
    await waitFor(() => !!host.querySelector('[data-testid="announcement-write-error"]'), '错误区出现')
    expect(host.querySelector('[data-testid="announcement-write-error"]')?.textContent).toContain('后端删除失败')
    expect(host.querySelectorAll('[data-testid="announcement-row"]').length, '失败后行必须保留').toBe(1)
    app.unmount()
    host.remove()
  })
})
