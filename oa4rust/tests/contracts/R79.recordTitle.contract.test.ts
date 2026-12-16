// @vitest-environment jsdom
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R79 T-03：移动端流转记录标题恒显示 UUID 的行为级活契约。
// t20 把两处手写 Map::from_iter 收敛为 RecordRow::from_row 后，本测试从「锁死 Map
// 实现字符串」改为「核对 DTO 契约」：serde 键 == SELECT 别名、from_row 字段←真列、
// handler/core 都返回 RecordRow，并与 Rust 守卫
// src/tests.rs::r79_record_title_serialization_tests 双层设防。判据强度不降：
// 四键严格集合、title←xtitle 及三字段各自锁列、禁伪字段、外层 SELECT 恰好四列
// （xjob 已收窄）、真标题进 DOM、前端消费链零改。

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

// 双向反证开关：默认 true 保持硬断言；反证步骤临时改 false 证明断言确为拦点。
const STRICT = true

// C3 拆分后 record 族 handler / core 在 record.rs（lib.rs 只剩模块声明与 router）。
const recordPath = resolve(
  import.meta.dirname,
  '../../backend/crates/processplatform_assemble_surface/src/record.rs',
)
const dtoPath = resolve(
  import.meta.dirname,
  '../../backend/crates/processplatform_assemble_surface/src/dto/record.rs',
)
const routesPath = resolve(
  import.meta.dirname,
  '../../backend/crates/processplatform_assemble_surface/src/routes.rs',
)
const vuePath = resolve(import.meta.dirname, '../../mobile/src/pages/process/process.vue')
const svcPath = resolve(import.meta.dirname, '../../mobile/src/services/index.ts')
const recordSrc = readFileSync(recordPath, 'utf8')
const dtoSrc = readFileSync(dtoPath, 'utf8')
const routesSrc = readFileSync(routesPath, 'utf8')
const vueSrc = readFileSync(vuePath, 'utf8')
const svcSrc = readFileSync(svcPath, 'utf8')

function between(src: string, start: string, end: string): string {
  const s = src.indexOf(start)
  if (s < 0) throw new Error(`missing ${start}`)
  const e = src.indexOf(end, s + start.length)
  if (e < 0) throw new Error(`missing ${end} after ${start}`)
  return src.slice(s, e)
}
function compact(s: string): string {
  return s.replace(/\s+/g, '')
}

const HANDLER_START = 'pub async fn record_list_workorworkcompleted_workOrWorkCompleted('
const HANDLER_END =
  '#[allow(non_snake_case)]\npub(crate) async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core('
const CORE_START =
  'pub(crate) async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core('
const CORE_END =
  '#[allow(non_snake_case)]\npub async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size('

const handler = between(recordSrc, HANDLER_START, HANDLER_END)
const core = between(recordSrc, CORE_START, CORE_END)

// ── DTO 契约抽取（替代旧的 Map::from_iter 字符串锁死） ──────────────────────
function dtoBody(src: string): string {
  const s = src.indexOf('pub struct RecordRow {')
  if (s < 0) throw new Error('missing RecordRow struct')
  const e = src.indexOf('\n}', s)
  if (e < 0) throw new Error('unterminated RecordRow struct')
  return src.slice(s, e)
}

function snakeToCamel(s: string): string {
  return s.replace(/_([a-z])/g, (_, c: string) => c.toUpperCase())
}

/** serde 键：struct 字段名经 camelCase rename 后的导出键。 */
function dtoKeys(src: string): string[] {
  expect(src).toMatch(/#\[serde\(rename_all = "camelCase"\)\]/)
  const keys: string[] = []
  const re = /pub\s+([a-z][a-z0-9_]*)\s*:\s*String/g
  const body = dtoBody(src)
  let m: RegExpExecArray | null
  while ((m = re.exec(body))) keys.push(snakeToCamel(m[1]))
  return keys
}

/** from_row 中某字段读取的真实列（compact 后匹配 `field:row.get::<_,Option<String>>("col")`）。 */
function dtoColumnFor(src: string, snakeField: string): string {
  const c = compact(src)
  const re = new RegExp(snakeField + ':row\\.get::<_,Option<String>>\\("([^"]+)"\\)')
  const m = c.match(re)
  if (!m) throw new Error(`missing from_row read for ${snakeField}`)
  return m[1]
}

/** 外层 SELECT 别名：query 第一个 SELECT → FROM(SELECT 之间的顶层投影列。 */
function outerSelectAliases(block: string): string[] {
  const c = compact(block)
  const s = c.indexOf('SELECT')
  if (s < 0) throw new Error('missing SELECT')
  const e = c.indexOf('FROM(SELECT', s)
  if (e < 0) throw new Error('missing FROM(SELECT')
  return c
    .slice(s + 'SELECT'.length, e)
    .split(',')
    .map((x) => x.replace(/\\/g, '').replace(/"/g, '').trim())
    .filter(Boolean)
}

// 字段（DTO snake 名）→ 真列；title←xtitle 是 R79 的核心修复。
const FIELD_COLUMNS: Array<[string, string]> = [
  ['id', 'xid'],
  ['title', 'xtitle'],
  ['create_time', 'xcreateTime'],
  ['update_time', 'xupdateTime'],
]
// 收窄后的外层 SELECT 恰好四列（旧五列的 xjob 从未序列化，t20 已删）。
const SELECT_COLS = ['xid', 'xtitle', 'xcreateTime', 'xupdateTime']
const BANNED = ['status', 'source', 'text', 'opinion', 'description', 'person', 'name', 'job']

const REAL_TITLE_1 = 'R79-预算审批流转通过'
const REAL_TITLE_2 = 'R79-采购合同已驳回'
const FAKE_UUID_1 = '00000000-0000-4000-8000-000000000079'
const FAKE_UUID_2 = '00000000-0000-4000-8000-000000000080'

function textOf(row: Record<string, unknown>, keys: string[], fallback = ''): string {
  for (const k of keys) {
    const v = row[k]
    if (typeof v === 'string' && v) return v
  }
  return fallback
}

function mockRecord(title: string, id: string, fields: string[]): Record<string, unknown> {
  const row: Record<string, unknown> = {}
  for (const f of fields) {
    if (f === 'title') row[f] = title
    else if (f === 'id') row[f] = id
    else row[f] = '2026-12-03 10:00:00'
  }
  return row
}

describe('R79 流转记录 xtitle 真列映射（行为级活断言）', () => {
  it('列表 handler 与分页 core 两处复用 RecordRow：四字段各锁真列、禁伪字段、外层 SELECT 恰好四列', () => {
    // 两处都必须返回并映射 DTO，不得回到手写 Value/Map。
    for (const [name, block] of [
      ['handler', handler],
      ['core', core],
    ] as const) {
      expect(block).toContain('ActionResult<Vec<RecordRow>>')
      expect(block).toContain('RecordRow::from_row')
      expect(block).not.toContain('Map::from_iter')
      expect(block).not.toContain('Value::String')
      expect(outerSelectAliases(block)).toEqual(SELECT_COLS)
      // xjob 仍可出现在内层子查询（算 xwork），但不得进入外层投影。
      expect(outerSelectAliases(block)).not.toContain('xjob')
      expect(name.length).toBeGreaterThan(0)
    }
    // 字段←真列映射从 DTO 抽，逐字段锁死；title←xtitle 是核心修复。
    for (const [snake, column] of FIELD_COLUMNS) {
      expect(dtoColumnFor(dtoSrc, snake)).toBe(column)
    }
    if (STRICT) {
      // 反证：把 DTO 的 title 列改掉后，抽取结果必须跟着变，证明断言确为拦点。
      const mutated = dtoSrc.replace('("xtitle")', '("xjob")')
      expect(dtoColumnFor(mutated, 'title')).toBe('xjob')
      expect(dtoColumnFor(mutated, 'title')).not.toBe('xtitle')
    }
    // 禁伪字段：handler/core/DTO 三处都不得出现。
    for (const bogus of BANNED) {
      expect(handler).not.toContain(`"${bogus}".to_string()`)
      expect(core).not.toContain(`"${bogus}".to_string()`)
      expect(dtoSrc).not.toContain(`pub ${bogus}:`)
    }
  })

  it('RecordRow 的 serde 键严格为 id/title/createTime/updateTime，禁端点外字段自证', () => {
    const keys = dtoKeys(dtoSrc)
    if (STRICT) {
      for (const f of ['id', 'title', 'createTime', 'updateTime']) expect(keys).toContain(f)
      expect([...keys].sort()).toEqual(['createTime', 'id', 'title', 'updateTime'])
    } else {
      expect(keys).toContain('id')
    }
    for (const bogus of BANNED) expect(keys).not.toContain(bogus)
  })

  it('jsdom 真标题进 DOM 且 UUID/占位消失；旧三字段形状诚实退化为 UUID', () => {
    // 序列化键从 DTO 抽（旧实现从 handler 的 Map 抽，收敛后已无 Map）。
    const fields = dtoKeys(dtoSrc)
    const real = mockRecord(REAL_TITLE_1, FAKE_UUID_1, fields)
    const host = document.createElement('div')
    host.textContent = textOf(real, ['title', 'id'], '记录')
    document.body.appendChild(host)
    if (STRICT) {
      expect(host.textContent).toBe(REAL_TITLE_1)
      expect(host.textContent).not.toContain(FAKE_UUID_1)
      expect(host.textContent).not.toBe('记录')
      expect(document.body.innerHTML).toContain(REAL_TITLE_1)
      const real2 = mockRecord(REAL_TITLE_2, FAKE_UUID_2, dtoKeys(dtoSrc))
      expect(textOf(real2, ['title', 'id'], '记录')).toBe(REAL_TITLE_2)
    } else {
      expect(typeof host.textContent).toBe('string')
    }
    const hollow = { id: FAKE_UUID_1, createTime: 'x', updateTime: 'x' }
    expect(textOf(hollow, ['title', 'id'], '记录')).toBe(FAKE_UUID_1)
    document.body.removeChild(host)
  })

  it('前端零改消费链 + 门面/路由/守卫零回归', () => {
    // 流转记录消费链：仅锁定消费语义（字段键/回退值），不锁定循环变量名（r→rc 无害重命名）
    const recordsLoop = between(vueSrc, 'in detailRecords"', '</view>')
    expect(recordsLoop).toMatch(/textOf\(\s*\w+\s*,\s*\['title',\s*'id'\]\s*,\s*'记录'\s*\)/)
    expect(recordsLoop).toMatch(/textOf\(\s*\w+\s*,\s*\['createTime'\]\s*\)/)
    expect(svcSrc).toContain('/processplatform/assemble/surface/record/list/workorworkcompleted/${workId}')
    expect(routesSrc).toContain(
      '.route("/processplatform/assemble/surface/record/list/workorworkcompleted/{workOrWorkCompleted}", get(record_list_workorworkcompleted_workOrWorkCompleted))',
    )
    expect(recordSrc).toContain('record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core(')
    expect(recordSrc).toContain('record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_p4(')
    expect(recordSrc).toContain('record_id_manage')
    expect(recordSrc).toContain('record_id_manage_mockdeletetoget')
  })
})
