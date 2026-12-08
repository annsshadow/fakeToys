// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R14 P1-02 我的待办契约：/workbench/todo 权威真视图（旧 redirect 空壳已裁撤）。
 * 一页聚合所有需要我处理的事（审批/待阅/抄送），列表(标题/来源/截止时间/状态)+筛选+排序+点开详情。
 * 借鉴 R6-F1（死控件）/R11-F1（位置拆分）/R2-F1（未注册端点）教训：
 * 交互必须真消费响应式状态、字段按名取值、门面端点必须命中 fixture 已注册路由。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'WorkbenchTodo.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string) => { calls.push({ verb: 'put', path }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { user: null } }),
}))
beforeEach(() => { calls.length = 0 })

describe('R14 P1-02 我的待办：跨类型聚合视图', () => {
  it('视图存在且四字段列表+来源类型标注+筛选/排序区块一页一职责，不与 ApprovalTodo 重复批量职责', () => {
    expect(has(), '领域专属我的待办视图必须存在').toBe(true)
    const text = src()
    expect(text).toContain('data-testid="workbench-todo-view"')
    expect(text, '列表区块').toContain('workbench-todo-list')
    expect(text, '筛选区块').toContain('workbench-todo-filter')
    expect(text, '排序区块').toContain('workbench-todo-sort')
    expect(text, '标题字段').toContain('row.title')
    expect(text, '来源字段').toContain('row.source')
    expect(text, '截止时间字段').toContain('row.dueTime')
    expect(text, '状态字段').toContain('row.status')
    expect(text, '来源类型标注').toMatch(/审批|待阅|抄送/)
    expect(text, '不得复制批量 checkbox').not.toMatch(/type="checkbox"/)
    expect(text, '不得含审批动作').not.toMatch(/approveTask\(|rejectTask\(/)
  })

  it('数据走 workbenchService.getMyTodos 门面，无 api 字面端点、无造假占位', () => {
    const text = src()
    expect(text).toContain('workbenchService.getMyTodos(')
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(text, '空态/异步错误均有 role=alert 无障碍提示').toMatch(/role="alert"/)
    expect(text, '无造假占位').toMatch(/暂无|—/)
    expect(text, '列表行标识').toContain('workbench-todo-row')
  })

  it('筛选真消费：keyword→onSearch→appliedKeyword，matchKw 谓词由 appliedKeyword 参与（非死控件）', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<form class="workbench-todo-filter'), text.indexOf('</form>'))
    expect(tpl, '筛选输入未绑定 keyword').toMatch(/id="workbench-todo-keyword"[^>]*v-model="keyword"/)
    expect(text, '共享组件仅负责布局，筛选控件仍由视图真实绑定').toContain('workbench-todo-filter')
    expect(tpl, '筛选提交未绑定 onSearch').toMatch(/@submit\.prevent="onSearch"|@click="onSearch"/)
    const filterBody = text.match(/const visibleTodos = computed\(\(\) => \{[\s\S]*?\n\}\)/)?.[0] ?? ''
    expect(filterBody, 'visibleTodos computed 未找到').not.toBe('')
    expect(filterBody, '过滤返回未用 matchKw').toMatch(/return [^\n]*matchKw/)
    expect(text, 'matchKw 必须由 appliedKeyword 参与').toMatch(/const matchKw = [^\n]*appliedKeyword\.value/)
    expect(text, 'onSearch 未写入 appliedKeyword').toMatch(/function onSearch\(\)(?::\s*void)?\s*\{[^}]*appliedKeyword\.value\s*=/s)
  })

  it('排序真消费：sortBy→computed 排序，模板消费 sortedTodos（非死控件）', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<form class="workbench-todo-filter'), text.indexOf('</form>'))
    expect(tpl, '排序控件未绑定 sortBy').toMatch(/id="workbench-todo-sort-select"[^>]*v-model="sortBy"/)
    expect(tpl, '排序区块仍由视图消费').toContain('workbench-todo-sort')
    expect(text, '排序未由 computed 实现').toMatch(/const sortedTodos = computed\(\(\) => \{/)
    // R14b/R14-F1：旧断言 /const sortedTodos[\s\S]*?sortBy\.value/ 会跨函数误匹配到 sortLabel 的 sortBy.value，
    // 删掉 sortedTodos 排序逻辑仍 GREEN。改为锚点切片限定在 sortedTodos 计算块内，块内校验 sortBy.value 与排序调用。
    const blockStart = text.indexOf('const sortedTodos = computed')
    const blockEnd = text.indexOf('const sortLabel', blockStart)
    const sortBlock = blockStart >= 0 && blockEnd > blockStart ? text.slice(blockStart, blockEnd) : ''
    expect(sortBlock, 'sortedTodos 计算块未找到').not.toBe('')
    expect(sortBlock, 'sortedTodos 块内未引用 sortBy').toMatch(/sortBy\.value/)
    expect(sortBlock, 'sortedTodos 块内未执行排序（.sort( 或等价 sort 调用）').toMatch(/\.sort\(/)
    expect(text, '列表未消费 sortedTodos').toMatch(/v-for="[^"]* in sortedTodos"/)
  })

  it('点开真消费：有 id 的行由 detailPath 给出 /approval/detail/:id，行 id 按名读取', () => {
    const text = src()
    const tpl = text.slice(text.indexOf('<ul v-else class="workbench-todo-list"'), text.indexOf('</ul>'))
    expect(tpl, '详情链接未指向审批详情路由').toMatch(/:to="detailPath\(row\)"/)
    const block = text.slice(text.indexOf('function detailPath('), text.indexOf('\n}', text.indexOf('function detailPath(')))
    expect(block, 'detailPath 必须按行 id 生成审批详情入口').toMatch(/'\/approval\/detail\/' \+ encodeURIComponent\([^)]*row\.id[^)]*\)/)
    expect(text, '行 id 未按名读取').toContain('row.id')
  })

  it('字段按名取值不按位置拆分：标题/来源/截止时间/状态均读命名字段，无 split/parts[0]', () => {
    const text = src()
    expect(text, '标题未按名').toMatch(/row\.title/)
    expect(text, '来源未按名').toMatch(/row\.source/)
    expect(text, '截止时间未按名').toMatch(/row\.dueTime/)
    expect(text, '状态未按名').toMatch(/row\.status/)
    expect(text, '禁位置拆分').not.toMatch(/\.split\(|\[0\]|\[1\]|parts\[/)
  })

  it('门面 getMyTodos 命中 fixture 已注册路由与动词，Object.assign 只追加 workbench 方法', async () => {
    const facades = await import(FACADE)
    const o = facades.workbenchService as any
    expect(o.getMyTodos, 'getMyTodos 必须存在').toBeTruthy()
    await o.getMyTodos(1, 20)
    expect(calls).toEqual([{ verb: 'get', path: '/processplatform/assemble/surface/task/list/my/paging/1/size/20' }])
    const source = readFileSync(FACADE, 'utf8')
    expect(source, '路径必须参数化').toContain('task/list/my/paging/' + '$' + '{page}/size/' + '$' + '{size}')
    expect(source, 'Object.assign workbench 键仍在').toMatch(/Object\.assign\(apis, \{[\s\S]*?workbench: workbenchService/)
    expect(source, 'approval 键仍在').toMatch(/Object\.assign\(apis, \{[\s\S]*?approval: approvalTaskService/)
    expect(source, 'org 键仍在').toMatch(/Object\.assign\(apis, \{[\s\S]*?org: orgPersonService/)
    expect(source, 'content 键仍在').toMatch(/Object\.assign\(apis, \{[\s\S]*?content: contentCenterService/)
  })

  it('/workbench/todo 权威 component；裁撤页与旧别名彻底删除；login 兜底保留；ApprovalTodo 仍在', () => {
    expect(MAIN_TS).toMatch(/path: '\/workbench\/todo',\s*name: 'WorkbenchTodo',\s*component: \(\) => import\('\.\/views\/WorkbenchTodo\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/workbench\/todo',\s*redirect:/)
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '仅 AppShellHome 与 login 兜底两处合法 redirect').toEqual(['/login', '/workbench/today'])
    for (const name of ['ProcessWork', 'BBSForum', 'IMChat', 'MeetingApp', 'FormDesigner', 'ProcessDesigner', 'StudioHubView']) {
      expect(MAIN_TS, '裁撤路由残留 ' + name).not.toContain(name)
      expect(existsSync(resolve(VDIR, name + '.vue')), '裁撤视图残留 ' + name).toBe(false)
    }
    expect(readFileSync(resolve(VDIR, 'ApprovalTodo.vue'), 'utf8')).toContain('approval-todo-view')
  })
})
