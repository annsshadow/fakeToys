// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t976：个人中心「个人签名」拉取失败不再静默。
 *
 * 修前 Personal.vue 的签名 useQuery 只解构 data，失败时 error 被丢弃、watch 把
 * signature 置空串，用户看到空白 textarea，与「没设置签名」不可分，且无重试入口。
 * 本测试真挂载 Personal.vue，覆盖三态：
 *   ① 失败 → 签名区出现 role=alert 错误卡（含原因与「重试」）；
 *   ② 点重试 → 重新拉取成功 → 错误卡消失、签名渲染进 textarea；
 *   ③ 成功 → 不出现错误卡（防误报对照）。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  sigAttempts: 0,
  sigFailFirst: true,
  sigValue: 'SAVED_SIGNATURE',
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path === '/person/signature/list') {
        H.sigAttempts++
        if (H.sigFailFirst && H.sigAttempts === 1) return Promise.reject(new Error('网络中断'))
        return Promise.resolve({ type: 'success', data: { signatures: [{ id: 'x', name: 'SIG', value: H.sigValue }] } })
      }
      if (path === '/personal/info') return Promise.resolve({ type: 'success', data: { name: 'admin', mobile: '', email: '' } })
      if (path.startsWith('/person/empower/list')) return Promise.resolve({ type: 'success', data: [], count: 0 })
      return Promise.resolve({ type: 'success', data: [] })
    },
    put: () => Promise.resolve({ type: 'success', data: {} }),
    post: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
  },
}))

vi.mock('../utils/toast', () => ({ toast: { success: () => {}, error: () => {} } }))
vi.mock('../utils/localPrompt', () => ({ LocalPromptHost: { name: 'LocalPromptHost', template: '<div />' } }))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({
    state: { user: { name: 'admin', unique: 'u-t976', mobile: '', email: '' } },
    init: () => Promise.resolve(),
  }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useMutation: () => ({ mutate: () => {} }),
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountPersonal(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./Personal.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await settle()
  return { host, app }
}

function sigCard(host: HTMLElement): HTMLElement {
  return host.querySelector('[data-testid="personal-signature"]') as HTMLElement
}

beforeEach(() => {
  H.sigAttempts = 0
  H.sigFailFirst = true
  H.sigValue = 'SAVED_SIGNATURE'
})
afterEach(() => { document.body.innerHTML = '' })

describe('个人中心签名加载失败提示与重试（t976 行为断言）', () => {
  it('签名加载失败 → 签名区出现 role=alert 错误卡（含原因与重试）', async () => {
    const { host, app } = await mountPersonal()
    const card = sigCard(host)
    expect(card, '签名卡应渲染').not.toBeNull()
    const err = card.querySelector('[role="alert"]')
    expect(err, '失败时签名区应出现错误卡，不得静默空白').not.toBeNull()
    expect(err!.textContent ?? '').toContain('签名加载失败')
    expect(err!.textContent ?? '').toContain('网络中断')
    expect(err!.querySelector('button')?.textContent ?? '').toContain('重试')
    expect(H.sigAttempts).toBeGreaterThanOrEqual(1)
    app.unmount()
  })

  it('点重试 → 重新拉取成功 → 错误卡消失、签名渲染到 textarea', async () => {
    const { host, app } = await mountPersonal()
    const card = sigCard(host)
    expect(card.querySelector('[role="alert"]')).not.toBeNull()
    const before = H.sigAttempts
    const btn = card.querySelector('[role="alert"] button') as HTMLButtonElement
    btn.click()
    await settle()
    expect(H.sigAttempts).toBe(before + 1)
    expect(card.querySelector('[role="alert"]')).toBeNull()
    const textarea = card.querySelector('textarea') as HTMLTextAreaElement
    expect(textarea.value).toBe(H.sigValue)
    app.unmount()
  })

  it('签名加载成功 → 不出现错误卡（防误报对照）', async () => {
    H.sigFailFirst = false
    const { host, app } = await mountPersonal()
    expect(sigCard(host).querySelector('[role="alert"]')).toBeNull()
    app.unmount()
  })
})
