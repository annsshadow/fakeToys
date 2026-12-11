// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R528：文件空间下载入口（GET /file/assemble/control/file/{id}/download）。
 * 列表行与预览抽屉共用 downloadFile；下载走带鉴权的同源请求，
 * URL 前缀复用 api 客户端已配置的 base（main.ts 注入），不得裸跳转。
 * 反证：① 去掉 encodeURIComponent → ③ 失守；② 改用 window.open → ③ 失守；
 * ③ 删掉失败分支 writeError → ③ 失守。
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

function sliceFn(src: string, marker: string): string {
  const start = src.indexOf(marker)
  if (start < 0) return ''
  const rest = src.slice(start + marker.length)
  const next = /\n(?:async )?function \w+/.exec(rest)
  return marker + (next && next.index !== undefined ? rest.slice(0, next.index) : rest)
}
function downloadGuard(src: string): boolean {
  const base = sliceFn(src, 'function apiBaseUrl')
  const dl = sliceFn(src, 'async function downloadFile')
  return base.includes('(api as unknown as { base?: string }).base')
    && dl.includes("'/file/assemble/control/file/'")
    && dl.includes('encodeURIComponent(id)')
    && dl.includes("credentials: 'include'")
    && dl.includes("writeError.value = describeFailure('下载失败', error)")
    && !dl.includes('window.open')
    && !dl.includes('location.href')
}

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
  it('① 列表操作列：下载按钮在删除左侧且绑定 downloadFile', () => {
    const cell = /<td class="file-row-actions">[\s\S]*?<\/td>/.exec(VIEW_SRC)?.[0] ?? ''
    expect(cell, '未找到文件行操作列').not.toBe('')
    expect(cell).toContain('@click.stop="downloadFile(f)"')
    expect(cell, '删除入口不得丢失').toContain('@click.stop="askDeleteFile(f)"')
    expect(cell.indexOf('downloadFile(f)')).toBeLessThan(cell.indexOf('askDeleteFile(f)'))
  })

  it('② 预览抽屉：下载按钮复用同一 downloadFile', () => {
    const start = VIEW_SRC.indexOf('data-testid="content-file-preview"')
    expect(start).toBeGreaterThanOrEqual(0)
    const drawer = VIEW_SRC.slice(start, VIEW_SRC.indexOf('</div>', start))
    expect(drawer).toContain('@click="downloadFile()"')
    expect(drawer, '删除入口不得丢失').toContain('@click="askDeleteFile()"')
    expect(drawer.indexOf('downloadFile()')).toBeLessThan(drawer.indexOf('askDeleteFile()'))
  })

  it('③ 下载请求：复用 api base、编码 id、带 credentials、不裸跳转', () => {
    expect(downloadGuard(VIEW_SRC), '下载实现缺编码/鉴权/失败提示，或出现裸跳转').toBe(true)
    expect(VIEW_SRC, '视图不得再存一份 API 前缀字面量').not.toContain("'/oa4rust-api'")
    expect(MAIN_SRC, '入口仍是 baseUrl 的唯一注入点').toContain("api.setBase('/oa4rust-api')")
  })

  it('④ 反证：去掉编码、改用 window.open、删掉失败提示都必须失守', () => {
    const noEncode = VIEW_SRC.replace('encodeURIComponent(id)', 'id')
    expect(noEncode, '变异未发生').not.toBe(VIEW_SRC)
    expect(downloadGuard(noEncode), '去掉编码后守卫仍通过 = 断言无效').toBe(false)

    const viaWindowOpen = VIEW_SRC.replace('const response = await fetch(', 'window.open(')
    expect(viaWindowOpen, '变异未发生').not.toBe(VIEW_SRC)
    expect(downloadGuard(viaWindowOpen), '改用 window.open 后守卫仍通过 = 断言无效').toBe(false)

    const noErrorBranch = VIEW_SRC.replace("    writeError.value = describeFailure('下载失败', error)\n", '')
    expect(noErrorBranch, '变异未发生').not.toBe(VIEW_SRC)
    expect(downloadGuard(noErrorBranch), '删掉失败提示后守卫仍通过 = 断言无效').toBe(false)
  })

  it('⑤ 运行时：行内下载 → 带鉴权 GET → blob 落盘并提示', async () => {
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

  it('⑥ 运行时：文件 id 编码进 URL', async () => {
    H.files = [{ id: 'a b/c', name: '路径 文件.txt' }]
    const { host, app } = await mountView()
    rowDownload(host).click()
    await settle()
    expect(H.fetchCalls[0]?.url).toBe('/oa4rust-api/file/assemble/control/file/a%20b%2Fc/download')
    app.unmount(); host.remove()
  })

  it('⑦ 运行时：预览抽屉下载复用同一函数', async () => {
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

  it('⑧ 运行时：失败显示后端真实原因，不落盘不提示成功', async () => {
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

  it('⑨ 运行时：缺服务端 id 不发起请求并如实报错', async () => {
    H.files = [{ name: '无 ID 文件' }]
    const { host, app } = await mountView()
    rowDownload(host).click()
    await settle()
    expect(H.fetchCalls).toEqual([])
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('该文件没有服务端 ID，无法下载')
    app.unmount(); host.remove()
  })
})
