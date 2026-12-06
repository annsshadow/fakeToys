// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R71 RED→GREEN 契约：Dashboard 我的待办「去处理」丢 id / 「查看全部」入口错配修复。
 * 决定性：:55 指向真注册待办域 /app/approval/todo；:75 navigateTo('/app/approval/detail/'+item.id)
 * 用 :69 key=item.id 同源 task id（非 workId），jsdom 取属性 + new Function 真执行 handler；
 * :66 去发起流程保持 /app/process 保护性不动；script/style SHA==HEAD；business:32 最小同步。
 * 三点实证：Dashboard listMyTodos → domainFacades GET task/list/my/paging → R14 row.id →
 * ApprovalTaskDetail route.params.id 消费，本轮纯前端零端点/字段/权限/id 域改动（N/A 诚实）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const src = readFileSync(resolve(here, 'Dashboard.vue'), 'utf8')
const mainSrc = readFileSync(resolve(here, '../main.ts'), 'utf8')
const businessSrc = readFileSync(resolve(here, 'Dashboard.business.contract.test.ts'), 'utf8')
const facadeSrc = readFileSync(resolve(here, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')
const detailSrc = readFileSync(resolve(here, 'ApprovalTaskDetail.vue'), 'utf8')
const r14Src = readFileSync(resolve(here, 'R14.workbenchTodo.contract.test.ts'), 'utf8')

const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')
// CS-01：统计卡派生源改取 pendingTotal（真实分页条数），预览仍 slice(0,5)，script SHA 随实现更新。
const SCRIPT_SHA = '040cec28db7c6aac2f5263de3d8c0dc411e7089994721263f1535dd8653f9ea0'
const STYLE_SHA = '5f550e6c84f18a4b70787d21c8184a365f5ea03a35cb0f7b40aae3d69e2233b4'

function templateDoc(): Document {
  const tpl = src.slice(src.indexOf('<template>') + '<template>'.length, src.indexOf('</template>'))
  return new DOMParser().parseFromString(tpl, 'text/html')
}
function todoSection(): Element {
  const el = templateDoc().querySelector('[data-testid="dashboard-todo-section"]')
  expect(el, '缺少 dashboard-todo-section').toBeTruthy()
  return el as Element
}
function byTestid(id: string): Element {
  const el = todoSection().querySelector('[data-testid="' + id + '"]')
  expect(el, '待办区缺少 ' + id).toBeTruthy()
  return el as Element
}
function scriptPart(): string {
  return src.slice(src.indexOf('<script'), src.indexOf('</script>') + '</script>'.length)
}
function routeRegistered(path: string, component: string): boolean {
  const i = mainSrc.indexOf("path: '" + path + "'")
  if (i < 0) return false
  return mainSrc.slice(i, i + 300).includes("component: () => import('./views/" + component + ".vue')")
}

describe('R71 Dashboard 待办去处理带 id 跳转 + 查看全部入口纠偏契约', () => {
  it('① 决定性：查看全部指向真注册待办域 /app/approval/todo', () => {
    const more = byTestid('dashboard-todo-more')
    expect(more.tagName.toLowerCase()).toBe('router-link')
    expect(more.getAttribute('to'), '查看全部不得再指向工作流 /app/process').toBe('/app/approval/todo')
    expect(more.textContent).toContain('查看全部')
  })

  it('② 决定性：去处理 navigateTo 逐字带 item.id，jsdom 活执行确认跳审批详情而非列表页', () => {
    const btn = byTestid('dashboard-todo-handle')
    const expr = btn.getAttribute('@click') || ''
    expect(expr).toBe("navigateTo('/app/approval/detail/'+item.id)")
    let pushed = ''
    const fn = new Function('navigateTo', 'item', expr)
    fn((p: string) => { pushed = p }, { id: 'task-42', workId: 'work-9' })
    expect(pushed).toBe('/app/approval/detail/task-42')
    expect(pushed).not.toContain('work-9')
    expect(pushed).not.toBe('/app/process')
  })

  it('③ 保护性：去发起流程仍 /app/process，去处理按钮保留 testid 与文案', () => {
    expect(byTestid('dashboard-todo-empty-cta').getAttribute('to')).toBe('/app/process')
    expect(byTestid('dashboard-todo-handle').textContent).toContain('去处理')
    expect(todoSection().querySelector('[data-testid="dashboard-todo-list"]')).toBeTruthy()
  })

  it('④ script/style SHA256 零改 + navigateTo 签名与门面待办锚点保留', () => {
    expect(sha256(scriptPart()), 'script 段被篡改').toBe(SCRIPT_SHA)
    expect(sha256(src.slice(src.indexOf('<style'))), 'style 段被篡改').toBe(STYLE_SHA)
    expect(scriptPart()).toContain('function navigateTo(path: string): void {')
    expect(scriptPart()).toContain('router.push(path)')
    expect(scriptPart()).toContain('workbenchService.listMyTodos(1, 20)')
    expect(facadeSrc, '门面端点零改').toContain('task/list/my/paging/' + String.fromCharCode(36) + '{page}/size/' + String.fromCharCode(36) + '{size}')
  })

  it('⑤ 两目标路由真注册 component 非 redirect + task id 消费链闭合', () => {
    expect(routeRegistered('/app/approval/todo', 'ApprovalTodo'), '待办列表路由未真注册').toBe(true)
    expect(routeRegistered('/app/approval/detail/:id', 'ApprovalTaskDetail'), '审批详情路由未真注册').toBe(true)
    expect(detailSrc, '详情消费 route.params.id').toContain("String(route.params.id ?? '')")
    expect(detailSrc, '详情按 taskId 取真实详情').toContain('approvalTaskService.getTaskDetail(taskId.value)')
  })

  it('⑥ business:32 最小同步：新目标逐字保留入口意图，禁删禁软化禁 skip', () => {
    expect(businessSrc, 'business 守卫须同步新目标').toContain(`expect(section).toContain('to="/app/approval/todo"')`)
    expect(businessSrc, '旧 /app/process 断言不得残留').not.toContain(`expect(section).toContain('to="/app/process"')`)
    expect(businessSrc, '不得 it.skip').not.toContain('it.skip')
    expect(businessSrc, '入口处理按钮锚点仍保留').toContain(`expect(section).toContain('@click="navigateTo(')`)
    expect(businessSrc, '列表控件锚点仍保留').toContain('data-testid="dashboard-todo-list"')
  })

  it('⑦ :69 v-for/:key 为 task id 同源，去处理表达式禁 workId', () => {
    const li = todoSection().querySelector('li.pending-item')
    expect(li, '待办列表项缺失').toBeTruthy()
    expect((li as Element).getAttribute('v-for')).toBe('item in pendingItems')
    expect((li as Element).getAttribute(':key')).toBe('item.id')
    expect(byTestid('dashboard-todo-handle').getAttribute('@click') || '').not.toContain('workId')
  })

  it('⑧ R14 契约同源：detail 路由拼接形式一致 + 三点实证对齐（N/A）', () => {
    expect(r14Src, 'R14 详情路由同源').toContain('/app/approval/detail/:id')
    expect(r14Src, 'R14 fixture 同一待办端点').toContain('/api/processplatform/assemble/surface/task/list/my/paging/1/size/20')
    // 三点实证：本轮纯前端跳转纠偏，零端点/字段/权限/id 域改动，链路由门面与 R14 已闭合，禁硬凑新链路。
    const navStart = scriptPart().indexOf('function navigateTo(path: string): void {')
    const navBody = scriptPart().slice(navStart, scriptPart().indexOf('}', navStart))
    expect(navBody, 'navigateTo 须纯 router.push 不引入端点').toContain('router.push(path)')
    expect(navBody, 'navigateTo 不得含端点').not.toContain('/api/')
  })
})
