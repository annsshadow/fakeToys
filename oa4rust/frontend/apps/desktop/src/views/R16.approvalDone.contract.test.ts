// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R16 P2-02 我已办理契约：/approval/done 去 redirect 空壳。
 * 只做已办历史查询（标题/结果/办理时间+结果/时间筛选+点开只读流转），数据走 approvalTaskService.listDone。
 * 教训落实：字段按名（R11-F1）、交互真消费（R6-F1）、锚点切片禁跨函数（R14-F1）、process redirect 活语义同步（R9/R14）。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ApprovalDoneView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = readFileSync(resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const tpl = (t: string) => t.slice(t.indexOf('<template>'), t.lastIndexOf('</template>'))

describe('R16 P2-02 我已办理视图：历史列表+双筛选+只读流转', () => {
  it('领域专属视图存在且一页一职责：已办列表+结果/时间筛选+只读流转，无待办/审批/编辑控件', () => {
    expect(has(), '领域专属我已办理视图必须存在').toBe(true)
    const text = src()
    expect(normSrc(text)).toContain(normSrc('data-testid="approval-done-view"'))
    expect(text, '已办列表区块').toContain(normSrc('approval-done-list'))
    expect(text, '筛选区块').toContain(normSrc('approval-done-filters'))
    expect(text, '只读流转区块').toContain(normSrc('approval-done-flow'))
    expect(text, '不得渲染待办多选框').not.toMatch(/type="checkbox"/)
    expect(text, '不得含审批动作/表单编辑').not.toMatch(/approveTask\(|rejectTask\(|saveFormData\(/)
  })

  it('数据走 approvalTaskService.listDone 门面且端点参数化，无 api 字面端点', () => {
    const text = src()
    expect(normSrc(text)).toContain(normSrc('approvalTaskService.listDone('))
    expect(text, '视图不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(FACADE).toMatch(/listDone:\s*\(\s*page\s*=\s*0,\s*size\s*=\s*20\s*\)\s*=>/)
    expect(FACADE, 'listDone 必须仍走原端点与 GET').toMatch(/api\.get\(`\$\{SURFACE\}\/taskcompleted\/list\/my\/paging\/\$\{page\}\/size\/\$\{size\}`\)/)
    expect(text, '空态 role=alert').toMatch(/role="alert"/)
    expect(text, '无数据占位不造假').toMatch(/暂无|—/)
    expect(text, '列表行标识').toContain(normSrc('approval-done-row'))
  })

  it('结果筛选真实消费：resultFilter 经 onApplyResult 写入 appliedResult，再由 matchResult 谓词决定列表（非死控件）', () => {
    const text = src()
    const html = tpl(text)
    expect(html, '结果筛选未绑定 v-model').toMatch(/v-model="resultFilter"/)
    const start = text.indexOf('const filteredDone = computed'), end = text.indexOf('const sortedDone', start)
    const block = text.slice(start, end > start ? end : undefined)
    expect(block, 'filteredDone 块缺失').not.toBe('')
    expect(block, 'matchResult 未参与返回').toMatch(/return[^\n]*matchResult/)
    expect(block, 'matchResult 未用 appliedResult').toMatch(/const matchResult = [^\n]*appliedResult\.value/)
    expect(text, '应用结果筛选未写入 appliedResult').toMatch(/function onApplyResult\(\)(?:\s*:\s*void)?\s*\{[^}]*appliedResult\.value\s*=/s)
  })

  it('时间筛选真实消费：timeOrder 被 sortedDone 块内消费控制排序（非死控件）', () => {
    const text = src()
    const html = tpl(text)
    expect(html, '时间筛选未绑定 v-model').toMatch(/v-model="timeOrder"/)
    const start = text.indexOf('const sortedDone = computed'), end = text.indexOf('const loadError', start)
    const block = text.slice(start, end > start ? end : undefined)
    expect(block, 'sortedDone 块缺失').not.toBe('')
    expect(block, 'timeOrder 未在排序块内消费').toMatch(/timeOrder\.value/)
    expect(block, '排序未实际调用 sort').toMatch(/\.sort\(/)
  })

  it('三字段按后端真实名显式取值（禁位置拆分）：title/taskStatus/createTime，点开本页展开只读流转', () => {
    const text = src()
    const html = tpl(text)
    expect(html, '标题字段按名取值').toMatch(/row\.title\s*\?\?|row\.title\s*\|\|/)
    expect(html, '结果字段按名取值').toMatch(/row\.taskStatus\s*\?\?|row\.taskStatus\s*\|\|/)
    expect(html, '时间字段按后端真实名 createTime 取值').toMatch(/row\.createTime\s*\?\?|row\.createTime\s*\|\|/)
    expect(html, '不得再引用未注册流转详情路由').not.toContain(normSrc('/approval/flow/'))
    expect(html, '点开为本页 openFlow 按钮').toMatch(/<button[^>]*@click="openFlow\(row\)"/)
    expect(html, '流转区块消费 selectedFlow').toMatch(/selectedFlow/)
    expect(html, '流转详情为只读').toMatch(/只读/)
  })

  it('main.ts 路由权威 component；裁撤页与旧别名彻底删除；login 兜底保留', () => {
    expect(MAIN_TS).toMatch(/path: '\/approval\/done',\s*name: 'ApprovalDoneView',\s*component: \(\) => import\('\.\/views\/ApprovalDoneView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/approval\/done',\s*redirect:/)
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '仅 AppShellHome 与 login 兜底两处合法 redirect').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS, 'ProcessWork 非 OA 路由已裁撤').not.toContain(normSrc('ProcessWork'))
    expect(existsSync(resolve(VDIR, 'ProcessWork.vue')), 'ProcessWork 视图已删').toBe(false)
  })
})

// R16b（修复 R16-F1）：流转按钮必须是本页点击展开、selectedFlow 真消费，不再跳未注册路由。
describe('R16b P2-02 已办流转按钮本页展开（R16-F1 回归守卫）', () => {
  it('列表行查看流转是本页 button+openFlow，不再引用未注册 /approval/flow/:id', () => {
    const text = src()
    const html = tpl(text)
    expect(html, '不得再跳未注册路由').not.toContain(normSrc('/approval/flow/'))
    expect(html, '查看流转必须是本页按钮').toMatch(/<button[^>]*@click="openFlow\(row\)"[^>]*>查看流转<\/button>/)
    expect(text, 'openFlow 必须同源赋值列表行').toMatch(/function openFlow\(row: DoneRow\)\s*:\s*void\s*\{[^}]*selectedFlow\.value\s*=\s*row/s)
    expect(text, '不得再保留 route.params.id 驱动').not.toMatch(/watch\(\(\) => route\.params\.id/)
    expect(text, '不得再依赖 useRoute').not.toMatch(/useRoute\(/)
  })

  it('openFlow 同源赋值且调用 listFlowLog；流转区渲染真实日志或真实空态，不重复列表行三字段', () => {
    const text = src()
    const openStart = text.indexOf('function openFlow(')
    const openEnd = text.indexOf('function closeFlow(', openStart)
    const openBlock = text.slice(openStart, openEnd > openStart ? openEnd : undefined)
    expect(openBlock, 'openFlow 块缺失').not.toBe('')
    expect(openBlock, 'openFlow 未同源赋值行对象').toMatch(/selectedFlow\.value\s*=\s*row/)
    expect(openBlock, 'openFlow 未调用 listFlowLog').toMatch(/approvalTaskService\.listFlowLog\(/)
    const jobStart = text.indexOf('function flowJobId(')
    const jobEnd = text.indexOf('function openFlow(', jobStart)
    const jobBlock = text.slice(jobStart, jobEnd > jobStart ? jobEnd : undefined)
    expect(jobBlock, 'flowJobId 缺失').not.toBe('')
    expect(jobBlock, '未做 id 域隔离').toMatch(/row\.job\s*\?\?\s*row\.work\s*\?\?\s*row\.workId/)
    expect(jobBlock, '禁止把 completed 行 id 伪造为 job id').not.toMatch(/return\s+String\(row\.id/)
    const html = tpl(text)
    const flowStart = html.indexOf('<section v-if="selectedFlow"')
    const flowEnd = html.indexOf('</section>', flowStart)
    const flowBlock = html.slice(flowStart, flowEnd > flowStart ? flowEnd : undefined)
    expect(flowBlock, '流转区块 role=status').toMatch(/role="status"/)
    expect(flowBlock, '未渲染真实日志条目').toMatch(/v-for="\(log, i\) in flowLogs"/)
    expect(flowBlock, '日志未按名取 id').toMatch(/log\.id/)
    expect(flowBlock, '日志未按名取 createTime').toMatch(/log\.createTime/)
    expect(flowBlock, '域不可对接缺真实空态').toMatch(/暂无流转记录/)
  })

  it('关闭按钮 closeFlow 真清空 selectedFlow；只读区无审批动作', () => {
    const text = src()
    const html = tpl(text)
    const flowStart = html.indexOf('<section v-if="selectedFlow"')
    const flowEnd = html.indexOf('</section>', flowStart)
    const flowBlock = html.slice(flowStart, flowEnd > flowStart ? flowEnd : undefined)
    expect(flowBlock, '关闭按钮缺失').toMatch(/<button[^>]*@click="closeFlow"[^>]*>关闭<\/button>/)
    const closeStart = text.indexOf('function closeFlow(')
    const closeEnd = text.indexOf('function reload(', closeStart)
    const closeBlock = text.slice(closeStart, closeEnd > closeStart ? closeEnd : undefined)
    expect(closeBlock, 'closeFlow 未清空').toMatch(/selectedFlow\.value\s*=\s*null/)
    expect(flowBlock, '流转区不得出现审批动作').not.toMatch(/approveTask|rejectTask|saveFormData/ )
  })

  it('R16b-F2 结果筛选诚实禁用态：按结果筛选暂未接入服务端分页，禁用控件并显示说明', () => {
    const text = src()
    const html = tpl(text)
    expect(text, '数据源不可用标记').toMatch(/resultUnavailable\s*=\s*ref\(true\)/)
    expect(html, '结果筛选 select 禁用').toMatch(/<select[^>]*v-model="resultFilter"[^>]*:disabled="resultUnavailable"/)
    expect(html, '应用结果按钮禁用').toMatch(/@click="onApplyResult"[^>]*:disabled="resultUnavailable"/)
    expect(html, '禁用态说明文案').toMatch(/按结果筛选暂未接入服务端分页/)
    expect(html, '办理结果必须消费服务端 taskStatus，不得写死占位').toContain('statusLabel(row.taskStatus)')
    expect(html, '办理结果不得再写死 —').not.toContain('办理结果：—')
  })
})
