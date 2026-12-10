// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R577 契约：日历页必须给选中日历提供「改名」「删除日历」两个真实入口，
 * 分别接 /calendar/calendar/update 与 /calendar/calendar/remove；
 * calWriteCE 里指向不可用轨道的 prompt 死分支必须清掉。
 * 反证：把关键行为改回旧形态，守卫必须给出真实判红信息。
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

const replaceOnce = (s: string, needle: string, replacement: string): string => {
  const at = s.indexOf(needle)
  expect(at, `变异锚点不存在: ${needle}`).toBeGreaterThanOrEqual(0)
  return s.slice(0, at) + replacement + s.slice(at + needle.length)
}

const GUARDS: Array<{ id: string; run: (s: string) => string }> = [
  {
    id: '①改名端点',
    run: (s) => {
      const hit = sliceFunction(s, 'renameActiveCalendar').match(/api\.post\('([^']+)'/)
      return hit?.[1] === '/calendar/calendar/update'
        ? ''
        : `改名端点必须是 /calendar/calendar/update：实际 ${hit?.[1] ?? '未调用 api.post'}`
    },
  },
  {
    id: '②删除确认与端点',
    run: (s) => {
      const body = sliceFunction(s, 'removeActiveCalendar')
      if (/prompt\(/.test(body)) return '删除日历不得使用 prompt'
      if (!body.includes("confirmMsg('确定删除该日历？删除后不再出现在「我的日历」中。')")) return '删除日历缺少二次确认原文'
      const hit = body.match(/api\.post\('([^']+)'/)
      return hit?.[1] === '/calendar/calendar/remove'
        ? ''
        : `删除端点必须是 /calendar/calendar/remove：实际 ${hit?.[1] ?? '未调用 api.post'}`
    },
  },
  {
    id: '③成功后刷新',
    run: (s) => {
      for (const name of ['renameActiveCalendar', 'removeActiveCalendar']) {
        if (!sliceFunction(s, name).includes("await loadCalendars('my')")) return `${name} 成功后必须 await loadCalendars('my')`
      }
      return ''
    },
  },
  {
    id: '④入口位置',
    run: (s) => {
      const section = managerSection(s)
      for (const id of ['calendar-rename-entry', 'calendar-remove-entry']) {
        if (!section.includes(`data-testid="${id}"`)) return `日程管理分区缺少 ${id}`
      }
      return ''
    },
  },
  {
    id: '⑤改名预填',
    run: (s) => (sliceFunction(s, 'toggleRenameForm').includes('activeCal.value?.name') ? '' : '改名表单未预填 activeCal.name'),
  },
  {
    id: '⑥死分支清理',
    run: (s) => {
      const body = sliceFunction(s, 'calWriteCE')
      if (body.includes('/calendar/core/entity/')) return 'calWriteCE 仍含不可用的 core/entity 轨道'
      if (/op === 'cal(Update|Remove)'/.test(body) || /op === 'event/.test(body)) return 'calWriteCE 仍含 prompt 死分支'
      return ''
    },
  },
]

const failuresOf = (s: string): string[] => GUARDS.map((g) => g.run(s)).filter(Boolean)

describe('R577 日历改名/删除真实入口', () => {
  it('基线：全部守卫通过', () => {
    expect(failuresOf(source)).toEqual([])
  })

  it('① 改名与删除入口都在日程管理分区内', () => {
    const section = managerSection(source)
    expect(section, '缺改名入口').toContain('data-testid="calendar-rename-entry"')
    expect(section, '缺删除入口').toContain('data-testid="calendar-remove-entry"')
  })

  it('② 改名表单预填 activeCal.name，输入绑定 calRenameForm.name', () => {
    const calRenameOpen = { value: false }
    const calRenameForm = { value: { name: '' } }
    const activeCal = { value: { id: 'cal-1', name: '研发日历' } }
    evalWith(sliceFunction(source, 'toggleRenameForm'), { calRenameOpen, calRenameForm, activeCal })
    expect(calRenameOpen.value).toBe(true)
    expect(calRenameForm.value.name).toBe('研发日历')
    const template = templateOf(source)
    expect(template).toContain('v-model="calRenameForm.name"')
    expect(template).toContain('aria-label="日历名称"')
  })

  it('③ 改名：POST /calendar/calendar/update {id,name}，成功后刷新并更新 activeCal', async () => {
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
    const toast = { success: () => {}, error: () => {} }
    const loadCalendars = async () => {}
    const confirmMsg = async () => false
    await evalWith(sliceFunction(source, 'removeActiveCalendar'), {
      activeCal,
      calRenameOpen,
      removingCal,
      api,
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
      post: async () => {
        throw new Error('后端拒绝')
      },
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
      toast,
      loadCalendars,
    })
    expect(activeCal.value).toEqual({ id: 'cal-9', name: '旧名' })
    expect(toasts).toEqual(['日历改名失败: 后端拒绝'])
    expect(loads).toEqual([])
    expect(renamingCal.value).toBe(false)
  })
})

describe('R577 反证：关键行为改回旧形态必须判红', () => {
  it('① 改名端点改回 /calendar/core/entity/calendar/update', () => {
    const mutated = replaceOnce(
      source,
      "api.post('/calendar/calendar/update'",
      "api.post('/calendar/core/entity/calendar/update'",
    )
    expect(failuresOf(mutated)).toEqual([
      '改名端点必须是 /calendar/calendar/update：实际 /calendar/core/entity/calendar/update',
    ])
  })

  it('② 删除改回 prompt 取 ID', () => {
    const mutated = replaceOnce(
      source,
      "  if (!(await confirmMsg('确定删除该日历？删除后不再出现在「我的日历」中。'))) return",
      "  const id = await prompt('日历 ID:', '') || ''\n  if (!id) return",
    )
    expect(failuresOf(mutated)).toEqual(['删除日历不得使用 prompt'])
  })

  it('③ 删除成功后不刷新我的日历', () => {
    const mutated = replaceOnce(
      source,
      "    calRenameOpen.value = false\n    await loadCalendars('my')",
      '    calRenameOpen.value = false',
    )
    expect(failuresOf(mutated)).toEqual(["removeActiveCalendar 成功后必须 await loadCalendars('my')"])
  })
})
