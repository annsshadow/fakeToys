// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R577 契约：日历页必须给选中日历提供「改名」「删除日历」两个真实入口，
 * 分别接 /calendar/calendar/update 与 /calendar/calendar/remove；
 * calWriteCE 里指向不可用轨道的 prompt 死分支必须清掉。
 *
 * 断言口径：核心网络/状态行为用「调用覆盖」——从源码切片出真实函数、注入 mock scope
 * 执行，断言 api.post 路径与 body、toast、刷新、activeCal/表单状态（②③④⑤⑥）。
 * 仅两处无法行为化者保留容忍空白/引号的源码正则并写明理由（①⑦，见 note 151）：
 *  - ① 入口是模板接线，本文件 @vitest-environment node 无 DOM，无法真挂载；
 *  - ⑦ 死分支是「某代码不存在」的负面守卫，行为上无法证明，只能源码级钉住。
 * 反证：改产品源码真实行为 → 对应行为 it 精确红（见 note 151）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'CalendarApp.vue'), 'utf8')
const templateOf = (s: string): string => s.slice(s.indexOf('<template>'), s.lastIndexOf('</template>'))
const scriptOf = (s: string): string => s.slice(s.indexOf('<script'))

function managerSection(s: string): string {
  const t = templateOf(s)
  const at = t.indexOf('data-testid="calendar-event-manager"')
  expect(at, '日程管理分区缺失').toBeGreaterThanOrEqual(0)
  return t.slice(at, t.indexOf('data-testid="calendar-message-section"', at))
}

/** 取一个函数声明（含 async 前缀），到列 0 的收尾大括号为止。 */
function sliceFunction(s: string, name: string): string {
  const script = scriptOf(s)
  let at = script.indexOf(`function ${name}(`)
  expect(at, `未找到函数 ${name}`).toBeGreaterThanOrEqual(0)
  if (script.slice(Math.max(0, at - 6), at) === 'async ') at -= 6
  return script.slice(at, script.indexOf('\n}', at) + 2)
}

/** 去掉返回类型与 catch 参数标注，让 new Function 能解析。 */
function toJs(fnSource: string): string {
  return fnSource
    .replace(/\(([^)]*)\)\s*:\s*[^ {]+ \{/, '($1) {')
    .replace(/catch \(([^):]+): [^)]+\)/g, 'catch ($1)')
}

function evalWith(fnSource: string, scope: Record<string, any>): any {
  const names = Object.keys(scope)
  const fnName = fnSource.match(/(?:async )?function (\w+)/)?.[1]
  expect(fnName, '未从函数声明中取到名称').toBeTruthy()
  const fn = new Function(...names, `${toJs(fnSource)}\nreturn ${fnName}()`)
  return fn(...names.map((n) => scope[n]))
}

describe('R577 日历改名/删除真实入口（行为断言）', () => {
  it('① 改名与删除入口都在日程管理分区内（模板接线正则）', () => {
    const section = managerSection(source)
    expect(section).toMatch(/data-testid\s*=\s*["']calendar-rename-entry["']/)
    expect(section).toMatch(/data-testid\s*=\s*["']calendar-remove-entry["']/)
  })

  it('② 改名表单预填 activeCal.name（行为）+ 输入绑定（模板正则）', () => {
    const calRenameOpen = { value: false }
    const calRenameForm = { value: { name: '' } }
    const activeCal = { value: { id: 'cal-1', name: '研发日历' } }
    evalWith(sliceFunction(source, 'toggleRenameForm'), { calRenameOpen, calRenameForm, activeCal })
    expect(calRenameOpen.value).toBe(true)
    expect(calRenameForm.value.name).toBe('研发日历')
    const template = templateOf(source)
    expect(template).toMatch(/v-model\s*=\s*["']calRenameForm\.name["']/)
    expect(template).toMatch(/aria-label\s*=\s*["']日历名称["']/)
  })

  it('③ 改名：POST /calendar/calendar/update {id,name}（trim），成功后刷新并更新 activeCal', async () => {
    const calls: Array<{ path: string; body: any }> = []
    const toasts: string[] = []
    const loads: string[] = []
    const activeCal = { value: { id: 'cal-9', name: '旧名', color: '#123456' } as any }
    const calRenameForm = { value: { name: ' 季度评审 ' } }
    const renamingCal = { value: false }
    const calRenameOpen = { value: true }
    const api = {
      post: async (path: string, body: any) => {
        calls.push({ path, body })
      },
    }
    const calendarService = {
      updateCalendar: (id: string, name: string) => api.post('/calendar/calendar/update', { id, name }),
      removeCalendar: (id: string) => api.post('/calendar/calendar/remove', { id }),
    }
    const toast = { success: (m: string) => toasts.push(m), error: (m: string) => toasts.push(m) }
    const loadCalendars = async (scope: string) => {
      loads.push(scope)
    }
    await evalWith(sliceFunction(source, 'renameActiveCalendar'), {
      activeCal,
      calRenameForm,
      renamingCal,
      calRenameOpen,
      api,
      calendarService,
      toast,
      loadCalendars,
    })
    expect(calls).toEqual([{ path: '/calendar/calendar/update', body: { id: 'cal-9', name: '季度评审' } }])
    expect(toasts).toEqual(['日历已改名'])
    expect(loads).toEqual(['my'])
    expect(activeCal.value).toEqual({ id: 'cal-9', name: '季度评审', color: '#123456' })
    expect(calRenameOpen.value).toBe(false)
    expect(renamingCal.value).toBe(false)
  })

  it('④ 删除：先按原文二次确认，再 POST /calendar/calendar/remove {id}，成功后清空并刷新', async () => {
    const calls: Array<{ path: string; body: any }> = []
    const toasts: string[] = []
    const loads: string[] = []
    const confirms: string[] = []
    const activeCal = { value: { id: 'cal-9', name: '旧名' } as any }
    const calRenameOpen = { value: true }
    const removingCal = { value: false }
    const api = {
      post: async (path: string, body: any) => {
        calls.push({ path, body })
      },
    }
    const calendarService = {
      updateCalendar: (id: string, name: string) => api.post('/calendar/calendar/update', { id, name }),
      removeCalendar: (id: string) => api.post('/calendar/calendar/remove', { id }),
    }
    const toast = { success: (m: string) => toasts.push(m), error: (m: string) => toasts.push(m) }
    const loadCalendars = async (scope: string) => {
      loads.push(scope)
    }
    const confirmMsg = async (m: string) => {
      confirms.push(m)
      return true
    }
    await evalWith(sliceFunction(source, 'removeActiveCalendar'), {
      activeCal,
      calRenameOpen,
      removingCal,
      api,
      calendarService,
      toast,
      loadCalendars,
      confirmMsg,
    })
    expect(confirms).toEqual(['确定删除该日历？删除后不再出现在「我的日历」中。'])
    expect(calls).toEqual([{ path: '/calendar/calendar/remove', body: { id: 'cal-9' } }])
    expect(toasts).toEqual(['日历已删除'])
    expect(loads).toEqual(['my'])
    expect(activeCal.value).toBeNull()
    expect(removingCal.value).toBe(false)
  })

  it('⑤ 删除在确认框点取消时不发请求', async () => {
    const calls: any[] = []
    const activeCal = { value: { id: 'cal-9', name: '旧名' } as any }
    const calRenameOpen = { value: false }
    const removingCal = { value: false }
    const api = {
      post: async (path: string, body: any) => {
        calls.push({ path, body })
      },
    }
    const calendarService = {
      updateCalendar: (id: string, name: string) => api.post('/calendar/calendar/update', { id, name }),
      removeCalendar: (id: string) => api.post('/calendar/calendar/remove', { id }),
    }
    const toast = { success: () => {}, error: () => {} }
    const loadCalendars = async () => {}
    const confirmMsg = async () => false
    await evalWith(sliceFunction(source, 'removeActiveCalendar'), {
      activeCal,
      calRenameOpen,
      removingCal,
      api,
      calendarService,
      toast,
      loadCalendars,
      confirmMsg,
    })
    expect(calls).toEqual([])
    expect(activeCal.value).toEqual({ id: 'cal-9', name: '旧名' })
  })

  it('⑥ 改名失败：activeCal 不变并提示系统原因', async () => {
    const toasts: string[] = []
    const loads: string[] = []
    const activeCal = { value: { id: 'cal-9', name: '旧名' } as any }
    const calRenameForm = { value: { name: '新名' } }
    const renamingCal = { value: false }
    const calRenameOpen = { value: true }
    const api = {
      post: async (_path: string, _body: unknown) => {
        throw new Error('后端拒绝')
      },
    }
    const calendarService = {
      updateCalendar: (id: string, name: string) => api.post('/calendar/calendar/update', { id, name }),
      removeCalendar: (id: string) => api.post('/calendar/calendar/remove', { id }),
    }
    const toast = { success: (m: string) => toasts.push(m), error: (m: string) => toasts.push(m) }
    const loadCalendars = async (scope: string) => {
      loads.push(scope)
    }
    await evalWith(sliceFunction(source, 'renameActiveCalendar'), {
      activeCal,
      calRenameForm,
      renamingCal,
      calRenameOpen,
      api,
      calendarService,
      toast,
      loadCalendars,
    })
    expect(activeCal.value).toEqual({ id: 'cal-9', name: '旧名' })
    expect(toasts).toEqual(['日历改名失败: 后端拒绝'])
    expect(loads).toEqual([])
    expect(renamingCal.value).toBe(false)
  })

  it('⑦ calWriteCE 不含不可用的 core/entity 轨道与 prompt 死分支（源码级负面守卫）', () => {
    const body = sliceFunction(source, 'calWriteCE')
    // 匹配真实 API 路径字面量（带引号+前导斜杠），不误伤注释里的「core/entity」字样。
    expect(body).not.toMatch(/["']\/calendar\/core\/entity\//)
    expect(body).not.toMatch(/prompt\s*\(/)
    expect(body).not.toMatch(/op\s*===\s*["'](?:cal(?:Update|Remove)|event)["']/)
  })
})
