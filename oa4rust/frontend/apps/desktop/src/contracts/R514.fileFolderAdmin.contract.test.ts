// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R514：文件空间目录「重命名」「删除」入口（POST /file/folder/update、POST /file/folder/remove）。
 * 反证：① 门面方法改成 PUT → ① 失守；② 把目录操作按钮嵌进 <button class="folder-link"> → ② 失守；
 * ③ 删掉删除后的 selectedFolderId 复位 → ③ 失守；④ 重命名分支重置选中 id → ④ 失守。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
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

const VDIR = import.meta.dirname
const VIEW_SRC = readFileSync(resolve(VDIR, '../views/ContentFilesView.vue'), 'utf8')
const FACADE_SRC = readFileSync(resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')

function facadeGuard(src: string): boolean {
  return src.includes('renameFolder: (body: { id: string; name: string }) =>')
    && src.includes("guardEnvelope(api.post('/file/folder/update', body))")
    && src.includes('removeFolder: (folderId: string) =>')
    && src.includes("guardEnvelope(api.post('/file/folder/remove', { id: folderId }))")
}
function folderOpsSiblingGuard(src: string): boolean {
  const linkStart = src.indexOf('class="folder-link"')
  if (linkStart < 0) return false
  const linkClose = src.indexOf('</button>', linkStart)
  if (linkClose < 0) return false
  const linkSpan = src.slice(linkStart, linkClose)
  const afterLink = src.slice(linkClose)
  const liEnd = afterLink.indexOf('</li>')
  if (liEnd < 0) return false
  const liTail = afterLink.slice(0, liEnd)
  return !linkSpan.includes('folder-ops') && !linkSpan.includes('重命名') && !linkSpan.includes('删除')
    && liTail.includes('folder-ops') && liTail.includes('重命名') && liTail.includes('删除')
}
function branchSource(src: string, marker: string): string {
  const fn = src.slice(src.indexOf('async function runWrite'))
  const start = fn.indexOf(marker)
  if (start < 0) return ''
  const rest = fn.slice(start)
  const end = rest.indexOf('} else')
  return end >= 0 ? rest.slice(0, end) : rest
}
function deleteResetGuard(src: string): boolean {
  return branchSource(src, "kind === 'folderDelete'").includes("if (selectedFolderId.value === folderId) selectedFolderId.value = '0'")
}
function renameKeepsSelectionGuard(src: string): boolean {
  const branch = branchSource(src, "kind === 'rename'")
  return branch.includes('cancelRename()') && !branch.includes('selectedFolderId.value =')
}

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
  it('① 门面：renameFolder/removeFolder 均为 POST 且路径逐字正确；改成 PUT 必须失守', () => {
    expect(facadeGuard(FACADE_SRC), '门面缺 renameFolder/removeFolder 或不是 POST 指定路径').toBe(true)
    const mutant = FACADE_SRC.replace("api.post('/file/folder/update'", "api.put('/file/folder/update'")
    expect(mutant, '变异未发生').not.toBe(FACADE_SRC)
    expect(facadeGuard(mutant), '改成 PUT 后守卫仍通过 = 断言无效').toBe(false)
    const mutant2 = FACADE_SRC.replace("api.post('/file/folder/remove'", "api.put('/file/folder/remove'")
    expect(mutant2, '变异未发生').not.toBe(FACADE_SRC)
    expect(facadeGuard(mutant2), 'remove 改成 PUT 后守卫仍通过 = 断言无效').toBe(false)
  })

  it('② 目录行：重命名/删除按钮与 folder-link 平级（不嵌套）；嵌套后必须失守', () => {
    expect(folderOpsSiblingGuard(VIEW_SRC), '目录操作按钮缺失或嵌套在 folder-link 内').toBe(true)
    const opsMatch = /<span class="folder-ops">[\s\S]*?<\/span>/.exec(VIEW_SRC)
    const ops = opsMatch ? opsMatch[0] : ''
    expect(ops, '未找到目录操作区').not.toBe('')
    const withoutOps = VIEW_SRC.replace(ops, '')
    const linkClose = withoutOps.indexOf('</button>', withoutOps.indexOf('class="folder-link"'))
    const nested = withoutOps.slice(0, linkClose) + ops + withoutOps.slice(linkClose)
    expect(folderOpsSiblingGuard(nested), '按钮嵌进 folder-link 后守卫仍通过 = 断言无效').toBe(false)
  })

  it('③ 删除当前目录后复位根目录；删掉复位必须失守', () => {
    expect(deleteResetGuard(VIEW_SRC), '缺少删除后的 selectedFolderId 复位').toBe(true)
    const mutant = VIEW_SRC.replace("      if (selectedFolderId.value === folderId) selectedFolderId.value = '0'\n", '')
    expect(mutant, '变异未发生').not.toBe(VIEW_SRC)
    expect(deleteResetGuard(mutant), '删掉复位后守卫仍通过 = 断言无效').toBe(false)
  })

  it('④ 重命名成功后不重置选中 id；重置必须失守', () => {
    expect(renameKeepsSelectionGuard(VIEW_SRC), '重命名分支缺少 cancelRename 或改了选中 id').toBe(true)
    const mutant = VIEW_SRC.replace("      cancelRename()\n", "      cancelRename()\n      selectedFolderId.value = '0'\n")
    expect(mutant, '变异未发生').not.toBe(VIEW_SRC)
    expect(renameKeepsSelectionGuard(mutant), '重命名后重置选中 id 仍通过 = 断言无效').toBe(false)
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
