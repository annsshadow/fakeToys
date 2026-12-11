// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R593: AttendanceApp.vue 的 v2 考勤组编辑与「刷新参与人」必须走真实端点、只提交改动键，
// 且刷新结果如实展示（refreshed=false 不得假成功、unresolved 不得伪造姓名）。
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
  for (const prefix of ['async function ', 'function ']) {
    const sig = prefix + name + '('
    const i = src.indexOf(sig)
    if (i < 0) continue
    const end = src.indexOf('\n}\n', i)
    return end < 0 ? '' : src.slice(i, end + 2)
  }
  return ''
}

function stripTs(s: string): string {
  return s
    .replace(/: GroupEditValues/g, '')
    .replace(/: GroupRefreshResult/g, '')
    .replace(/: \{ kind: 'success' \| 'info'; text: string \}/g, '')
    .replace(/: Record<string, unknown>/g, '')
    .replace(/: string/g, '')
    .replace(/: any/g, '')
}

function loadFn(src: string, name: string, deps: Record<string, unknown> = {}): (...args: any[]) => any {
  const body = extractFn(src, name)
  if (!body) throw new Error('缺少函数 ' + name)
  const keys = Object.keys(deps)
  const factory = new Function(...keys, stripTs(body) + '\nreturn ' + name) as (...a: any[]) => any
  return factory(...keys.map((k) => deps[k]))
}

const FORM_IDS = ['att-group-form', 'att-group-edit', 'att-group-refresh', 'att-group-error', 'att-group-unresolved']
const FIELD_LABELS: Array<[string, string]> = [
  ['att-group-name', '考勤组名称'],
  ['att-group-units', '参与单位'],
  ['att-group-shift', '班次'],
  ['att-group-start', '生效开始日期'],
  ['att-group-end', '生效结束日期'],
]

function formSection(src: string): string {
  const tpl = templateOf(src)
  const start = tpl.indexOf('data-testid="att-group-form"')
  if (start < 0) return ''
  const end = tpl.indexOf('</form>', start)
  return end < 0 ? '' : tpl.slice(start, end)
}

type Guard = { id: string; run: (src: string) => string | Promise<string> }

async function emptyNameRequest(src: string): Promise<string> {
  const body = extractFn(src, 'submitGroupEdit')
  if (!body) return '⑧缺少 submitGroupEdit'
  const calls: string[] = []
  const api = {
    put: (path: string, b?: unknown) => { calls.push('put ' + path + ' ' + JSON.stringify(b)); return Promise.resolve({ type: 'success' }) },
    get: () => Promise.resolve({ type: 'success' }),
  }
  const groupEdit = { value: { open: true, id: 'g-1', groupName: '   ', unitIds: [], shiftId: '', startDate: '', endDate: '', error: '' } }
  const groupOriginal = { value: { groupName: '旧名', unitIds: [], shiftId: '', startDate: '', endDate: '' } }
  const buildGroupUpdateBody = loadFn(src, 'buildGroupUpdateBody')
  const guardedWrite = async (p: Promise<any>) => await p
  const toast = { success() {}, info() {}, error() {} }
  const switchMore = () => {}
  const fn = new Function(
    'groupEdit',
    'groupOriginal',
    'buildGroupUpdateBody',
    'guardedWrite',
    'api',
    'toast',
    'switchMore',
    stripTs(body) + '\nreturn submitGroupEdit()',
  ) as (...a: any[]) => Promise<void>
  try {
    await fn(groupEdit, groupOriginal, buildGroupUpdateBody, guardedWrite, api, toast, switchMore)
  } catch (e: any) {
    return '⑧执行异常：' + String(e?.message ?? e)
  }
  if (calls.length > 0) return '⑧名称为空仍发请求：' + calls.length + ' 次'
  if (groupEdit.value.error !== '考勤组名称不能为空') return '⑧名称为空未给出中文错误：' + groupEdit.value.error
  return ''
}

async function submitChangedOnly(src: string): Promise<string> {
  const body = extractFn(src, 'submitGroupEdit')
  if (!body) return '⑨缺少 submitGroupEdit'
  const calls: Array<{ path: string; body: any }> = []
  const api = {
    put: (path: string, b?: unknown) => { calls.push({ path, body: b }); return Promise.resolve({ type: 'success' }) },
    post: (path: string, b?: unknown) => { calls.push({ path, body: b }); return Promise.resolve({ type: 'success' }) },
    get: () => Promise.resolve({ type: 'success' }),
  }
  const groupEdit = { value: { open: true, id: 'g-1', groupName: '新名', unitIds: ['u-2'], shiftId: 's-1', startDate: '', endDate: '', error: '' } }
  const groupOriginal = { value: { groupName: '旧名', unitIds: ['u-1'], shiftId: 's-1', startDate: '', endDate: '' } }
  const buildGroupUpdateBody = loadFn(src, 'buildGroupUpdateBody')
  let reloads = 0
  const switchMore = async () => { reloads += 1 }
  const guardedWrite = async (p: Promise<any>) => await p
  const toast = { success() {}, info() {}, error() {} }
  const fn = new Function(
    'groupEdit',
    'groupOriginal',
    'buildGroupUpdateBody',
    'guardedWrite',
    'api',
    'toast',
    'switchMore',
    stripTs(body) + '\nreturn submitGroupEdit()',
  ) as (...a: any[]) => Promise<void>
  try {
    await fn(groupEdit, groupOriginal, buildGroupUpdateBody, guardedWrite, api, toast, switchMore)
  } catch (e: any) {
    return '⑨执行异常：' + String(e?.message ?? e)
  }
  if (calls.length !== 1) return '⑨应只发一次保存请求：' + calls.length
  const first = calls[0]
  if (!first) return '⑨未发出保存请求'
  if (first.path !== '/attendance/assemble/control/v2/group') return '⑨保存请求路径不对：' + first.path
  if (Object.keys(first.body).sort().join(',') !== 'groupName,id,unitList') return '⑨请求体应只含 id 与改动键：' + Object.keys(first.body).join(',')
  if (groupEdit.value.open) return '⑨保存成功后未关闭表单'
  if (reloads !== 1) return '⑨保存成功后未重新拉取列表：' + reloads
  return ''
}

const GUARDS: Guard[] = [
  {
    id: 'G1',
    run: (src) => {
      if (!src.includes("api.put('/attendance/assemble/control/v2/group', body)")) return '①保存未使用 PUT /attendance/assemble/control/v2/group'
      if (/api\.put\(\s*['"][^'"]*\/v2\/group\/list/.test(src)) return '①保存误打到 /v2/group/list'
      const idx = src.lastIndexOf('/refresh/participate')
      if (idx < 0) return '②缺少刷新参与人端点'
      const callStart = src.lastIndexOf('api.', idx)
      const callText = src.slice(callStart, idx)
      if (!callText.startsWith('api.get(')) return '②刷新参与人未使用 GET：' + callText.slice(0, 12)
      return ''
    },
  },
  {
    id: 'G2',
    run: (src) => {
      const tpl = templateOf(src)
      for (const id of FORM_IDS) if (!tpl.includes('data-testid="' + id + '"')) return '③缺少 data-testid=' + id
      if (!tpl.includes(':value="u.id"')) return '③单位选项未使用单位 id 作为值'
      if (tpl.includes('u.unitId')) return '③单位选项使用了英文字段键 unitId'
      if (!tpl.includes('{{ u.name')) return '③单位选项未使用单位名作为文案'
      return ''
    },
  },
  {
    id: 'G3',
    run: (src) => {
      const tpl = templateOf(src)
      for (const [id, label] of FIELD_LABELS) {
        const m = tpl.match(new RegExp('<label for="' + id + '">([^<]*)</label>'))
        if (!m) return '④缺少控件 ' + id + ' 的中文 label'
        const text = m[1] ?? ''
        if (text !== label) return '④' + id + ' 的 label 不是「' + label + '」：' + text
        if (/[A-Za-z]/.test(text)) return '④' + id + ' 的 label 含英文字段名：' + text
      }
      const form = formSection(src)
      if (!form) return '④缺少考勤组编辑表单'
      if (/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}/i.test(form)) return '④表单出现 UUID 输入提示'
      for (const m of form.matchAll(/placeholder="([^"]*)"/g)) {
        const hint = m[1] ?? ''
        if (/groupName|unitList|shiftId|unitId|startDate|endDate/.test(hint)) return '④占位提示出现英文字段名：' + hint
        if (/[0-9a-f]{8}-[0-9a-f]{4}/i.test(hint)) return '④占位提示出现 UUID：' + hint
      }
      return ''
    },
  },
  {
    id: 'G4',
    run: (src) => {
      const build = loadFn(src, 'buildGroupUpdateBody')
      const original = { groupName: '研发组', unitIds: ['u-1'], shiftId: 's-1', startDate: '2026-01-01', endDate: '' }
      const same = build('g-1', original, { ...original })
      if (Object.keys(same).join(',') !== 'id') return '⑤无改动时不应提交业务键：' + JSON.stringify(same)
      const changed = build('g-1', original, { groupName: ' 新名 ', unitIds: ['u-1', 'u-2'], shiftId: '', startDate: '2026-02-01', endDate: '' })
      if (Object.keys(changed).sort().join(',') !== 'groupName,id,shiftId,startDate,unitList') return '⑤改动键集合不对：' + Object.keys(changed).join(',')
      if (changed.groupName !== '新名') return '⑤groupName 未 trim：' + String(changed.groupName)
      if (JSON.stringify(changed.unitList) !== '["u-1","u-2"]') return '⑤unitList 不是字符串数组：' + JSON.stringify(changed.unitList)
      return ''
    },
  },
  {
    id: 'G5',
    run: (src) => {
      const outcome = loadFn(src, 'groupRefreshOutcome')
      const failed = outcome({ refreshed: false, reason: '参与单位下的人员未关联登录账号', written: 0, matched: 0 })
      if (failed.kind !== 'info') return '⑥refreshed=false 必须走 toast.info(reason) 而不是 toast.success'
      if (failed.text !== '参与单位下的人员未关联登录账号') return '⑥refreshed=false 未原样展示后端 reason：' + failed.text
      const empty = outcome({ refreshed: false, reason: '' })
      if (empty.text !== '没有可新增的参与人') return '⑥reason 为空时兜底文案不对：' + empty.text
      const ok = outcome({ refreshed: true, written: 2, matched: 3 })
      if (ok.kind !== 'success' || ok.text !== '已刷新参与人：新增 2 人，匹配 3 人') return '⑥成功文案不对：' + ok.text
      const body = extractFn(src, 'refreshGroupParticipate')
      if (!body.includes('toast.info(outcome.text)')) return '⑥刷新无成果时未走 toast.info'
      if (!body.includes("await switchMore('v2group')")) return '⑥刷新成功后未刷新列表'
      return ''
    },
  },
  {
    id: 'G6',
    run: (src) => {
      const tpl = templateOf(src)
      if (!tpl.includes('data-testid="att-group-unresolved"') || !tpl.includes('role="note"')) return '⑦缺少 role=note 的未关联说明'
      if (!tpl.includes('个组织人员未关联登录账号，已跳过')) return '⑦未说明被跳过的是未关联登录账号的组织人员'
      if (!tpl.includes('groupUnresolved.slice(0, 5)')) return '⑦未限制最多展示 5 个'
      if (!tpl.includes('等 {{ groupUnresolved.length }} 个')) return '⑦超过 5 个时未写「等 N 个」'
      const body = extractFn(src, 'refreshGroupParticipate')
      if (!body.includes('groupUnresolved.value = unresolved')) return '⑦刷新结果未写入未关联说明'
      return ''
    },
  },
  { id: 'G7', run: emptyNameRequest },
  { id: 'G8', run: submitChangedOnly },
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

describe('R593 考勤组编辑与刷新参与人', () => {
  it('基线：全部守卫通过', async () => {
    expect(await failuresOf(source)).toEqual([])
  })
  it('① 保存走 PUT /v2/group，刷新参与人走 GET', async () => {
    expect(await guard('G1').run(source)).toBe('')
  })
  it('③ 行内有编辑/刷新按钮，表单与错误/未关联节点齐全，单位选项用单位 id', async () => {
    expect(await guard('G2').run(source)).toBe('')
  })
  it('④ 五个字段全中文 label，无英文字段名或 UUID 提示', async () => {
    expect(await guard('G3').run(source)).toBe('')
  })
  it('⑤ 提交 body 只含 id 与改动键', async () => {
    expect(await guard('G4').run(source)).toBe('')
  })
  it('⑥ refreshed=false 走 toast.info(reason)，成功走 toast.success 并刷新', async () => {
    expect(await guard('G5').run(source)).toBe('')
  })
  it('⑦ 未关联说明不伪造姓名，最多 5 个并写等 N 个', async () => {
    expect(await guard('G6').run(source)).toBe('')
  })
  it('⑧ 名称为空不发请求（运行时真执行 submitGroupEdit）', async () => {
    expect(await guard('G7').run(source)).toBe('')
  })
  it('⑨ 只提交改动键，成功后关闭表单并刷新列表（运行时真执行）', async () => {
    expect(await guard('G8').run(source)).toBe('')
  })
})

describe('R593 反证：变异必须判红', () => {
  it('① 保存从 PUT 改成 POST 判红', async () => {
    const mutated = replaceOnce(source, "api.put('/attendance/assemble/control/v2/group', body)", "api.post('/attendance/assemble/control/v2/group', body)")
    expect(await failuresOf(mutated)).toEqual(['①保存未使用 PUT /attendance/assemble/control/v2/group'])
  })
  it('② refreshed=false 改成假成功判红', async () => {
    const mutated = replaceOnce(source, "  return { kind: 'info', text: reason || '没有可新增的参与人' }", "  return { kind: 'success', text: reason || '没有可新增的参与人' }")
    expect(await failuresOf(mutated)).toEqual(['⑥refreshed=false 必须走 toast.info(reason) 而不是 toast.success'])
  })
  it('③ 单位选项写死成英文键判红', async () => {
    const mutated = replaceOnce(
      source,
      "<option v-for=\"u in groupUnits\" :key=\"u.id\" :value=\"u.id\">{{ u.name || '未命名单位' }}</option>",
      "<option v-for=\"u in groupUnits\" :key=\"u.id\" :value=\"u.unitId\">{{ u.unitId }}</option>",
    )
    expect(await failuresOf(mutated)).toEqual(['③单位选项未使用单位 id 作为值'])
  })
  it('④ 去掉空名称拦截判红', async () => {
    const mutated = replaceOnce(source, "  if (!String(draft.groupName ?? '').trim()) { groupEdit.value.error = '考勤组名称不能为空'; return }\n", '')
    expect(await failuresOf(mutated)).toEqual(['⑧名称为空仍发请求：1 次'])
  })
})
