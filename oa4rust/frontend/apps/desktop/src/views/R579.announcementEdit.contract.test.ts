// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R579：公告管理页编辑契约（对接 POST /ai/assemble/control/ann/update）。
 * 正向：行内编辑预填、提交精确 body 并刷新列表、空标题拦截、发布/删除成功提示、保存失败如实报错。
 * 反证：update 端点改回 create、去掉空标题校验、保存后不刷新，三种源码变异都必须让守卫失守。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  rows: [] as Array<Record<string, any>>,
  failList: false,
  failUpdate: false,
  failDelete: false,
}))

const T = vi.hoisted(() => ({ success: [] as string[] }))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (message: string) => {
      T.success.push(message)
    },
    error: () => {},
    warning: () => {},
    info: () => {},
  },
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
      if (path === '/ai/assemble/control/ann/update') {
        if (H.failUpdate) return Promise.reject(new Error('后端保存失败'))
        const input = body as { id: string; title: string; content: string }
        H.rows = H.rows.map((r) => (r.id === input.id ? { ...r, title: input.title, content: input.content } : r))
        return Promise.resolve({ type: 'success', data: { id: input.id } })
      }
      const deletePrefix = '/ai/assemble/control/ann/delete/'
      if (path.startsWith(deletePrefix)) {
        if (H.failDelete) return Promise.reject(new Error('后端删除失败'))
        const id = decodeURIComponent(path.slice(deletePrefix.length))
        H.rows = H.rows.filter((r) => r.id !== id)
        return Promise.resolve({ type: 'success', data: { deleted: true } })
      }
      return Promise.resolve({ type: 'success', data: {} })
    },
  },
}))

beforeEach(() => {
  H.calls.length = 0
  H.failList = false
  H.failUpdate = false
  H.failDelete = false
  T.success.length = 0
  H.rows = [{ id: 'a-1', title: '系统维护通知', content: '今晚维护', creator: 'admin', create_time: '2026-12-10 09:05:00' }]
})

const viewSource = readFileSync(resolve(import.meta.dirname, 'AnnouncementAdmin.vue'), 'utf8')

/** 编辑保存必须打 ann/update，而不是任何别的公告写端点。 */
function hasUpdateCall(src: string): boolean {
  return src.includes("api.post('/ai/assemble/control/ann/update', { id, title, content: editForm.content.trim() })")
}

/** 空标题必须在发请求前被拦下。 */
function hasEmptyTitleGuard(src: string): boolean {
  return src.includes("editError.value = '标题不能为空'")
}

/** 保存成功后必须重新拉列表（服务端权威态）。 */
function reloadsAfterUpdate(src: string): boolean {
  const start = src.indexOf('async function submitEdit(')
  if (start < 0) return false
  const end = src.indexOf('\n}', start)
  const body = src.slice(start, end < 0 ? undefined : end)
  return body.includes('await load()')
}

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

async function openEdit(host: HTMLElement): Promise<void> {
  click(findButton(host.querySelector('[data-testid="announcement-row"]')!, '编辑'))
  await waitFor(() => !!host.querySelector('[data-testid="announcement-edit"]'), '编辑区出现')
}

describe('R579 公告管理编辑契约', () => {
  it('① 行内「编辑」按钮打开编辑区并预填该行标题与正文', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '公告行出现')
    expect(host.querySelector('[data-testid="announcement-edit"]')).toBeNull()
    await openEdit(host)
    expect((host.querySelector('#ann-edit-title') as HTMLInputElement).value).toBe('系统维护通知')
    expect((host.querySelector('#ann-edit-content') as HTMLTextAreaElement).value).toBe('今晚维护')
    app.unmount()
    host.remove()
  })

  it('② 改标题提交：POST ann/update 精确 body，成功提示并关闭编辑区、刷新列表', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '公告行出现')
    const listCallsBefore = H.calls.filter((c) => c.verb === 'get').length
    await openEdit(host)
    setInput(host.querySelector('#ann-edit-title') as HTMLInputElement, '  新的标题  ')
    setInput(host.querySelector('#ann-edit-content') as HTMLTextAreaElement, '  新的正文  ')
    click(findButton(host.querySelector('[data-testid="announcement-edit"]')!, '保存修改'))
    await waitFor(() => H.calls.some((c) => c.path === '/ai/assemble/control/ann/update'), 'update 请求')
    const update = H.calls.find((c) => c.path === '/ai/assemble/control/ann/update')
    expect(update?.body).toEqual({ id: 'a-1', title: '新的标题', content: '新的正文' })
    await waitFor(() => !host.querySelector('[data-testid="announcement-edit"]'), '编辑区关闭')
    await waitFor(() => H.calls.filter((c) => c.verb === 'get').length > listCallsBefore, '列表刷新')
    expect(T.success).toContain('公告已更新')
    expect(host.textContent).toContain('新的标题')
    app.unmount()
    host.remove()
  })

  it('③ 空标题被拦截：显示「标题不能为空」且不发任何写请求', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '公告行出现')
    await openEdit(host)
    setInput(host.querySelector('#ann-edit-title') as HTMLInputElement, '   ')
    click(findButton(host.querySelector('[data-testid="announcement-edit"]')!, '保存修改'))
    await waitFor(
      () => (host.querySelector('[data-testid="announcement-edit-error"]')?.textContent ?? '').includes('标题不能为空'),
      '空标题提示',
    )
    expect(H.calls.filter((c) => c.verb === 'post'), '空标题不得发请求').toEqual([])
    app.unmount()
    host.remove()
  })

  it('④ 发布成功后弹出「公告已发布」提示', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '公告行出现')
    setInput(host.querySelector('#ann-title') as HTMLInputElement, '停机公告')
    click(findButton(host, '发布公告'))
    await waitFor(() => T.success.includes('公告已发布'), '发布提示')
    app.unmount()
    host.remove()
  })

  it('⑤ 删除成功后弹出「公告已删除」提示', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '公告行出现')
    click(findButton(host.querySelector('[data-testid="announcement-row"]')!, '删除'))
    await waitFor(() => !!host.querySelector('[data-testid="announcement-confirm"]'), '确认框出现')
    click(findButton(host.querySelector('[data-testid="announcement-confirm"]')!, '确认删除'))
    await waitFor(() => T.success.includes('公告已删除'), '删除提示')
    app.unmount()
    host.remove()
  })

  it('⑥ 保存失败：错误区展示后端原文，编辑区保持打开且行数据不变', async () => {
    H.failUpdate = true
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="announcement-row"]'), '公告行出现')
    await openEdit(host)
    setInput(host.querySelector('#ann-edit-title') as HTMLInputElement, '改坏的标题')
    click(findButton(host.querySelector('[data-testid="announcement-edit"]')!, '保存修改'))
    await waitFor(
      () => (host.querySelector('[data-testid="announcement-edit-error"]')?.textContent ?? '').includes('后端保存失败'),
      '保存失败原文',
    )
    expect(host.querySelector('[data-testid="announcement-edit"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="announcement-row"]')?.textContent).toContain('系统维护通知')
    app.unmount()
    host.remove()
  })

  it('⑦ 反证一：把 update 端点改回 /ann/create → 端点守卫必红', () => {
    expect(hasUpdateCall(viewSource)).toBe(true)
    const mutated = viewSource.replace(
      "api.post('/ai/assemble/control/ann/update'",
      "api.post('/ai/assemble/control/ann/create'",
    )
    expect(mutated).not.toBe(viewSource)
    expect(hasUpdateCall(mutated)).toBe(false)
  })

  it('⑧ 反证二：去掉空标题校验 → 校验守卫必红', () => {
    expect(hasEmptyTitleGuard(viewSource)).toBe(true)
    const mutated = viewSource.replace("editError.value = '标题不能为空'", "editError.value = ''")
    expect(mutated).not.toBe(viewSource)
    expect(hasEmptyTitleGuard(mutated)).toBe(false)
  })

  it('⑨ 反证三：保存后不刷新列表 → 刷新守卫必红', () => {
    expect(reloadsAfterUpdate(viewSource)).toBe(true)
    const mutated = viewSource.replace('cancelEdit()\n    await load()', 'cancelEdit()')
    expect(mutated).not.toBe(viewSource)
    expect(reloadsAfterUpdate(mutated)).toBe(false)
  })
})
