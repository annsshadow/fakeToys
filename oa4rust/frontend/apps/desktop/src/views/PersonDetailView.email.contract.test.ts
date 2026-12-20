// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t666：R143 的「PersonDetailView 渲染邮箱真值」从源码文本断言改为行为断言。
 *
 * 旧断言（R143.personDetailEmail.contract.test.ts 第 3 条的 PersonDetailView 一半）
 * 是从 .vue 源码里 indexOf 出 `textOrDash(detail.email)` 再 new Function 执行。
 * 这里改为真挂载组件（mock sdk / vue-query / vue-router），断言用户可见的「邮箱」行。
 *
 * 可证伪：把模板里的 detail.email 改成 detail.mobile → 本文件红。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  detail: {} as Record<string, unknown>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async () => ({ data: H.detail, type: 'success' })),
    post: vi.fn(async () => ({ data: H.detail, type: 'success' })),
    put: vi.fn(async () => ({ data: {}, type: 'success' })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '员工', roles: [] } } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
      })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ params: { id: 'p-1' } }),
}))

async function mountView() {
  const { default: View } = await import('./PersonDetailView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

/** 「邮箱」那一行的值（dt 的下一个兄弟 dd）。 */
function emailValue(host: HTMLElement): string {
  const dt = Array.from(host.querySelectorAll('dt')).find((d) => (d.textContent ?? '').trim() === '邮箱')
  if (!dt) throw new Error('详情页缺少「邮箱」行；实际文本=' + (host.textContent ?? '').slice(0, 300))
  return (dt.nextElementSibling?.textContent ?? '').trim()
}

beforeEach(() => {
  H.detail = {}
})

describe('t666 PersonDetailView 邮箱渲染（行为断言）', () => {
  it('后端给出 email 真值时渲染真值', async () => {
    H.detail = { name: '甲', email: 'user@example.com' }
    const { host, app } = await mountView()
    expect(emailValue(host)).toBe('user@example.com')
    app.unmount()
    host.remove()
  })

  it('缺 email 字段时兜底「—」', async () => {
    H.detail = { name: '甲' }
    const { host, app } = await mountView()
    expect(emailValue(host)).toBe('—')
    app.unmount()
    host.remove()
  })

  it('email 为 NULL 时兜底「—」', async () => {
    H.detail = { name: '甲', email: null }
    const { host, app } = await mountView()
    expect(emailValue(host)).toBe('—')
    app.unmount()
    host.remove()
  })
})
