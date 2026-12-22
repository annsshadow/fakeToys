// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R44/R488 内容中心写入口契约：栏目维护（建/改/删）与文件空间（建目录/上传/删文件）
 * 全走门面已注册路由，视图二次确认、失败原文、成功刷新，且不直连 api。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const VDIR = import.meta.dirname
const CHANNELS = readFileSync(resolve(VDIR, 'ContentChannelsView.vue'), 'utf8')
const FILES = readFileSync(resolve(VDIR, 'ContentFilesView.vue'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')

const calls: Array<{ verb: string; path: string; body?: unknown }> = []
const H = {
  folders: [{ id: 'dir-1', name: '测试目录' }, { id: '0', name: '根目录' }],
  files: [{ id: 'file-1', name: 'a.json', updateTime: '2026-12-03 09:20:00' }],
  uploads: [] as FormData[],
  invalidated: [] as unknown[],
}
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (p: string) => {
      calls.push({ verb: 'get', path: p })
      if (p.startsWith('/file/folder/list')) {
        return Promise.resolve({ type: 'success', data: H.folders })
      }
      if (p.startsWith('/file/assemble/control/file/list')) {
        return Promise.resolve({ type: 'success', data: { data: H.files, total: H.files.length } })
      }
      return Promise.resolve({ data: {} })
    },
    post: (p: string, b?: unknown) => { calls.push({ verb: 'post', path: p, body: b }); return Promise.resolve({ data: {} }) },
    put: (p: string, b?: unknown) => { calls.push({ verb: 'put', path: p, body: b }); return Promise.resolve({ data: {} }) },
    delete: (p: string) => { calls.push({ verb: 'delete', path: p }); return Promise.resolve({ type: 'success', data: {} }) },
    upload: (p: string, f: FormData) => {
      calls.push({ verb: 'upload', path: p })
      H.uploads.push(f)
      return Promise.resolve({ type: 'success', data: { id: 'up-1', name: 'up.txt' } })
    },
  },
  useSession: () => ({ state: { user: null } }),
}))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<unknown>(null)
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
  useQueryClient: () => ({
    invalidateQueries: async (arg: any) => { H.invalidated.push(arg?.queryKey) },
  }),
}))
beforeEach(() => {
  calls.length = 0
  H.uploads.length = 0
  H.invalidated.length = 0
})

describe('R44/R488 内容写入口：栏目维护 + 文件空间', () => {
  it('1 栏目门面三方法命中已注册路由，id 真编码、body 原样透传', async () => {
    const facade = await import(FACADE)
    const svc = facade.columnAdminService as any
    await svc.createColumn({ name: '公告', sortOrder: 1 })
    await svc.updateColumn('c 1', { name: '公告2' })
    await svc.deleteColumn('c/1')
    expect(calls).toEqual([
      { verb: 'post', path: '/cms/core/entity/column/create', body: { name: '公告', sortOrder: 1 } },
      { verb: 'put', path: '/cms/core/entity/column/save/c%201', body: { name: '公告2' } },
      { verb: 'delete', path: '/cms/core/entity/column/delete/c%2F1' },
    ])
    // 保留源码判据：顶层装配对象 `apis` 不对外导出，运行时拿不到它，无法断言身份。
    expect(FACADE_SRC, '顶层键 columnAdmin 未追加').toContain('columnAdmin: columnAdminService')
  })

  it('2 文件空间门面两方法命中已注册路由（上传已由 t384 删除，见 deadWrappersRemoved）', async () => {
    const facade = await import(FACADE)
    const svc = facade.fileAdminService as any
    await svc.createFolder({ name: '资料', superior: 'f-1' })
    // uploadFile 已被 t384 删除，deadWrappersRemoved.contract.test.ts 断言它 undefined；
    // 文件视图的真实上传路径由本文件第 4 条用例覆盖。
    expect(svc.uploadFile, 'uploadFile 应已删除').toBeUndefined()
    await svc.deleteFile('f 1')
    expect(calls).toEqual([
      { verb: 'post', path: '/file/folder/create', body: { name: '资料', superior: 'f-1' } },
      { verb: 'delete', path: '/file/assemble/control/file/f%201' },
    ])
    expect(FACADE_SRC, '顶层键 fileAdmin 未追加').toContain('fileAdmin: fileAdminService')
    // 「不得新增第二处 Object.assign」是结构计数，运行时看不到调用次数 ⇒ 保留源码判据。
    expect([...FACADE_SRC.matchAll(/Object\.assign\(apis,/g)].length, '不得新增顶层 Object.assign').toBe(1)
  })

  it('3 栏目视图：三区块锚点保留 + 写入口走门面 + 二次确认 + 失败原文 + 成功刷新', () => {
    for (const anchor of [
      '<section class="o2-card overview-section" role="region" aria-label="栏目概览">',
      '<section class="o2-card list-section" role="region" aria-label="栏目列表">',
      '<section class="o2-card back-section" role="region" aria-label="返回内容中心">',
    ]) expect(CHANNELS, 'R31 区块锚点被破坏: ' + anchor).toContain(anchor)
    expect(CHANNELS, '视图直连 api').not.toMatch(/\bapi\.(get|post|put|delete|patch)\(/)
    expect(CHANNELS).toContain('columnAdminService.createColumn(')
    expect(CHANNELS).toContain('columnAdminService.updateColumn(')
    expect(CHANNELS).toContain('columnAdminService.deleteColumn(')
    expect(CHANNELS, '缺二次确认').toContain('<ConfirmDialog')
    expect(CHANNELS, 't581: prop 级注入证明裸标签断言不够').toContain('@cancel="cancelWrite"')
    expect(CHANNELS, '缺 busy 防重入').toContain('if (busy.value) return')
    expect(CHANNELS, '失败未保留后端原文').toContain("describeFailure('栏目写入失败', error)")
    expect(CHANNELS, '成功后未刷新服务器权威态').toContain("qc.invalidateQueries({ queryKey: ['r31', 'content', 'channels'] })")
    expect(CHANNELS, '不得伪造成功文案').not.toMatch(/操作成功|保存成功/)
    expect(CHANNELS, '403 未置禁用态').toContain(':disabled="busy || forbidden')
    expect(CHANNELS, '403 未识别').toContain('if (isForbiddenError(error)) forbidden.value = true')
  })

  it('4 文件视图：写入口走门面 + 上传落点如实提示根目录 + 删除二次确认 + 成功刷新', () => {
    expect(FILES, '视图直连 api').not.toMatch(/\bapi\.(get|post|put|delete|patch)\(/)
    expect(FILES).toContain('fileAdminService.createFolder(')
    expect(FILES).toContain('fileAdminService.deleteFile(')
    expect(FILES).toContain('contentCenterService.uploadFile(')
    expect(FILES, '上传提示未随选中目录').toContain('选择后自动上传到{{ uploadTargetLabel }}')
    expect(FILES, '未把选中目录传给后端').toContain("formData.append('folderId', selectedFolderId.value)")
    expect(FILES, '根目录时不应传 folderId').toContain("if (selectedFolderId.value !== '0') formData.append('folderId'")
    expect(FILES, '缺二次确认').toContain('<ConfirmDialog')
    expect(FILES, '缺 busy 防重入').toContain('if (busy.value) return')
    expect(FILES, '失败未保留后端原文').toContain("describeFailure(kind === 'folder' ? '新建文件夹失败' : '删除文件失败', error)")
    expect(FILES, '成功后未刷新服务器权威态').toContain("qc.invalidateQueries({ queryKey: ['r8', 'content'] })")
    expect(FILES, '缺文件行内删除').toContain('@click.stop="askDeleteFile(f)"')
    expect(FILES, '403 未置禁用态').toContain(':disabled="busy || forbidden')
    expect(FILES, '403 未识别').toContain('if (isForbiddenError(error)) forbidden.value = true')
  })

  it('5 文件夹重命名/删除：门面 POST 已注册路径 + 视图入口', async () => {
    const facade = await import(FACADE)
    const svc = facade.fileAdminService as any
    await svc.renameFolder({ id: 'd 1', name: '新名' })
    await svc.removeFolder('d/2')
    expect(calls).toEqual([
      { verb: 'post', path: '/file/folder/update', body: { id: 'd 1', name: '新名' } },
      { verb: 'post', path: '/file/folder/remove', body: { id: 'd/2' } },
    ])
    expect(FACADE_SRC, '门面缺 /file/folder/update 字面量').toContain('/file/folder/update')
    expect(FACADE_SRC, '门面缺 /file/folder/remove 字面量').toContain('/file/folder/remove')
    expect(FILES, '目录重命名未走门面').toContain('fileAdminService.renameFolder(')
    expect(FILES, '目录删除未走门面').toContain('fileAdminService.removeFolder(')
  })
})

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

function pickFile(input: HTMLInputElement, name: string): void {
  Object.defineProperty(input, 'files', {
    value: [new File(['x'], name, { type: 'text/plain' })],
    configurable: true,
  })
  input.dispatchEvent(new Event('change'))
}

describe('R488 文件视图写入口（行为）', () => {
  it('上传落点随选中目录、删除二次确认后真发并刷新', async () => {
    const { default: View } = await import('./ContentFilesView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.mount(host)
    await settle()
    try {
      const input = host.querySelector('input[type="file"]') as HTMLInputElement
      expect(input).not.toBeNull()

      pickFile(input, 'a.txt')
      await settle(50)
      expect(H.uploads).toHaveLength(1)
      expect(H.uploads[0].get('folderId'), '根目录不该传 folderId').toBeNull()

      const folder = Array.from(host.querySelectorAll('.folder-link')).find((node) =>
        (node.textContent ?? '').includes('测试目录'),
      ) as HTMLButtonElement
      folder.click()
      await settle(50)
      expect(host.textContent).toContain('「测试目录」')
      pickFile(input, 'b.txt')
      await settle(50)
      expect(H.uploads).toHaveLength(2)
      expect(H.uploads[1].get('folderId')).toBe('dir-1')

      const del = Array.from(host.querySelectorAll('.file-row-actions button')).find(
        (node) => (node.textContent ?? '').trim() === '删除',
      ) as HTMLButtonElement
      del.click()
      await settle(20)
      expect(calls.some((c) => c.verb === 'delete'), '确认前就发了删除').toBe(false)
      const ok = Array.from(document.querySelectorAll('.o2-dialog button')).find((node) =>
        (node.textContent ?? '').includes('确认删除'),
      ) as HTMLButtonElement
      expect(ok, '删除确认框未出现').toBeTruthy()
      ok.click()
      await settle(50)
      expect(
        calls.some(
          (c) => c.verb === 'delete' && c.path.includes('/file/assemble/control/file/file-1'),
        ),
      ).toBe(true)
      expect(H.invalidated).toContainEqual(['r8', 'content'])
    } finally {
      app.unmount()
    }
  })
})
