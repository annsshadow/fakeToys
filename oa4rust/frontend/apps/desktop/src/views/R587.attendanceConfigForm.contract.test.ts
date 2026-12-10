// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R587: AttendanceApp.vue 的七个真实业务写入口（打卡地点/考勤设置/考勤组/班次/请假/自助假期/统计周期）
// 必须使用中文化内联表单，而不是 prompt 向后端英文字段名；并保留 guardedWrite、成功 toast 与列表刷新。
// @vitest-environment node

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const source = readFileSync(fileURLToPath(new URL('./AttendanceApp.vue', import.meta.url)), 'utf8')

function templateOf(src: string): string {
  const i = src.indexOf('<script')
  return i < 0 ? src : src.slice(0, i)
}

function extractFn(src: string, name: string): string {
  const sig = 'async function ' + name + '('
  const i = src.indexOf(sig)
  if (i < 0) return ''
  const end = src.indexOf('\n}\n', i)
  return end < 0 ? '' : src.slice(i, end + 2)
}

const SEVEN = ['addWorkplace', 'addSetting', 'addGroup', 'addShift', 'addLeave', 'addSelfHoliday', 'addCycle']
const RELOAD: Record<string, string> = {
  addWorkplace: 'loadWorkplaces()',
  addSetting: 'loadSettings()',
  addGroup: "switchMore('v2group')",
  addShift: "switchMore('v2shift')",
  addLeave: "switchMore('v2leave')",
  addSelfHoliday: "switchMore('holiday')",
  addCycle: "switchMore('cycle')",
}
const CONTROL_LABELS: Array<[string, string]> = [
  ['att-name', '打卡地点名称'],
  ['att-address', '地址（可选）'],
  ['att-code', '设置项编码'],
  ['att-setting-name', '名称（可选）'],
  ['att-value', '值（可选）'],
  ['att-group-name', '考勤组名称'],
  ['att-shift-name', '班次名称'],
  ['att-on-duty', '上班时间'],
  ['att-off-duty', '下班时间'],
  ['att-leave-type', '请假类型'],
  ['att-leave-start', '开始时间'],
  ['att-leave-end', '结束时间'],
  ['att-holiday-date', '假期日期'],
  ['att-holiday-reason', '事由'],
  ['att-cycle-year', '年份'],
  ['att-cycle-month', '月份'],
]
const SUBMIT_LABELS = ['新增打卡地点', '新增设置项', '新建考勤组', '新建班次', '新建请假', '提交假期申请', '新建统计周期']
const ENTRY_KINDS = ['workplace', 'setting', 'group', 'shift', 'leave', 'holiday', 'cycle']

function scheduleSection(src: string): string {
  const tpl = templateOf(src)
  const start = tpl.indexOf('data-testid="attendance-schedule-config"')
  if (start < 0) return ''
  const end = tpl.indexOf('</section>', start)
  return tpl.slice(start, end)
}

async function blankGroupRequest(src: string): Promise<string> {
  const body = extractFn(src, 'addGroup')
  if (!body) return '②缺少 addGroup 函数'
  const calls: string[] = []
  const api: any = new Proxy(
    {},
    {
      get: (_t: any, method: any) => async (...args: any[]) => {
        calls.push(String(method) + ' ' + String(args[0]))
        return { type: 'success', data: { id: 'R587-NEW' } }
      },
    },
  )
  const configForm = { value: { groupName: '   ', error: '' } }
  const guardedWrite = async (p: Promise<any>) => await p
  const toast = { success() {}, error() {} }
  const fn = new Function(
    'configForm',
    'guardedWrite',
    'api',
    'toast',
    'switchMore',
    'prompt',
    body.replace(/\(e: any\)/g, '(e)') + '\nreturn addGroup()',
  ) as unknown as (...args: any[]) => Promise<void>
  try {
    await fn(configForm, guardedWrite, api, toast, () => {}, () => '')
  } catch (e: any) {
    return '②执行异常：' + (e?.message ?? String(e))
  }
  if (calls.length > 0) return '②必填为空仍发请求：' + calls.length + ' 次'
  if (!configForm.value.error) return '②必填为空未给出中文错误'
  return ''
}

type Guard = { id: string; run: (src: string) => string | Promise<string> }
const GUARDS: Guard[] = [
  {
    id: 'G1',
    run: (src) => {
      for (const name of SEVEN) {
        const body = extractFn(src, name)
        if (!body) return '①缺少函数 ' + name
        if (body.includes('prompt(')) return '①' + name + ' 仍使用 prompt('
      }
      return ''
    },
  },
  {
    id: 'G2',
    run: (src) => {
      const tpl = templateOf(src)
      if (!scheduleSection(src).includes('data-testid="attendance-config-form"')) return '②表单不在排班与配置分区内'
      for (const [id, label] of CONTROL_LABELS) {
        if (!tpl.includes('id="' + id + '"')) return '②缺少控件 #' + id
        if (!tpl.includes('<label for="' + id + '">' + label + '</label>')) return '②缺少中文 label「' + label + '」'
      }
      return ''
    },
  },
  {
    id: 'G3',
    run: (src) => {
      const tpl = templateOf(src)
      for (const text of SUBMIT_LABELS) if (!src.includes("'" + text + "'")) return '③缺少提交文案「' + text + '」'
      if (!tpl.includes('{{ configSubmitText }}')) return '③提交按钮未绑定语义文案'
      if (!tpl.includes('>取消</button>')) return '③缺少取消按钮'
      return ''
    },
  },
  {
    id: 'G4',
    run: (src) => {
      if (!templateOf(src).includes('data-testid="attendance-config-error" role="alert"')) return '④缺少 role=alert 的配置错误提示'
      return ''
    },
  },
  {
    id: 'G5',
    run: (src) => {
      for (const name of ['addWorkplace', 'addSetting']) {
        const body = extractFn(src, name)
        if (!body.includes('guardedWrite(')) return '⑤' + name + ' 未使用 guardedWrite'
        if (!body.includes('toast.success(')) return '⑤' + name + ' 缺少成功 toast'
      }
      return ''
    },
  },
  {
    id: 'G6',
    run: (src) => {
      for (const name of SEVEN) {
        const body = extractFn(src, name)
        if (!body.includes(RELOAD[name])) return '⑥' + name + ' 成功后未刷新：' + RELOAD[name]
      }
      return ''
    },
  },
  { id: 'G7', run: blankGroupRequest },
  {
    id: 'G8',
    run: (src) => {
      const tpl = templateOf(src)
      for (const kind of ENTRY_KINDS) {
        if (!tpl.includes('@click="openConfigForm(\'' + kind + '\')"')) return '⑧入口未打开内联表单：' + kind
      }
      return ''
    },
  },
]

async function failuresOf(src: string): Promise<string[]> {
  const out: string[] = []
  for (const g of GUARDS) {
    const msg = await g.run(src)
    if (msg) out.push(msg)
  }
  return out
}

function guard(id: string): Guard {
  const g = GUARDS.find((x) => x.id === id)
  if (!g) throw new Error('缺少守卫 ' + id)
  return g
}

function replaceOnce(src: string, from: string, to: string): string {
  if (!src.includes(from)) throw new Error('变异锚点不存在：' + from)
  return src.replace(from, to)
}

describe('R587 考勤页七个写入口使用中文化内联表单', () => {
  it('基线：全部守卫通过', async () => {
    expect(await failuresOf(source)).toEqual([])
  })
  it('七个函数体内不再出现 prompt(', async () => {
    expect(await guard('G1').run(source)).toBe('')
  })
  it('表单控件 id 与中文 label 齐全，且位于排班与配置分区', async () => {
    expect(await guard('G2').run(source)).toBe('')
  })
  it('提交按钮按语义区分并提供取消', async () => {
    expect(await guard('G3').run(source)).toBe('')
  })
  it('必填错误使用 role=alert 的中文提示', async () => {
    expect(await guard('G4').run(source)).toBe('')
  })
  it('addWorkplace 与 addSetting 使用 guardedWrite 且成功有 toast', async () => {
    expect(await guard('G5').run(source)).toBe('')
  })
  it('七个函数成功后都刷新对应列表', async () => {
    expect(await guard('G6').run(source)).toBe('')
  })
  it('必填为空时不发请求（运行时真执行 addGroup）', async () => {
    expect(await guard('G7').run(source)).toBe('')
  })
  it('七个入口按钮都打开内联表单', async () => {
    expect(await guard('G8').run(source)).toBe('')
  })
})

describe('R587 反证：变异必须判红', () => {
  it('① addGroup 改回 prompt 判红', async () => {
    const mutated = replaceOnce(
      source,
      "  const groupName = String(configForm.value.groupName ?? '').trim()",
      "  const groupName = await prompt('考勤组名称 (groupName):', '')",
    )
    expect(await failuresOf(mutated)).toEqual(['①addGroup 仍使用 prompt('])
  })
  it('② 去掉考勤组名必填校验判红', async () => {
    const mutated = replaceOnce(source, "  if (!groupName) { configForm.value.error = '请输入考勤组名称'; return }\n", '')
    expect(await failuresOf(mutated)).toEqual(['②必填为空仍发请求：1 次'])
  })
  it('③ addWorkplace 去掉 guardedWrite 判红', async () => {
    const mutated = replaceOnce(
      source,
      "await guardedWrite(api.post('/attendance/assemble/control/workplace', { name, address }))",
      "await api.post('/attendance/assemble/control/workplace', { name, address })",
    )
    expect(await failuresOf(mutated)).toEqual(['⑤addWorkplace 未使用 guardedWrite'])
  })
  it('④ addGroup 成功后删掉 switchMore 判红', async () => {
    const mutated = replaceOnce(source, "    switchMore('v2group')\n", '')
    expect(await failuresOf(mutated)).toEqual(["⑥addGroup 成功后未刷新：switchMore('v2group')"])
  })
})
