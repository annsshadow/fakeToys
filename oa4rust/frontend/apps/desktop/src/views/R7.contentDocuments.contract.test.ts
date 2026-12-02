// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R7 P4-01 内容中心契约：/app/content/documents 去 redirect 空壳。
 * 一页闭环：文档列表 + 检索四件套（搜索/栏目筛选/收藏筛选/点开）+ 详情预览；
 * 数据全走 contentCenterService.listDocuments()/getArticleDetail()。
 * R6 教训：交互必须真实消费响应式状态（非死按钮）；断言行为级/结构级，删除交互即变红。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VIEW_DIR = import.meta.dirname
const VIEW = resolve(VIEW_DIR, 'ContentDocumentsView.vue')
const MAIN_TS = readFileSync(resolve(VIEW_DIR, '../main.ts'), 'utf8')
const FACADE = resolve(VIEW_DIR, '../../../../packages/apis/src/domainFacades.ts')
const DOC_APP = readFileSync(resolve(VIEW_DIR, 'DocumentApp.vue'), 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string, _body?: unknown) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string, _body?: unknown) => { calls.push({ verb: 'put', path }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
    upload: (path: string) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0 })

describe('R7 P4-01 内容文档视图：列表+检索四件套+详情同一页', () => {
  it('检索四件套真实消费响应式状态（搜索/栏目/收藏/点开，非死按钮）', () => {
    expect(has(), '领域专属内容文档视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="content-documents-view"')
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    // 搜索：v-model + submit 处理；列表必须由 appliedKeyword 计算过滤。
    expect(tpl, '缺少检索表单提交处理').toMatch(/@submit\.prevent="onSearch"/)
    expect(tpl, '检索输入未绑定 keyword').toMatch(/v-model="keyword"/)
    expect(tpl, '列表未消费 filteredDocuments').toMatch(/v-for="[^"]*\bfilteredDocuments\b/)
    expect(text, 'onSearch 未写入 appliedKeyword').toMatch(/function onSearch\(\)[^}]*appliedKeyword\.value\s*=/s)
    // R7 语义级：三项筛选状态必须作为 filter 谓词参与返回表达式（非邻近提及、非 void no-op）。
    const filterBody = text.match(/const filteredDocuments = computed\(\(\) => \{[\s\S]*?\n  \}\)/)?.[0] ?? ''
    expect(filterBody, 'filteredDocuments 未找到 computed 谓词体').not.toBe('')
    const returnExpr = filterBody.match(/return matchKw[^\n]*/)?.[0] ?? ''
    expect(returnExpr, '搜索词未在过滤谓词中生效').toContain('matchKw')
    expect(returnExpr, '栏目筛选未在过滤谓词中生效').toContain('matchCat')
    expect(returnExpr, '收藏筛选未在过滤谓词中生效').toContain('matchFav')
    expect(tpl, '缺少栏目筛选控件').toMatch(/v-model="selectedCategory"/)
    expect(filterBody, '栏目筛选状态未参与谓词').toMatch(/const matchCat = [^\n]*selectedCategory\.value/)
    expect(tpl, '缺少收藏筛选控件').toMatch(/v-model="favoriteOnly"/)
    expect(filterBody, '收藏筛选状态未参与谓词').toMatch(/const matchFav = [^\n]*favoriteOnly\.value/)
    // 点开：列表项点击入口 + 详情面板基于 selectedDocId 显隐 + 详情链接指向 P4-05。
    expect(tpl, '缺少文档点击入口').toMatch(/@click="selectDocument\(/)
    expect(tpl, '详情面板未消费选中态').toMatch(/v-(?:if|show)="[^"]*\bselectedDocId\b[^"]*"/)
    expect(tpl, '详情区块标识缺失').toContain('data-testid="content-document-detail"')
    expect(tpl, '详情链接未指向 P4-05').toContain('content/detail/')
    expect(text, 'selectDocument 未写入 selectedDocId').toMatch(/function selectDocument\([^)]*\)[^}]*selectedDocId\.value\s*=/s)
    expect(text, '详情查询未以选中态为开关').toContain('enabled: computed(() => !!selectedDocId.value)')
  })

  it('列表按内容对象组织：标题/栏目/更新人/时间 + 收藏筛选，不重现 9 个 CRUD 平级导航', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<template>'), text.indexOf('</template>'))
    for (const label of ['标题','栏目','更新人','时间','收藏']) {
      expect(tpl, '列表缺少字段: ' + label).toContain(label)
    }
    expect(tpl, '列表行标识缺失').toContain('data-testid="content-document-row"')
    expect(tpl, '不应出现旧 CRUD 平级导航').not.toMatch(/cms-(?:article|category|template|collect|form|view)\b/)
  })

  it('数据全走 contentCenterService 门面，不新增 api 字面端点，空态 a11y 不造假', () => {
    const text = src()
    expect(text).toContain('contentCenterService.listDocuments')
    expect(text).toContain('contentCenterService.getArticleDetail')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(text, '列表空态').toContain('content-document-list')
    expect(text, '错误态 role=alert').toMatch(/role="alert"/)
    expect(text, '检索输入 aria-label').toMatch(/aria-label=/)
    expect(text, '无造假占位').toMatch(/暂无|—/)
  })

  it('contentCenterService 两端点命中已注册路由与动词，Object.assign 只追加 content 键', async () => {
    const facades = await import(FACADE)
    const o = facades.contentCenterService as any
    expect(o, 'contentCenterService 必须导出').toBeTruthy()
    await o.listDocuments()
    await o.getArticleDetail('a-1')
    expect(calls).toEqual([
      { verb: 'get', path: '/api/cms/article/list' },
      { verb: 'get', path: '/api/cms/article/a-1' },
    ])
    const source = readFileSync(FACADE, 'utf8')
    expect(source).toMatch(/Object\.assign\(apis, \{[^}]*content: contentCenterService/s)
    expect(source).toContain('workbench: workbenchService')
    expect(source).toContain('approval: approvalTaskService')
    expect(source).toContain('org: orgPersonService')
  })
})

describe('R7 路由切换与保护性零回归', () => {
  it('/app/content/documents 真改 component，不再 redirect 旧混杂页', () => {
    expect(MAIN_TS).toMatch(/path: '\/app\/content\/documents',\s*name: 'ContentDocumentsView',\s*component: \(\) => import\('\.\/views\/ContentDocumentsView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/app\/content\/documents',\s*redirect:/)
  })

  it('其余 content redirect、58 别名、/login 兜底、5 条 process redirect 与旧文档入口零回归', () => {
    expect(MAIN_TS).toContain("name: 'OrgDirectoryApp'")
    expect(DOC_APP, '旧文档管理页必须保持原样').toContain('文档管理')
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    // R9 started / R14 todo 先后改 component，原 6 条 process redirect 现剩 3 条；随合法 component 化同步基线，断言不删
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'R29 cc component 化后 process redirect 基线 2→1').toBe(1)
    // documents(R7)/files(R8)/detail(R21) 均已改 component，原 5 条 file redirect 现剩 1 条（channels）；不删断言，仅随合法路由演进同步基线
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/file'/g)].length, 'R31 channels component 化后 file redirect 基线 1→0').toBe(0)
    expect(MAIN_TS).toContain("component: () => import('./views/DocumentApp.vue')")
  })
})
