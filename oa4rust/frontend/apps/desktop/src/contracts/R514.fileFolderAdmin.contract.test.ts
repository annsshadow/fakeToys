// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R514：文件空间目录「重命名」「删除」入口（POST /file/folder/update、POST /file/folder/remove）。
 *
 * t711：原 ①–④ 是源码字符串断言，现改为真挂载行为断言（jsdom + createApp，mock sdk/vue-query）：
 *  - ① 门面必须是 POST 且路径逐字正确 → 由 ⑤/⑥ 覆盖：真实点击后断言 H.calls 为
 *    `{ verb: 'post', path: '/file/folder/update', body: { id, name } }` /
 *    `{ verb: 'post', path: '/file/folder/remove', body: { id } }`；
 *  - ② 操作按钮与 folder-link 平级 → 由「② 目录操作按钮与 folder-link 平级」覆盖（DOM 包含关系）；
 *  - ③ 删除当前目录后复位根目录 → 由 ⑥ 覆盖（active 目录变为「根目录」）；
 *  - ④ 重命名成功后不重置选中 id → 由 ⑤ 覆盖（active 目录仍是原目录）。
 * 行为级反证：删掉 ContentFilesView.vue 删除分支里的 selectedFolderId 复位 → ⑥ 失守；
 * 把 folder-ops 嵌进 folder-link → ② 失守。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  folderList: [{ id: 'dir-1', name: '测试目录' }, { id: '0', name: '根目录' }] as Array<{ id: string; name: string }>,
  invalidated: [] as unknown[],
  writeError: '',
  pending: null as null | Promise<unknown>,
  resolvePending: null as null | ((value?: unknown) => void),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path.startsWith('/file/folder/list')) return Promise.resolve({ type: 'success', data: H.folderList })
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ verb: 'post', path, body })
      if (H.pending) return H.pending
      if (H.writeError) return Promise.reject(new Error(H.writeError))
      return Promise.resolve({ type: 'success', data: { value: true } })
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ verb: 'put', path, body })
      return Promise.resolve({ type: 'success', data: {} })
    },
    delete: (path: string) => {
      H.calls.push({ verb: 'delete', path })
      return Promise.resolve({ type: 'success', data: {} })
    },
    upload: () => Promise.resolve({ type: 'success', data: {} }),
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
  useQueryClient: () => ({ invalidateQueries: async (arg: any) => { H.invalidated.push(arg?.queryKey) } }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() }
}

async function mountView() {
  const { default: View } = await import('../views/ContentFilesView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await settle()
  return { host, app }
}

function folderLink(host: HTMLElement, label: string): HTMLButtonElement {
  const hit = Array.from(host.querySelectorAll('.folder-link')).find((b) => (b.textContent ?? '').includes(label)) as HTMLButtonElement | undefined
  if (!hit) throw new Error('未找到目录: ' + label)
  return hit
}

function folderOp(host: HTMLElement, label: string, action: '重命名' | '删除'): HTMLButtonElement {
  const hit = host.querySelector('button[aria-label="' + action + '目录「' + label + '」"]') as HTMLButtonElement | null
  if (!hit) throw new Error('未找到目录操作按钮: ' + action + ' ' + label)
  return hit
}

function dialogButton(text: string): HTMLButtonElement {
  const hit = Array.from(document.querySelectorAll('.o2-dialog button')).find((b) => (b.textContent ?? '').includes(text)) as HTMLButtonElement | undefined
  if (!hit) throw new Error('未找到对话框按钮: ' + text)
  return hit
}

beforeEach(() => {
  H.calls.length = 0
  H.invalidated.length = 0
  H.writeError = ''
  H.pending = null
  H.resolvePending = null
})

describe('R514 文件空间目录改名/删除', () => {
  it('② 目录操作按钮与 folder-link 平级（不嵌套）', async () => {
    const { host, app } = await mountView()
    const link = folderLink(host, '测试目录')
    const rename = folderOp(host, '测试目录', '重命名')
    const remove = folderOp(host, '测试目录', '删除')
    expect(link.contains(rename), '重命名按钮嵌进了 folder-link').toBe(false)
    expect(link.contains(remove), '删除按钮嵌进了 folder-link').toBe(false)
    const row = link.closest('.folder-row')
    expect(row?.contains(rename), '重命名按钮不在同一条目录行').toBe(true)
    expect(row?.contains(remove), '删除按钮不在同一条目录行').toBe(true)
    app.unmount(); host.remove()
  })

  it('⑤ 运行时：目录行重命名 → POST update（带 id/name）→ 成功提示，选中态保留', async () => {
    const { host, app } = await mountView()
    folderLink(host, '测试目录').click(); await settle()
    folderOp(host, '测试目录', '重命名').click(); await settle()
    const input = host.querySelector('#rename-folder-name') as HTMLInputElement
    expect(input).toBeTruthy()
    input.value = '新名称'
    input.dispatchEvent(new Event('input'))
    const save = Array.from(host.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === '保存名称') as HTMLButtonElement
    save.click(); await settle()
    expect(document.querySelector('.o2-dialog__title')?.textContent).toContain('重命名文件夹')
    expect(document.querySelector('.o2-dialog__message')?.textContent).toContain('测试目录')
    expect(document.querySelector('.o2-dialog__message')?.textContent).toContain('新名称')
    dialogButton('确认重命名').click(); await settle()
    expect(H.calls).toEqual([{ verb: 'post', path: '/file/folder/update', body: { id: 'dir-1', name: '新名称' } }])
    expect(host.textContent).toContain('文件夹已重命名：新名称')
    expect(host.querySelector('.folder-link.active')?.textContent ?? '').toContain('测试目录')
    app.unmount(); host.remove()
  })

  it('⑥ 运行时：删除当前目录 → POST remove → 复位根目录并刷新', async () => {
    const { host, app } = await mountView()
    folderLink(host, '测试目录').click(); await settle()
    folderOp(host, '测试目录', '删除').click(); await settle()
    expect(document.querySelector('.o2-dialog__message')?.textContent).toContain('目录内文件不会被删除')
    dialogButton('确认删除').click(); await settle()
    expect(H.calls).toEqual([{ verb: 'post', path: '/file/folder/remove', body: { id: 'dir-1' } }])
    expect(H.invalidated.some((k) => JSON.stringify(k).includes('r8')), '成功后未刷新').toBe(true)
    expect(host.querySelector('.folder-link.active')?.textContent ?? '').toContain('根目录')
    app.unmount(); host.remove()
  })

  it('⑦ 运行时：403 原文透传并置禁用态', async () => {
    const { host, app } = await mountView()
    H.writeError = 'Forbidden: 无权操作该目录'
    folderOp(host, '根目录', '删除').click(); await settle()
    dialogButton('确认删除').click(); await settle()
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('删除文件夹失败：Forbidden: 无权操作该目录')
    expect(folderOp(host, '根目录', '删除').disabled).toBe(true)
    app.unmount(); host.remove()
  })

  it('⑧ 运行时：404 原文透传且不禁用', async () => {
    const { host, app } = await mountView()
    H.writeError = '目录不存在：404'
    folderOp(host, '根目录', '删除').click(); await settle()
    dialogButton('确认删除').click(); await settle()
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('删除文件夹失败：目录不存在：404')
    expect(folderOp(host, '根目录', '删除').disabled).toBe(false)
    app.unmount(); host.remove()
  })

  it('⑨ 运行时：busy 期间重复确认不重复提交', async () => {
    const { host, app } = await mountView()
    H.pending = new Promise((res) => { H.resolvePending = res })
    folderOp(host, '测试目录', '删除').click(); await settle()
    const confirmBtn = dialogButton('确认删除')
    confirmBtn.click(); await settle()
    confirmBtn.click(); await settle()
    expect(H.calls.length).toBe(1)
    H.resolvePending?.({ type: 'success', data: { value: true } })
    H.pending = null
    await settle()
    app.unmount(); host.remove()
  })
})
