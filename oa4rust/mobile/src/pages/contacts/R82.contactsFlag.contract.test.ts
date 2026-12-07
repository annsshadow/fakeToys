// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const VIEW = resolve(import.meta.dirname, 'contacts.vue')
const SRC = readFileSync(VIEW, 'utf8')
const SHA = (s: string): string => createHash('sha256').update(s).digest('hex')
const FLAG_RE = /^\s*const flag = typeof row\.flag === 'string' \? row\.flag :.*$/;
const NORM_SHA = '802bf284e8c678f106e6ec54b3dd215bcf41274542d6dc67d8337d2ac1ec51d8'
const ROOT = resolve(import.meta.dirname, '../../../..')

function flagLines(): Array<[number, string]> {
  const out: Array<[number, string]> = []
  SRC.split('\n').forEach((l, i) => { if (FLAG_RE.test(l)) out.push([i + 1, l]) })
  return out
}
function normSrc(): string {
  return SRC.split('\n').map((l) => FLAG_RE.test(l) ? '  const flag = <FLAG>' : l).join('\n')
}
function fnBody(name: string): string {
  const m = SRC.match(new RegExp('async function ' + name + '\\(row: Record<string, unknown>\\): Promise<void> \\{([\\s\\S]*?)\\n\\}'))
  if (!m) throw new Error('missing fn body: ' + name)
  return m[1]
}

type Call = { kind: string; flag?: string; arg?: any }
async function runFn(name: string, row: Record<string, unknown>): Promise<Call[]> {
  const calls: Call[] = []
  const orgApi = {
    personIdentities: (flag: string) => { calls.push({ kind: 'identities', flag }); return Promise.resolve({ data: [] }) },
    personRoles: (flag: string) => { calls.push({ kind: 'roles', flag }); return Promise.resolve({ data: [] }) },
  }
  const messageApi = { startConversation: (arg: any) => { calls.push({ kind: 'startConversation', arg }); return Promise.resolve({ data: { id: 'chat-1' } }) } }
  const uni = {
    showLoading: () => {}, hideLoading: () => {}, showToast: () => {},
    navigateTo: (arg: any) => { calls.push({ kind: 'navigateTo', arg }) },
  }
  const rawBody = fnBody(name).replace(/\s+as Record<string, unknown>\[\]/g, '')
  const ctx = 'const personDetailGate = { begin: () => 1, isLatest: () => true };'
    + '\nconst detail = { value: null }; const detailError = { value: "" };'
    + '\nconst identities = { value: [] }; const roles = { value: [] };'
    + '\nconst detailLoading = { value: false }; const busyId = { value: "" };'
    + '\nfunction nameOf(row){ return String(row.name ?? "未知成员") }'
    + '\nfunction describeLoadError(msg, e){ return msg }'
    + '\nasync function ' + name + '(row) {' + rawBody + '\n}'
    + '\nreturn ' + name + '(row)'
  // eslint-disable-next-line @typescript-eslint/no-implied-eval
  const exec = new Function('orgApi', 'messageApi', 'uni', 'row', ctx)(orgApi, messageApi, uni, row) as Promise<void>
  await exec
  return calls
}

describe('R82 contacts.vue 人员标识 id 兜底修复（行为级活契约）', () => {
  it('①三点实证：门面 personSearch PATH + 后端 person_row_json 无 flag + 路由真注册', () => {
    const svc = readFileSync(resolve(import.meta.dirname, '../../services/index.ts'), 'utf8')
    const router = readFileSync(resolve(ROOT, 'backend/crates/organization_assemble_control/src/u2_router.rs'), 'utf8')
    const person = readFileSync(resolve(ROOT, 'backend/crates/organization_assemble_control/src/u2_person.rs'), 'utf8')
    expect(svc).toContain('/api/organization/assemble/control/person/list/like/mockputtopost')
    expect(router).toContain('/api/organization/assemble/control/person/list/like/mockputtopost')
    expect(router).toContain('post(u2_person::person_list_like)')
    const cols = person.slice(person.indexOf('const PERSON_COLS'), person.indexOf('const PERSON_COLS_P'))
    expect(cols).not.toMatch(/\bflag\b/)
    const j = person.slice(person.indexOf('fn person_row_json'), person.indexOf('pub async fn person_get'))
    expect(j).not.toMatch(/\bflag\b/)
  })

  it('②contacts.vue 两处 flag 行加 id 兜底，其余 script/template/style 逐字零改', () => {
    const fl = flagLines()
    expect(fl.map(([n]) => n)).toEqual([106, 172])
    for (const [, l] of fl) {
      expect(l).toContain("typeof row.flag === 'string' ? row.flag : (typeof row.id === 'string' ? row.id : '')")
    }
    expect(SHA(normSrc())).toBe(NORM_SHA)
  })

  it('③【决定性】真实 personSearch 形状（含 id 无 flag）openPerson 向身份/角色发请求且 flag 用 id 优先', async () => {
    const row = { id: 'p-007', name: '测试成员甲', mobile: '13900001234' }
    expect(Object.prototype.hasOwnProperty.call(row, 'flag')).toBe(false)
    const calls = await runFn('openPerson', row)
    expect(calls.filter(c => c.kind === 'identities').map(c => c.flag)).toEqual(['p-007'])
    expect(calls.filter(c => c.kind === 'roles').map(c => c.flag)).toEqual(['p-007'])
    const fl = readFileSync(resolve(ROOT, 'backend/crates/organization_assemble_control/src/u2_person.rs'), 'utf8')
    expect(fl).toContain('fn person_row_json')
  })

  it('④【决定性】startChat 无 flag 有 id 真发起会话；flag 优先用 flag；皆缺才 return（行为级）', async () => {
    const byId = await runFn('startChat', { id: 'p-008', name: '测试成员乙' })
    expect(byId.some(c => c.kind === 'startConversation' && c.arg === '测试成员乙')).toBe(true)
    expect(byId.some(c => c.kind === 'navigateTo' && String(c.arg.url).includes('chat-1'))).toBe(true)
    const byFlag = await runFn('startChat', { id: 'p-008', flag: 'real-flag', name: '测试成员乙' })
    expect(byFlag.some(c => c.kind === 'startConversation')).toBe(true)
    for (const c of byFlag) expect(c.flag).toBeUndefined()
    const none = await runFn('startChat', { name: '测试成员乙' })
    expect(none.some(c => c.kind === 'startConversation' || c.kind === 'navigateTo')).toBe(false)
  })

  it('⑤守卫零回归锚点：detailRace begin/isLatest + shape personSearch PATH', () => {
    const detail = readFileSync(resolve(import.meta.dirname, 'contacts.detailRace.contract.test.ts'), 'utf8')
    const shape = readFileSync(resolve(ROOT, 'mobile/src/services/shape.test.ts'), 'utf8')
    expect(detail).toContain('isLatest')
    expect(detail).toContain('personDetailGate')
    expect(shape).toContain('/api/organization/assemble/control/person/list/like/mockputtopost')
    for (const g of [detail, shape]) expect(g).not.toContain("typeof row.flag === 'string' ? row.flag : ''")
  })

  it('⑥三点实证非N/A：id 域 resolve_generic_id 与 orgNameOf 同口径复用 person.id', () => {
    expect(fnBody('openPerson')).toContain('row.id')
    expect(fnBody('startChat')).toContain('row.id')
    expect(SRC).toContain('return String(row.name ?? row.id ??')
    const helpers = readFileSync(resolve(ROOT, 'backend/crates/organization_assemble_control/src/u2_helpers.rs'), 'utf8')
    expect(helpers).toContain('pub async fn resolve_generic_id')
  })
})
