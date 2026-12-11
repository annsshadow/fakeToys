// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

/**
 * R599：H5 通讯录「单位」「群组」两维度的数据源契约。
 * 单位端点必须读对象数组（裸 id 无法渲染名称），群组端点必须走 o2 mockputtopost 的 GET 别名
 * （直连 /group/list/like 的 handler 用 Json(body) 提取器，GET 无 body 会 415）。
 */
describe('R599 H5 通讯录单位/群组维度数据源', () => {
  const repoRoot = resolve(import.meta.dirname, '../../../..')
  const servicesSrc = readFileSync(resolve(repoRoot, 'mobile/src/services/index.ts'), 'utf8')
  const whitelistSrc = readFileSync(resolve(repoRoot, 'tests/contracts/mobile-endpoints.test.ts'), 'utf8')
  const contactsSrc = readFileSync(resolve(import.meta.dirname, 'contacts.vue'), 'utf8')
  const orgEndpointsSrc = readFileSync(
    resolve(repoRoot, 'backend/crates/organization_assemble_express/src/endpoints_org.rs'),
    'utf8',
  )
  const orgControlLibSrc = readFileSync(
    resolve(repoRoot, 'backend/crates/organization_assemble_control/src/lib.rs'),
    'utf8',
  )

  const UNIT_OBJECT = '/unit/list/all/object'
  const GROUP_MOCK = '/organization/assemble/control/group/list/like/mockputtopost'

  const lineOf = (src: string, method: 'unitList' | 'groupList'): string =>
    (src.split('\n').find((line) => new RegExp('^\\s*' + method + ':\\s*\\(\\)\\s*=>').test(line)) ?? '').trim()
  const endpointOf = (line: string): string => /'([^']+)'/.exec(line)?.[1] ?? ''
  const unitOk = (src: string): boolean =>
    lineOf(src, 'unitList').startsWith('unitList:') && endpointOf(lineOf(src, 'unitList')) === UNIT_OBJECT
  const groupOk = (src: string): boolean =>
    lineOf(src, 'groupList').startsWith('groupList:') && endpointOf(lineOf(src, 'groupList')) === GROUP_MOCK
  const allowEntries = (src: string): string[] =>
    src
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line.startsWith("'"))
  const hasEntry = (src: string, entry: string): boolean => allowEntries(src).includes("'" + entry + "',")

  it('① services 的 unitList 读对象数组、groupList 走 mockputtopost，函数名一字未改', () => {
    expect(lineOf(servicesSrc, 'unitList').startsWith('unitList:')).toBe(true)
    expect(lineOf(servicesSrc, 'groupList').startsWith('groupList:')).toBe(true)
    expect(endpointOf(lineOf(servicesSrc, 'unitList'))).toBe(UNIT_OBJECT)
    expect(endpointOf(lineOf(servicesSrc, 'groupList'))).toBe(GROUP_MOCK)
  })

  it('② 白名单恰好含两条新路径，且不再含两条旧路径（行级精确匹配）', () => {
    expect(hasEntry(whitelistSrc, UNIT_OBJECT)).toBe(true)
    expect(hasEntry(whitelistSrc, GROUP_MOCK)).toBe(true)
    expect(hasEntry(whitelistSrc, '/unit/list/all')).toBe(false)
    expect(hasEntry(whitelistSrc, '/organization/assemble/control/group/list/like')).toBe(false)
  })

  it('③ 三点实证：单位裸 id 端点只 SELECT id、对象端点 SELECT 名称、群组 GET 别名已注册', () => {
    const bareStart = orgEndpointsSrc.indexOf('pub async fn unit_list_all(')
    const objectStart = orgEndpointsSrc.indexOf('pub async fn unit_list_all_object(')
    expect(bareStart).toBeGreaterThan(-1)
    expect(objectStart).toBeGreaterThan(bareStart)
    const bareBody = orgEndpointsSrc.slice(bareStart, objectStart)
    const objectBody = orgEndpointsSrc.slice(objectStart, orgEndpointsSrc.indexOf('\nasync fn ', objectStart))
    expect(bareBody).toContain('SELECT id FROM x_org_unit')
    expect(bareBody).not.toContain('SELECT id, name')
    expect(objectBody).toContain('SELECT id, name, parent_id, level FROM x_org_unit')
    expect(orgControlLibSrc).toContain(
      '.route("/organization/assemble/control/group/list/like/mockputtopost", get(group_list_like_mockputtopost))',
    )
  })

  it('④ 页面调用点仍在，openUnit 仍以 row.id 作为单位标识', () => {
    expect(contactsSrc).toContain('orgApi.unitList()')
    expect(contactsSrc).toContain('orgApi.groupList()')
    expect(contactsSrc).toContain("String(row.id ?? row.name ?? '')")
  })

  it('⑤ 行为级：对象形状的单位行能经 nested 回落把 2 人写进 unitPeople', async () => {
    const start = contactsSrc.indexOf('async function openUnit(')
    const end = contactsSrc.indexOf('function closeUnitPeople', start)
    expect(start).toBeGreaterThan(-1)
    expect(end).toBeGreaterThan(start)
    const openUnitJs = contactsSrc
      .slice(start, end)
      .replace('(row: Record<string, unknown>): Promise<void>', '(row)')
      .replace('loadList<Record<string, unknown>>', 'loadList')
    const calls: { direct: string[][]; nested: string[][] } = { direct: [], nested: [] }
    const orgApi = {
      personByUnitDirect: async (units: string[]) => {
        calls.direct.push(units)
        return { data: [] as Record<string, unknown>[] }
      },
      personByUnitNested: async (units: string[]) => {
        calls.nested.push(units)
        return { data: [{ id: 'p-1', name: '甲' }, { id: 'p-2', name: '乙' }] }
      },
    }
    const orgNameOf = (row: Record<string, unknown>) => String(row.name ?? row.id ?? '未命名')
    const unitPeopleGate = { begin: () => 1, isLatest: () => true }
    const unitPeople = { value: [] as Record<string, unknown>[] }
    const unitPeopleName = { value: '' }
    const unitPeopleTarget = { value: null as Record<string, unknown> | null }
    const unitPeopleError = { value: '' }
    const unitPeopleLoading = { value: false }
    const loadList = async (fn: () => Promise<{ data?: Record<string, unknown>[] }>) => {
      const res = await fn()
      return { ok: true, rows: res.data ?? [], error: '' }
    }
    const factory = new Function(
      'orgApi',
      'orgNameOf',
      'unitPeopleGate',
      'unitPeople',
      'unitPeopleName',
      'unitPeopleTarget',
      'unitPeopleError',
      'unitPeopleLoading',
      'loadList',
      'return ' + openUnitJs,
    ) as (...args: unknown[]) => (row: Record<string, unknown>) => Promise<void>
    const run = factory(
      orgApi,
      orgNameOf,
      unitPeopleGate,
      unitPeople,
      unitPeopleName,
      unitPeopleTarget,
      unitPeopleError,
      unitPeopleLoading,
      loadList,
    )
    await run({ id: 'u-1', name: '研发部' })
    expect(calls.direct).toEqual([['u-1']])
    expect(calls.nested).toEqual([['u-1']])
    expect(unitPeople.value.map((p) => p.name)).toEqual(['甲', '乙'])
    expect(unitPeopleName.value).toBe('研发部')
  })

  it('反证一：unitList 退回 /unit/list/all 时 ① 的判据失守', () => {
    const mutated = servicesSrc.replace(
      "unitList: () => list(mapi.get<UnitRow[]>('" + UNIT_OBJECT + "')),",
      "unitList: () => list(mapi.get<UnitRow[]>('/unit/list/all')),",
    )
    expect(mutated).not.toBe(servicesSrc)
    expect(unitOk(mutated)).toBe(false)
  })

  it('反证二：groupList 退回 /group/list/like 时 ① 的判据失守', () => {
    const mutated = servicesSrc.replace(
      "groupList: () => list(mapi.get<NamedRow[]>('" + GROUP_MOCK + "')),",
      "groupList: () => list(mapi.get<NamedRow[]>('/organization/assemble/control/group/list/like')),",
    )
    expect(mutated).not.toBe(servicesSrc)
    expect(groupOk(mutated)).toBe(false)
  })

  it('反证三：白名单删掉 /unit/list/all/object 时 ② 的判据失守', () => {
    const mutated = whitelistSrc.replace("  '" + UNIT_OBJECT + "',\n", '')
    expect(mutated).not.toBe(whitelistSrc)
    expect(hasEntry(mutated, UNIT_OBJECT)).toBe(false)
  })
})
