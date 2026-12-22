// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R587: AttendanceApp.vue 的七个真实业务写入口（打卡地点/考勤设置/考勤组/班次/请假/自助假期/统计周期）
// 必须使用中文化内联表单，而不是 prompt 向后端英文字段名；并保留 guardedWrite、成功 toast 与列表刷新。
// 守卫对真实源码提取函数体/模板后执行或正则匹配；模板接线用容忍空白/引号的正则；
// 反证改真实源文件实跑判红、SHA256 还原（不再用内存变异元测试）。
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

// 模板/函数体接线用容忍空白/引号的正则：格式变化不应判红，语义变化才判红。
const RE_PROMPT = /prompt\s*\(/
const RE_GUARDED = /guardedWrite\s*\(/
const RE_TOAST_OK = /toast\.success\s*\(/
const RE_CONFIG_FORM = /data-testid\s*=\s*["']attendance-config-form["']/
const RE_CONFIG_ERROR = /data-testid\s*=\s*["']attendance-config-error["']\s+role\s*=\s*["']alert["']/
const RE_SUBMIT_BIND = /\{\{\s*configSubmitText\s*\}\}/
const RE_CANCEL = />\s*取消\s*<\/button>/

function idRe(id: string): RegExp { return new RegExp('id\\s*=\\s*["\']' + id + '["\']') }
function labelRe(id: string, label: string): RegExp { return new RegExp('<label\\s+for\\s*=\\s*["\']' + id + '["\']\\s*>\\s*' + label + '\\s*<\\/label>') }
function reloadRe(token: string): RegExp {
  // token 形如 loadWorkplaces() 或 switchMore('v2group')，容忍空白与引号
  const m = token.match(/^(\w+)\((.*)\)$/)
  if (!m) return new RegExp(token.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
  const inner = m[2].replace(/['"]([^'"]+)['"]/g, (_, v) => "['\"]" + v + "['\"]")
  return new RegExp(m[1] + '\\s*\\(\\s*' + inner + '\\s*\\)')
}
function entryRe(kind: string): RegExp { return new RegExp('@click\\s*=\\s*["\']openConfigForm\\(\\s*[\'"]' + kind + '[\'"]\\s*\\)["\']') }

type Guard = { id: string; run: (src: string) => string | Promise<string> }
const GUARDS: Guard[] = [
  {
    id: 'G1',
    run: (src) => {
      for (const name of SEVEN) {
        const body = extractFn(src, name)
        if (!body) return '①缺少函数 ' + name
        if (RE_PROMPT.test(body)) return '①' + name + ' 仍使用 prompt('
      }
      return ''
    },
  },
  {
    id: 'G2',
    run: (src) => {
      const tpl = templateOf(src)
      if (!RE_CONFIG_FORM.test(scheduleSection(src))) return '②表单不在排班与配置分区内'
      for (const [id, label] of CONTROL_LABELS) {
        if (!idRe(id).test(tpl)) return '②缺少控件 #' + id
        if (!labelRe(id, label).test(tpl)) return '②缺少中文 label「' + label + '」'
      }
      return ''
    },
  },
  {
    id: 'G3',
    run: (src) => {
      const tpl = templateOf(src)
      for (const text of SUBMIT_LABELS) {
        if (!new RegExp("['\"]" + text + "['\"]").test(src)) return '③缺少提交文案「' + text + '」'
      }
      if (!RE_SUBMIT_BIND.test(tpl)) return '③提交按钮未绑定语义文案'
      if (!RE_CANCEL.test(tpl)) return '③缺少取消按钮'
      return ''
    },
  },
  {
    id: 'G4',
    run: (src) => {
      if (!RE_CONFIG_ERROR.test(templateOf(src))) return '④缺少 role=alert 的配置错误提示'
      return ''
    },
  },
  {
    id: 'G5',
    run: (src) => {
      for (const name of ['addWorkplace', 'addSetting']) {
        const body = extractFn(src, name)
        if (!RE_GUARDED.test(body)) return '⑤' + name + ' 未使用 guardedWrite'
        if (!RE_TOAST_OK.test(body)) return '⑤' + name + ' 缺少成功 toast'
      }
      return ''
    },
  },
  {
    id: 'G6',
    run: (src) => {
      for (const name of SEVEN) {
        const body = extractFn(src, name)
        if (!reloadRe(RELOAD[name]).test(body)) return '⑥' + name + ' 成功后未刷新：' + RELOAD[name]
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
        if (!entryRe(kind).test(tpl)) return '⑧入口未打开内联表单：' + kind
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

describe('R587 考勤页七个写入口使用中文化内联表单（每个保留原意独立 it）', () => {
  it('基线：全部守卫通过', async () => {
    expect(await failuresOf(source)).toEqual([])
  })
  it('① 七个函数体内不再出现 prompt(', async () => {
    expect(await guard('G1').run(source)).toBe('')
  })
  it('② 表单控件 id 与中文 label 齐全，且位于排班与配置分区', async () => {
    expect(await guard('G2').run(source)).toBe('')
  })
  it('③ 提交按钮按语义区分并提供取消', async () => {
    expect(await guard('G3').run(source)).toBe('')
  })
  it('④ 必填错误使用 role=alert 的中文提示', async () => {
    expect(await guard('G4').run(source)).toBe('')
  })
  it('⑤ addWorkplace 与 addSetting 使用 guardedWrite 且成功有 toast', async () => {
    expect(await guard('G5').run(source)).toBe('')
  })
  it('⑥ 七个函数成功后都刷新对应列表', async () => {
    expect(await guard('G6').run(source)).toBe('')
  })
  it('⑦ 必填为空时不发请求（运行时真执行 addGroup）', async () => {
    expect(await guard('G7').run(source)).toBe('')
  })
  it('⑧ 七个入口按钮都打开内联表单', async () => {
    expect(await guard('G8').run(source)).toBe('')
  })
})
