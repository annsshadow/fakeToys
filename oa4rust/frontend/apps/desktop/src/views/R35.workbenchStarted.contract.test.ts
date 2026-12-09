// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R35 PC 工作台「我发起的」权威入口：/approval/started 唯一 component；
 * /workbench/started、/process 与 ProcessWork 混杂巨页全裁撤；redirect 仅剩 AppShellHome 与 login 兜底。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VDIR = import.meta.dirname
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const STARTED = readFileSync(resolve(VDIR, 'StartedWorkView.vue'), 'utf8')
const TODAY = readFileSync(resolve(VDIR, 'WorkbenchToday.vue'), 'utf8')

const HISTORY = [
  'R5.approvalDetail', 'R6.orgDirectory', 'R14.workbenchTodo', 'R16.approvalDone',
  'R21.contentDetail', 'R25.personDetail', 'R27.messageCenter', 'R29.approvalCc', 'R31.contentChannels'
]

describe('R35 PC「我发起的」：唯一权威路径 + 复用真视图 + 裁撤页零残留', () => {
  it('1 /approval/started 权威 component；/workbench/started 与 /process 已裁撤', () => {
    expect(MAIN_TS, 'started 权威 component 被改').toMatch(/path: '\/approval\/started',\s*name: 'StartedWorkView',\s*component: \(\) => import\('\.\/views\/StartedWorkView\.vue'\)/)
    expect(MAIN_TS, '/workbench/started 旧路径未清除').not.toContain('/workbench/started')
    expect(MAIN_TS, '/process 旧路由未裁撤').not.toMatch(/path: 'process'/)
    expect(MAIN_TS, 'ProcessWork 引用残留').not.toContain('ProcessWork')
    expect(existsSync(resolve(VDIR, 'ProcessWork.vue')), 'ProcessWork 视图已删').toBe(false)
    for (const name of ['R7.contentDocuments', 'R8.contentFiles', 'R9.startedWork', 'R33.orgChart']) {
      expect(existsSync(resolve(VDIR, name + '.contract.test.ts')), '裁撤历史契约残留 ' + name).toBe(false)
    }
  })

  it('2 复用真视图非空壳：列表 + 当前节点 + 催办 + 门面真取数', () => {
    for (const a of ['data-testid="started-work-view"', 'data-testid="started-work-list"', 'data-testid="started-work-row"', 'data-testid="started-work-node"', 'data-testid="started-work-urge"'])
      expect(STARTED, '真视图锚点缺失 ' + a).toContain(a)
    expect(STARTED, '列表未真消费').toMatch(/v-for="\(w, i\) in filteredWorks"/)
    expect(STARTED, '当前节点未按名取值').toContain('w.currentActivity')
    expect(STARTED, '催办未真消费').toContain('@click="urge(w)"')
    expect(STARTED, '门面取数缺失').toMatch(/approvalTaskService\.listStarted\(\)/)
    expect(existsSync(resolve(VDIR, 'R35.workbenchStarted.contract.test.ts')), '本契约').toBe(true)
  })

  it('3 9 份保留历史契约无旧 redirect/ProcessWork 残留，活断言不删仅同步唯一模型', () => {
    for (const name of HISTORY) {
      const p = resolve(VDIR, name + '.contract.test.ts')
      expect(existsSync(p), '历史契约缺失 ' + name).toBe(true)
      const src = readFileSync(p, 'utf8')
      expect(src, name + ' 58 别名旧断言残留').not.toContain('toBe(58)')
      expect(src, name + ' 旧 ProcessWork 路由残留').not.toContain("import('./views/ProcessWork.vue')")
      expect(src, name + ' /im 路由残留').not.toContain("path: 'im'")
    }
  })

  it('4 WorkbenchToday 入口指向权威路径；redirect 仅 2 处 + login 兜底', () => {
    expect(TODAY, '今日入口仍指旧路径').toContain("started: { title: '我发起的', hint: '我发起的流程进度', to: '/approval/started', linkText: '去跟踪' }")
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '仅 AppShellHome 与 login 兜底两处合法 redirect').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })

  it('5 反向守卫：任何旧路径 redirect 回退都会转红', () => {
    expect(MAIN_TS, '存在 started→process redirect 回退').not.toMatch(/path: '\/workbench\/started'[\s\S]{0,120}?redirect:/)
    expect(HISTORY.length, '历史契约清单锁定 9 份').toBe(9)
  })

  it('6 F-P2-1：催办解析走按 work 精确的 get/{id}，避免 LIST 200 截断', () => {
    const facade = readFileSync(resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts'), 'utf8')
    expect(facade, '催办解析未走 work 精确查询端点').toContain('/processplatform/service/processing/get/${encodeURIComponent(id)}')
    expect(facade, '失效快照端点残留').not.toContain('/task/list/work/')
    expect(facade, '失效的全局 LIST 200 端点残留').not.toContain("'/processplatform/service/processing/task/list'")
    expect(facade, '不得按 row.work 过滤（后端 tasks 映射无 work 字段，端点已按 work 精确查询）').not.toMatch(/String\(\(row as Record<string, unknown>\)\.work \?\? ''\) === workId/)
    expect(facade, '未优先 active/processing 节点').toMatch(/s === 'active' \|\| s === 'processing'/)
    expect(facade, '未按 start_time 最新排序').toMatch(/startTime \?\? [^\n]*start_time/)
    expect(facade, 'type=error 信封未拦截').toContain('requireSuccessList')
    expect(STARTED, '催办视图消费 tasks[0].id 未保持').toContain('tasks[0]?.id')
    expect(STARTED, '空结果诚实提示未保持').toContain('未找到可催办的当前任务节点')
  })
})
