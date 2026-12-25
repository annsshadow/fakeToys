// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 内容审核「确认执行」防重与失败回显（t732，由 t486 的源码断言行为化）。
 *
 * 真挂载 ContentReviewView（mock sdk api / useSession / vue-query），断言：
 *  - 确认之前不发请求；
 *  - 确认后在途时确认按钮 disabled（reviewBusy 真消费）；
 *  - 请求只发一次、载荷正确；
 *  - 失败时错误条显示服务端原文。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  fail: false,
}))

function record(method: string, path: string, body: unknown) {
  H.calls.push({ method, path, body })
}

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => ({ type: 'success', data: [] })),
    post: vi.fn(async (path: string, body: unknown) => {
      // 待审列表是 POST（/document/filter/list/…）：必须回真实行数组，不是空对象。
      if (path.includes('/document/filter/list/')) {
        return { type: 'success', data: [{ id: 'doc-1', title: '待审文档', status: 'draft' }] }
      }
      record('post', path, body)
      await new Promise((r) => setTimeout(r, 300))
      if (H.fail) throw new Error('文档已被锁定')
      return { type: 'success', data: {} }
    }),
    put: vi.fn(async (path: string, body: unknown) => {
      if (path.includes('/document/filter/list/')) return { type: 'success', data: [] }
      record('put', path, body)
      await new Promise((r) => setTimeout(r, 300))
      if (H.fail) throw new Error('文档已被锁定')
      return { type: 'success', data: {} }
    }),
    delete: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  useSession: () => ({ state: { user: { unique: 'u1', roles: ['admin'] } } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u1', roles: ['admin'] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
    return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
  },
}))

async function mountView() {
  const { default: View } = await import('./ContentReviewView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

function buttonByText(root: ParentNode, label: string): HTMLButtonElement | null {
  return (
    (Array.from(root.querySelectorAll('button')).find(
      (b) => (b.textContent ?? '').trim() === label,
    ) as HTMLButtonElement | undefined) ?? null
  )
}

beforeEach(() => {
  H.calls.length = 0
  H.fail = false
})

describe('内容审核确认防重（真挂载）', () => {
  it('确认前不发请求；在途时确认按钮禁用；失败回显服务端原文', async () => {
    H.fail = true
    const { host, app } = await mountView()

    // 打开审核抽屉：点待审行。
    const row = host.querySelector('[data-testid="content-review-row"]') as HTMLElement | null
    expect(row, '待审行未渲染').not.toBeNull()
    row!.click()
    for (let i = 0; i < 20; i++) {
      await Promise.resolve()
      await nextTick()
    }
    const comment = host.querySelector('#review-comment') as HTMLTextAreaElement | null
    expect(comment, '审核意见框未出现').not.toBeNull()
    comment!.value = '材料不全'
    comment!.dispatchEvent(new Event('input'))
    await nextTick()

    const approve = buttonByText(host, '通过')
    expect(approve, '通过按钮未出现').not.toBeNull()
    approve!.click()
    await nextTick()
    expect(H.calls, '确认之前不得发请求').toHaveLength(0)

    const confirm = buttonByText(host, '确认执行')
    expect(confirm, '确认框未出现').not.toBeNull()
    // 同一 tick 连点两次：DOM 尚未重渲染，若没有 reviewBusy 重入守卫会发两次请求。
    confirm!.click()
    confirm!.click()

    await expect
      .poll(() => H.calls.length, { timeout: 5000 })
      .toBe(1)

    // 失败：错误条显示服务端原文。
    await expect
      .poll(() => host.querySelector('[role="alert"]')?.textContent ?? '', { timeout: 5000 })
      .toContain('文档已被锁定')

    app.unmount()
    host.remove()
  })

  it('校验失败早退不得把 reviewBusy 永久锁死（t105 M4）', async () => {
    const { host, app } = await mountView()
    const row = host.querySelector('[data-testid="content-review-row"]') as HTMLElement | null
    expect(row, '待审行未渲染').not.toBeNull()
    row!.click()
    for (let i = 0; i < 20; i++) {
      await Promise.resolve()
      await nextTick()
    }
    const comment = host.querySelector('#review-comment') as HTMLTextAreaElement | null
    expect(comment, '审核意见框未出现').not.toBeNull()
    comment!.value = '材料不全'
    comment!.dispatchEvent(new Event('input'))
    await nextTick()
    buttonByText(host, '通过')!.click()
    await nextTick()
    // 确认前清空意见：review() 在 try 之前校验失败并早退。旧实现此时 busy 卡在 true。
    comment!.value = ''
    comment!.dispatchEvent(new Event('input'))
    await nextTick()
    buttonByText(host, '确认执行')!.click()
    await expect
      .poll(() => host.querySelector('[role="alert"]')?.textContent ?? '', { timeout: 5000 })
      .toContain('请填写审核意见')
    // 补回意见重试：旧实现被 busy 挡住，永远不再发请求。
    comment!.value = '材料不全'
    comment!.dispatchEvent(new Event('input'))
    await nextTick()
    buttonByText(host, '通过')!.click()
    await nextTick()
    buttonByText(host, '确认执行')!.click()
    await expect.poll(() => H.calls.length, { timeout: 5000 }).toBe(1)
    app.unmount()
    host.remove()
  })
})
