// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R35 PC 工作台「我发起的」去混杂巨页：/app/workbench/started 复用 R9 StartedWorkView.vue。
 * process redirect 全局清零；所有历史 process redirect 活断言同步为 0（R21 漏 R15 教训）。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VDIR = import.meta.dirname
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const STARTED = readFileSync(resolve(VDIR, 'StartedWorkView.vue'), 'utf8')
const TODAY = readFileSync(resolve(VDIR, 'WorkbenchToday.vue'), 'utf8')
const PROCESS_WORK = readFileSync(resolve(VDIR, 'ProcessWork.vue'), 'utf8')

const HISTORY = [
  'R5.approvalDetail', 'R6.orgDirectory', 'R7.contentDocuments', 'R8.contentFiles',
  'R9.startedWork', 'R14.workbenchTodo', 'R16.approvalDone', 'R21.contentDetail',
  'R25.personDetail', 'R27.messageCenter', 'R29.approvalCc', 'R31.contentChannels', 'R33.orgChart'
]

describe('R35 PC 工作台「我发起的」：路由真改 component + 复用真视图 + process redirect 全局清零 + 守卫零回归', () => {
  it('1 /app/workbench/started 真改 name/component/meta，指向 R9 StartedWorkView.vue，不再 redirect', () => {
    expect(MAIN_TS, 'started 路由未改 component').toMatch(/path: '\/app\/workbench\/started',\s*name: 'WorkbenchStarted',\s*component: \(\) => import\('\.\/views\/StartedWorkView\.vue'\),\s*meta: \{ title: '我发起的' \}/)
    expect(MAIN_TS, 'started 仍 redirect').not.toMatch(/path: '\/app\/workbench\/started',\s*redirect:/)
    expect(MAIN_TS, '旧 /app/approval/started 真 component 被改').toMatch(/path: '\/app\/approval\/started',\s*name: 'StartedWorkView',\s*component: \(\) => import\('\.\/views\/StartedWorkView\.vue'\)/)
  })

  it('2 复用真视图非空壳：列表 + 当前节点 + 催办 + 门面真取数，StartedWorkView.vue 零改仍为真内容', () => {
    for (const a of ['data-testid="started-work-view"', 'data-testid="started-work-list"', 'data-testid="started-work-row"', 'data-testid="started-work-node"', 'data-testid="started-work-urge"'])
      expect(STARTED, '真视图锚点缺失 ' + a).toContain(a)
    expect(STARTED, '列表未真消费').toMatch(/v-for="\(w, i\) in filteredWorks"/)
    expect(STARTED, '当前节点未按名取值').toContain('w.currentActivity')
    expect(STARTED, '催办未真消费').toContain('@click="urge(w)"')
    expect(STARTED, '门面取数缺失').toMatch(/approvalTaskService\.listStarted\(\)/)
    expect(existsSync(resolve(VDIR, 'R35.workbenchStarted.contract.test.ts')), '本契约').toBe(true)
  })

  it('3 process redirect 全局清零；13 份历史活断言全部同步 toBe(0)+注释，断言未删未软化', () => {
    expect([...MAIN_TS.matchAll(/redirect: '\/app\/process'/g)].length, 'process redirect 必须全局归零').toBe(0)
    for (const name of HISTORY) {
      const p = resolve(VDIR, name + '.contract.test.ts')
      expect(existsSync(p), '历史契约缺失 ' + name).toBe(true)
      const src = readFileSync(p, 'utf8')
      expect(src, name + ' process redirect 活断言被删').toContain("redirect: '\\/app\\/process'")
      const guardLines = src.split('\n').filter((l: string) => l.includes('process') && l.includes('toBe'))
      expect(guardLines.length, name + ' 断言被删').toBeGreaterThan(0)
      for (const l of guardLines) expect(l, name + ' 未同步为 0').toContain('.toBe(0)')
      expect(src, name + ' 注释未说明清零').toMatch(/清零|全局零|baseline 0/)
    }
  })

  it('4 WorkbenchToday 入口可达真视图而非混杂巨页；58 别名/login 兜底/旧 /app/process/ProcessWork.vue 零回归', () => {
    expect(TODAY, '入口已改').toContain("started: { title: '我发起的', hint: '我发起的流程进度', to: '/app/workbench/started', linkText: '去跟踪' }")
    expect(MAIN_TS, '旧 process 真路由被改').toMatch(/path: 'process',\s*name: 'ProcessWork',\s*component: \(\) => import\('\.\/views\/ProcessWork\.vue'\)/)
    expect(PROCESS_WORK, '混杂巨页被改').toContain('pressTask')
    const aliases = [...MAIN_TS.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 别名被改').toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })

  it('5 process redirect 反向守卫：任何回退为 redirect 的变异都会让本契约与 13 份历史契约同步转红', () => {
    const routeRe = /path: '\/app\/workbench\/started',[\s\S]{0,120}?redirect: '\/app\/process'/
    expect(MAIN_TS, '存在 started→process redirect 回退').not.toMatch(routeRe)
    expect(HISTORY.length, '历史契约清单不应缩减').toBe(13)
  })
})
