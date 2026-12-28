// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R528：文件空间下载入口（GET /file/assemble/control/file/{id}/download）。
 * 列表行与预览抽屉共用 downloadFile；下载走带鉴权的同源请求，
 * URL 前缀复用 api 客户端已配置的 base（main.ts 注入），不得裸跳转。
 *
 * 断言口径（2026-12-20 去文本化，见 note 111）：
 * - ①② 由真挂载后的 DOM 顺序断言承担；绑定/复用由 ⑤⑦ 真点击覆盖。
 * - ③ 编码/鉴权/失败提示/不裸跳转已由 ⑤⑥⑧ 运行时断言覆盖；仅保留两条
 *   不可行为化的架构断言并写明理由（见 it③ 内注释）。
 * - 原 it④「内置 mutate 反证元测试」已删除：它对源码字符串做 replace 再断言
 *   守卫变红，属文本断言而非行为断言；覆盖者 = 外部注入证明（见 note 111
 *   的「注入证明」段，改坏真实 downloadFile 行为→运行时用例精确变红→SHA 还原）。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick, ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  files: [] as Array<Record<string, unknown>>,
  fetchCalls: [] as Array<{ url: string; init?: RequestInit }>,
  fetchResponse: null as any,
  downloads: [] as Array<{ name: string; size: number }>,
}))

vi.mock('../utils/download', () => ({
  downloadBlob: (blob: Blob, filename: string) => {
    H.downloads.push({ name: filename, size: blob.size })
  },
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    base: '/oa4rust-api',
    get: (path: string) => {
      if (path.startsWith('/file/folder/list')) return Promise.resolve({ type: 'success', data: [{ id: '0', name: '根目录' }] })
      if (path.startsWith('/file/assemble/control/file/list')) return Promise.resolve({ type: 'success', data: H.files })
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
    resolveDownloadUrl: (path: string) => '/oa4rust-api' + path,
  },
  ApiError: class ApiError extends Error {
    constructor(message: string, public status = 0, public payload?: unknown) {
      super(message)
      this.name = 'ApiError'
    }
  },
  extractErrorMessage: (payload: any) => (payload && typeof payload === 'object' ? String(payload.message ?? payload.error ?? '') : ''),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      if (opts.enabled && opts.enabled.value === false) return
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e } finally { isLoading.value = false }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useQueryClient: () => ({ invalidateQueries: async () => {} }),
}))

const VDIR = import.meta.dirname
const VIEW_SRC = readFileSync(resolve(VDIR, 'ContentFilesView.vue'), 'utf8')
const MAIN_SRC = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')

function fakeResponse(init: { ok?: boolean; status?: number; text?: string; blob?: Blob } = {}): any {
  return {
    ok: init.ok ?? true,
    status: init.status ?? 200,
    text: async () => init.text ?? '',
    blob: async () => init.blob ?? new Blob(['abc'], { type: 'application/pdf' }),
  }
}

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() }
}
async function mountView() {
  const { default: View } = await import('./ContentFilesView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await settle()
  return { host, app }
}
function rowDownload(host: HTMLElement): HTMLButtonElement {
  const cell = host.querySelector('.file-row-actions')
  const hit = Array.from(cell?.querySelectorAll('button') ?? []).find((b) => (b.textContent ?? '').trim() === '下载') as HTMLButtonElement | undefined
  if (!hit) throw new Error('未找到文件行下载按钮')
  return hit
}
function drawerDownload(host: HTMLElement): HTMLButtonElement {
  const drawer = host.querySelector('[data-testid="content-file-preview"]')
  const hit = Array.from(drawer?.querySelectorAll('button') ?? []).find((b) => (b.textContent ?? '').trim() === '下载') as HTMLButtonElement | undefined
  if (!hit) throw new Error('未找到预览抽屉下载按钮')
  return hit
}
function buttonLabels(root: Element | null): string[] {
  return Array.from(root?.querySelectorAll('button') ?? []).map((b) => (b.textContent ?? '').trim())
}

beforeEach(() => {
  H.files = [{ id: 'f-1', name: '报价单.pdf', size: '12 KB', updateTime: '2026-12-10 10:00:00' }]
  H.fetchCalls.length = 0
  H.downloads.length = 0
  H.fetchResponse = fakeResponse()
  vi.stubGlobal('fetch', vi.fn(async (url: unknown, init?: RequestInit) => {
    H.fetchCalls.push({ url: String(url), init })
    return H.fetchResponse
  }))
})
afterEach(() => { vi.unstubAllGlobals() })

describe('R528 文件空间下载入口', () => {
  it('① 列表操作列：下载按钮在删除左侧', async () => {
    const { host, app } = await mountView()
    const labels = buttonLabels(host.querySelector('.file-row-actions'))
    expect(labels, '下载与删除入口都应在操作列').toContain('下载')
    expect(labels).toContain('删除')
    expect(labels.indexOf('下载'), '下载须在删除左侧').toBeLessThan(labels.indexOf('删除'))
    app.unmount(); host.remove()
  })

  it('② 预览抽屉：下载按钮在删除左侧', async () => {
    const { host, app } = await mountView()
    ;(host.querySelector('[data-testid="content-file-row"]') as HTMLElement).click()
    await settle()
    const labels = buttonLabels(host.querySelector('[data-testid="content-file-preview"]'))
    expect(labels, '下载与删除入口都应在抽屉').toContain('下载')
    expect(labels).toContain('删除该文件')
    expect(labels.indexOf('下载'), '下载须在删除左侧').toBeLessThan(labels.indexOf('删除该文件'))
    app.unmount(); host.remove()
  })

  it('③ 架构约束（不可行为化，保留源码断言）：base 唯一注入点、视图不硬编码前缀', () => {
    // 为什么仍保留源码断言：这两条表达的是「配置来源唯一性」，不是可见行为。
    // - main.ts 不在 mountView 的挂载范围，运行时无法从视图行为反推 setBase 由谁调用；
    // - 视图若硬编码一份前缀，⑤⑥⑦ 的 URL 断言仍会通过（值相同），行为层无法区分。
    // 故保留最小文本断言。其余语义（编码/鉴权/失败提示/不裸跳转）已由 ⑤⑥⑧ 运行时覆盖，
    // 原 downloadGuard(VIEW_SRC) 文本断言与 it④ 反证元测试一并删除。
    expect(VIEW_SRC, '视图不得再存一份 API 前缀字面量').not.toContain("'/oa4rust-api'")
    expect(MAIN_SRC, '入口仍是 baseUrl 的唯一注入点').toContain("api.setBase('/oa4rust-api')")
  })

  it('④ 运行时：行内下载 → 带鉴权 GET → blob 落盘并提示', async () => {
    const { host, app } = await mountView()
    rowDownload(host).click()
    await settle()
    expect(H.fetchCalls).toHaveLength(1)
    expect(H.fetchCalls[0].url).toBe('/oa4rust-api/file/assemble/control/file/f-1/download')
    expect(H.fetchCalls[0].init?.credentials).toBe('include')
    expect(H.downloads).toEqual([{ name: '报价单.pdf', size: 3 }])
    expect(host.querySelector('[role="status"]')?.textContent).toContain('已开始下载：报价单.pdf')
    expect(rowDownload(host).disabled).toBe(false)
    app.unmount(); host.remove()
  })

  it('⑤ 运行时：文件 id 编码进 URL', async () => {
    H.files = [{ id: 'a b/c', name: '路径 文件.txt' }]
    const { host, app } = await mountView()
    rowDownload(host).click()
    await settle()
    expect(H.fetchCalls[0]?.url).toBe('/oa4rust-api/file/assemble/control/file/a%20b%2Fc/download')
    app.unmount(); host.remove()
  })

  it('⑥ 运行时：预览抽屉下载复用同一函数', async () => {
    const { host, app } = await mountView()
    ;(host.querySelector('[data-testid="content-file-row"]') as HTMLElement).click()
    await settle()
    drawerDownload(host).click()
    await settle()
    expect(H.fetchCalls).toHaveLength(1)
    expect(H.fetchCalls[0].url).toBe('/oa4rust-api/file/assemble/control/file/f-1/download')
    expect(H.downloads.map((d) => d.name)).toEqual(['报价单.pdf'])
    app.unmount(); host.remove()
  })

  it('⑦ 运行时：失败显示后端真实原因，不落盘不提示成功', async () => {
    H.fetchResponse = fakeResponse({ ok: false, status: 403, text: JSON.stringify({ type: 'error', message: '无权下载该文件' }) })
    const { host, app } = await mountView()
    rowDownload(host).click()
    await settle()
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('下载失败：无权下载该文件')
    expect(H.downloads).toEqual([])
    expect(host.querySelector('[role="status"]')).toBeNull()
    expect(rowDownload(host).disabled, '403 后应进入禁用态').toBe(true)
    app.unmount(); host.remove()
  })

  it('⑧ 运行时：缺服务端 id 不发起请求并如实报错', async () => {
    H.files = [{ name: '无 ID 文件' }]
    const { host, app } = await mountView()
    rowDownload(host).click()
    await settle()
    expect(H.fetchCalls).toEqual([])
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('该文件没有服务端 ID，无法下载')
    app.unmount(); host.remove()
  })
})
