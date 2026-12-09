// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R503：文件空间上传按选中目录传 folderId（后端 t47 已支持 folderId）。
 * 反证：把受守卫的 append 改成无条件 append 后，① 的守卫断言与 ③ 的根目录运行时断言都会失败。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  uploads: [] as FormData[],
  uploadError: '',
  folders: [{ id: 'dir-1', name: '测试目录' }, { id: '0', name: '根目录' }] as Array<{ id: string; name: string }>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.startsWith('/file/folder/list')) return Promise.resolve({ type: 'success', data: H.folders })
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: () => Promise.resolve({ type: 'success', data: {} }),
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
    upload: (_path: string, form: FormData) => {
      H.uploads.push(form)
      if (H.uploadError) return Promise.reject(new Error(H.uploadError))
      return Promise.resolve({ type: 'success', data: {} })
    },
  },
  useSession: () => ({ state: { user: null } }),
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

const VIEW_SRC = readFileSync(resolve(import.meta.dirname, 'ContentFilesView.vue'), 'utf8')
const GUARDED_APPEND = "if (selectedFolderId.value !== '0') formData.append('folderId', selectedFolderId.value)"

function hasGuardedFolderAppend(src: string): boolean {
  return src.includes(GUARDED_APPEND)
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

function folderButton(host: HTMLElement, label: string): HTMLButtonElement {
  const buttons = Array.from(host.querySelectorAll('.folder-list button')) as HTMLButtonElement[]
  const hit = buttons.find((b) => (b.textContent ?? '').includes(label))
  if (!hit) throw new Error('未找到目录按钮: ' + label)
  return hit
}

async function pickFile(host: HTMLElement, name: string): Promise<void> {
  const input = host.querySelector('#content-upload-input') as HTMLInputElement
  const file = new File(['hello'], name, { type: 'text/plain' })
  Object.defineProperty(input, 'files', { value: [file], configurable: true })
  input.dispatchEvent(new Event('change'))
  await settle()
}

beforeEach(() => { H.uploads.length = 0; H.uploadError = '' })

describe('R503 文件空间：上传按选中目录传 folderId', () => {
  it('① 源码：受根目录判断守卫的 folderId append 存在；反证变异体上守卫断言为 false', () => {
    expect(hasGuardedFolderAppend(VIEW_SRC), '未把选中目录传给后端').toBe(true)
    const mutant = VIEW_SRC.replace(GUARDED_APPEND, "formData.append('folderId', selectedFolderId.value)")
    expect(mutant, '变异未发生').not.toBe(VIEW_SRC)
    expect(hasGuardedFolderAppend(mutant), '去掉根目录判断后守卫仍通过 = 断言无效').toBe(false)
  })

  it('② 选中子目录上传：FormData 带 folderId=dir-1，成功文案含真实目录名', async () => {
    const { host, app } = await mountView()
    folderButton(host, '测试目录').click()
    await settle()
    await pickFile(host, '报告.txt')
    expect(H.uploads.length).toBe(1)
    expect(H.uploads[0].get('folderId')).toBe('dir-1')
    expect(H.uploads[0].get('file')).toBeTruthy()
    expect(host.textContent).toContain('已上传到「测试目录」：报告.txt')
    app.unmount(); host.remove()
  })

  it('③ 根目录上传：FormData 不含 folderId，成功文案仍是根目录', async () => {
    const { host, app } = await mountView()
    await pickFile(host, '根文件.txt')
    expect(H.uploads.length).toBe(1)
    expect(H.uploads[0].get('folderId')).toBeNull()
    expect(host.textContent).toContain('已上传到根目录：根文件.txt')
    app.unmount(); host.remove()
  })

  it('④ 失败透传：404 显示后端原文且不置禁用；403 显示原文并置禁用态', async () => {
    const { host, app } = await mountView()
    H.uploadError = '目录不存在：404'
    await pickFile(host, 'a.txt')
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('目录不存在：404')
    expect((host.querySelector('#content-upload-input') as HTMLInputElement).disabled).toBe(false)
    H.uploadError = 'Forbidden: 无权访问该目录'
    await pickFile(host, 'b.txt')
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('Forbidden: 无权访问该目录')
    expect((host.querySelector('#content-upload-input') as HTMLInputElement).disabled).toBe(true)
    app.unmount(); host.remove()
  })
})
