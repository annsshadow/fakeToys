// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R8 P4-04 文件空间契约：/app/content/files 去 redirect 空壳。
 * 一页闭环：目录树 + 文件列表 + 上传入口；数据全走 contentCenterService。
 * R6/R7 教训：目录切换/筛选/上传必须真实消费响应式状态（非死控件）；
 * 断言行为级/结构级，删除交互或路由回退即变红。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentFilesView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FM = readFileSync(resolve(VDIR, 'FileManager.vue'), 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const calls: Array<{ verb: string; path: string }> = []
const uploadBodies: FormData[] = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string, _body?: unknown) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string, _body?: unknown) => { calls.push({ verb: 'put', path }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
    upload: (path: string, body?: unknown) => { calls.push({ verb: 'post', path }); if (body instanceof FormData) uploadBodies.push(body); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0; uploadBodies.length = 0 })

describe('R8 P4-04 文件空间视图：目录树+文件列表+上传入口同页', () => {
  it('视图存在且三区块一页一职责（目录树/文件列表/上传入口）', () => {
    expect(has(), '领域专属文件空间视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="content-files-view"')
    expect(text, '目录树区块').toContain('content-folder-tree')
    expect(text, '文件列表区块').toContain('content-file-list')
    expect(text, '上传入口区块').toContain('content-upload-zone')
    expect(text, '主从布局').toContain('content-files-master')
  })

  it('目录切换真实消费状态：点击目录写入 selectedFolderId 并驱动文件列表重取', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    expect(tpl, '缺少目录点击入口').toMatch(/@click="selectFolder\(/)
    expect(text, 'selectFolder 未写入 selectedFolderId').toMatch(/function selectFolder\([^)]*\)\s*\{[^}]*selectedFolderId\.value\s*=/s)
    expect(text, '文件查询未以 selectedFolderId 为键').toMatch(/queryKey\s*[:=]\s*computed\(\(\) => \[[^\]]*selectedFolderId\.value/s)
  })

  it('文件筛选真实消费状态：keyword 经 computed 谓词决定列表（非死控件）', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    expect(tpl, '筛选输入未绑定 keyword').toMatch(/v-model="keyword"/)
    const filterBody = text.match(/const filteredFiles = computed\(\(\) => \{[\s\S]*?\n  \}\)/)?.[0] ?? ''
    expect(filterBody, 'filteredFiles 未找到 computed 谓词体').not.toBe('')
    const returnExpr = filterBody.match(/return matchKw[^\n]*/)?.[0] ?? ''
    expect(returnExpr, '筛选词未进入过滤返回表达式').toContain('matchKw')
    expect(filterBody, 'matchKw 未由 keyword 参与').toMatch(/const matchKw = [^\n]*appliedKeyword\.value|const matchKw = [^\n]*keyword\.value/)
    expect(text, '筛选提交未写入 appliedKeyword').toMatch(/function onSearch\(\)(?::\s*void)?\s*\{[^}]*appliedKeyword\.value\s*=/s)
  })

  it('上传入口真实消费状态：文件选择触发 onUpload 调用门面并写入上传状态', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    expect(tpl, '缺少文件选择/上传触发').toMatch(/@change="onUpload"|@click="onUpload"/)
    expect(text, 'onUpload 未调用门面上传').toMatch(/async function onUpload[\s\S]*?contentCenterService\.uploadFile\(/)
    expect(text, '上传状态未写入').toMatch(/function onUpload[\s\S]*?uploadStatus\.value\s*=/s)
    expect(tpl, '上传状态未在模板消费').toMatch(/v-(?:if|show)="[^"]*uploadStatus[^"]*"|role="status"/)
    expect(text, '上传输入 aria-label').toMatch(/aria-label=/)
    expect(text, '上传必须构造 FormData 承载真实文件字节').toMatch(/new FormData\(\)/)
    expect(text, 'FormData 必须 append file 字段').toMatch(/formData\.append\(['"]file['"]/)
    expect(text, '不得回退为仅 name/folderId 的假上传').not.toMatch(/uploadFile\(\{\s*name:/)
  })

  it('数据全走 contentCenterService 门面，无 api 字面端点，空态/错误态 a11y 不造假', () => {
    const text = src()
    expect(text).toContain('contentCenterService.listFolders')
    expect(text).toContain('contentCenterService.listFiles')
    expect(text).toContain('contentCenterService.uploadFile')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(text, '错误态 role=alert').toMatch(/role="alert"/)
    expect(text, '无造假占位').toMatch(/暂无|—/)
    expect(text, '列表行标识').toContain('content-file-row')
  })

  it('contentCenterService 三方法端点命中 fixture 已注册路由与动词，Object.assign 只追加 content 键内方法', async () => {
    const facades = await import(FACADE)
    const o = facades.contentCenterService as any
    expect(o, 'contentCenterService 必须导出').toBeTruthy()
    await o.listFolders()
    await o.listFiles('0')
    const fd = new FormData()
    fd.append('file', new Blob(['hello-r8-upload'], { type: 'text/plain' }), 'r8.txt')
    fd.append('folderId', '0')
    await o.uploadFile(fd)
    expect(calls).toEqual([
      { verb: 'get', path: '/api/file/folder/list/top' },
      { verb: 'get', path: '/api/file/assemble/control/file/list/0' },
      { verb: 'post', path: '/api/file/assemble/control/file/upload' },
    ])
    expect(uploadBodies.length, 'upload 门面必须以 FormData 调用 api.upload').toBe(1)
    expect(uploadBodies[0], 'upload 入参必须是 FormData 实例').toBeInstanceOf(FormData)
    const uploadedFile = uploadBodies[0]!.get('file')
    expect(uploadedFile, 'file 字段必须存在').toBeTruthy()
    expect((uploadedFile as Blob).size, 'file 字段必须携带真实字节').toBeGreaterThan(0)
    expect(uploadBodies[0]!.get('folderId')).toBe('0')
    const source = readFileSync(FACADE, 'utf8')
    expect(source, '必须在 content 门面内追加方法').toMatch(/export const contentCenterService = \{[\s\S]*?listFolders[\s\S]*?listFiles[\s\S]*?uploadFile[\s\S]*?\}/)
    expect(source, 'content 键仍挂 apis').toMatch(/Object\.assign\(apis, \{[\s\S]*?content: contentCenterService/)
    expect(source).toContain('workbench: workbenchService')
    expect(source).toContain('approval: approvalTaskService')
    expect(source).toContain('org: orgPersonService')
  })
})

describe('R8 路由切换与保护性零回归', () => {
  it('/app/content/files 真改 component，不再 redirect 旧 FileManager', () => {
    expect(MAIN_TS).toMatch(/path: '\/app\/content\/files',\s*name: 'ContentFilesView',\s*component: \(\) => import\('\.\/views\/ContentFilesView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/app\/content\/files',\s*redirect:/)
  })

  it('旧 /app/file、58 别名、/login 兜底、5 条 process redirect 与其余 file redirect 零回归；FileManager.vue 未改', () => {
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    // R35 workbench/started 改 component 后 process redirect 全局清零至 0 条；断言不删不软化
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R35 workbench/started component 化后 process redirect 全局清零基线 0').toBe(0)
    // R21 detail 路由改 component 后 file redirect 由 2 条降至 1 条（仅 channels）；断言不删不软化，仅同步基线
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/file'/g)].length, 'R31 channels component 化后 file redirect 基线 1→0').toBe(0)
    expect(MAIN_TS).toContain("{ path: 'file', redirect: '/app/content/files' }")
    expect(FM, 'FileManager.vue 测试入口仅开发环境可见（生产隐藏）').toContain('v-if="isDev"')
    expect(FM, 'FileManager.vue 仍保留双栏结构供旧视图兼容').toContain('file-columns modern-grid')
  })
})
