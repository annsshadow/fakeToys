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

  // t674：以下三条原为「读源码正则断言实现细节」（matchKw 用 appliedKeyword、sortedTodos 调 .sort、
  // detailPath 拼 /approval/detail/），biome 改空白/引号即可打红但行为不变。已删除源码文本断言，
  // 转为 WorkbenchTodo.filterSortDetail.contract.test.ts 的 jsdom 挂载行为断言：
  //   ①输入关键字未提交不过滤、提交后只剩匹配行（appliedKeyword 真消费）；
  //   ②切换 sortBy 后行顺序翻转（sortedTodos 真消费）；
  //   ③每行详情 href 指向 /approval/detail/:id 且按行 id 读取。
  // 结构性断言（筛选/排序区块存在）已由本文件第 1 条覆盖，不再重复。

  // t684：原「字段按名取值」用例与 ① 的 row.title/source/dueTime/status 断言完全重复，已删除（由 ① 覆盖）。

  it('门面 getMyTodos 命中 fixture 已注册路由与动词，Object.assign 只追加 workbench 方法', async () => {
    const facades = await import(FACADE)
    const o = facades.workbenchService as any
    expect(o.getMyTodos, 'getMyTodos 必须存在').toBeTruthy()
    await o.getMyTodos(1, 20)
    expect(calls).toEqual([{ verb: 'get', path: '/processplatform/assemble/surface/task/list/my/paging/1/size/20' }])
    // t684：路径已由 :80 的真实调用逐字断言；门面键改为运行时存在性（不再钉源码文本）。
    for (const [label, svc] of [
      ['workbench', facades.workbenchService],
      ['approval', facades.approvalTaskService],
      ['org', facades.orgPersonService],
      ['content', facades.contentCenterService],
    ] as Array<[string, unknown]>) {
      expect(svc, '门面键缺失 ' + label).toBeDefined()
    }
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
