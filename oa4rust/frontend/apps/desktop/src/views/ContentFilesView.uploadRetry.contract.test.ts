// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 文件上传：失败重试与在途防重。
 *
 * t105 M3 反证点：
 *  - 「重试」按钮若把 MouseEvent 直接传给 onUpload，永远走「请选择文件」分支；
 *  - 上传在途时文件输入未禁用，可以并发再传一份。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  uploads: [] as FormData[],
  uploadImpl: null as null | (() => Promise<unknown>),
}))

vi.mock('../../../../packages/apis/src/domainFacades', () => ({
  contentCenterService: {
    listFolders: vi.fn(async () => ({ type: 'success', data: [] })),
    listFiles: vi.fn(async () => ({ type: 'success', data: [] })),
    uploadFile: vi.fn((formData: FormData) => {
      H.uploads.push(formData)
      return H.uploadImpl ? H.uploadImpl() : Promise.resolve({ type: 'success', data: {} })
    }),
  },
  fileAdminService: {
    createFolder: vi.fn(),
    renameFolder: vi.fn(),
    removeFolder: vi.fn(),
    deleteFile: vi.fn(),
  },
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    base: '',
    get: vi.fn(async () => ({ type: 'success', data: [] })),
    post: vi.fn(async () => ({ type: 'success', data: {} })),
    put: vi.fn(async () => ({ type: 'success', data: {} })),
    delete: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  extractErrorMessage: (value: unknown) => {
    const payload = value as Record<string, unknown> | null
    return String(payload?.message ?? payload?.prompt ?? '')
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    Promise.resolve(opts.queryFn?.())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
      })
    return { data, error, isLoading, refetch: () => Promise.resolve() }
  },
}))

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./ContentFilesView.vue')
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

async function settle(n = 100): Promise<void> {
  for (let i = 0; i < n; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

function buttonByText(root: ParentNode, label: string): HTMLButtonElement | null {
  return (
    (Array.from(root.querySelectorAll('button')).find((b) => b.textContent?.trim() === label) as
      | HTMLButtonElement
      | undefined) ?? null
  )
}

function selectFile(input: HTMLInputElement, file: File): void {
  Object.defineProperty(input, 'files', { value: [file], configurable: true })
  input.dispatchEvent(new Event('change'))
}

beforeEach(() => {
  H.uploads.length = 0
  H.uploadImpl = null
})

describe('文件上传：失败重试与在途防重', () => {
  it('① 失败后「重试」重传同一文件，而不是把 MouseEvent 当文件', async () => {
    H.uploadImpl = () => Promise.reject(new Error('网络中断'))
    const { host, app } = await mountView()
    const input = host.querySelector('#content-upload-input') as HTMLInputElement
    expect(input, '上传输入框未渲染').not.toBeNull()
    selectFile(input, new File(['x'], 'a.txt', { type: 'text/plain' }))
    await settle()
    expect(H.uploads).toHaveLength(1)
    expect(host.textContent).toContain('上传失败')
    H.uploadImpl = () => Promise.resolve({ type: 'success', data: {} })
    const retry = buttonByText(host, '重试')
    expect(retry, '重试按钮未出现').not.toBeNull()
    retry!.click()
    await settle()
    expect(H.uploads).toHaveLength(2)
    expect(host.textContent).not.toContain('请选择文件')
    app.unmount()
    host.remove()
  })

  it('② 上传在途时输入框禁用，再次选择不会并发第二个上传', async () => {
    let release: ((value: unknown) => void) | null = null
    H.uploadImpl = () =>
      new Promise((resolve) => {
        release = resolve
      })
    const { host, app } = await mountView()
    const input = host.querySelector('#content-upload-input') as HTMLInputElement
    selectFile(input, new File(['x'], 'a.txt'))
    await settle()
    expect(input.disabled).toBe(true)
    selectFile(input, new File(['y'], 'b.txt'))
    await settle()
    expect(H.uploads).toHaveLength(1)
    release!({ type: 'success', data: {} })
    await settle()
    expect(input.disabled).toBe(false)
    app.unmount()
    host.remove()
  })
})
