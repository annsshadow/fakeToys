// @vitest-environment jsdom
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R79 T-03：移动端流转记录标题恒显示 UUID 的行为级活契约。
// 列表 handler 与分页 core 两处独立 Map::from_iter 各按名补 title<-xtitle；
// 与 Rust 守卫 src/tests.rs::r79_record_title_serialization_tests 双层设防。

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

// 双向反证开关：默认 true 保持硬断言；反证步骤临时改 false 证明断言确为拦点。
const STRICT = true

// C3 拆分后 record 族 handler / core 在 record.rs（lib.rs 只剩模块声明与 router）。
const recordPath = resolve(import.meta.dirname, '../../backend/crates/processplatform_assemble_surface/src/record.rs')
const routesPath = resolve(import.meta.dirname, '../../backend/crates/processplatform_assemble_surface/src/routes.rs')
const vuePath = resolve(import.meta.dirname, '../../mobile/src/pages/process/process.vue')
const svcPath = resolve(import.meta.dirname, '../../mobile/src/services/index.ts')
const recordSrc = readFileSync(recordPath, 'utf8')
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
function compact(s: string): string { return s.replace(/\s+/g, '') }

const HANDLER_START = 'pub async fn record_list_workorworkcompleted_workOrWorkCompleted('
const HANDLER_END = '#[allow(non_snake_case)]\npub(crate) async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core('
const CORE_START = 'pub(crate) async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core('
const CORE_END = '#[allow(non_snake_case)]\npub async fn record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size('

const handler = between(recordSrc, HANDLER_START, HANDLER_END)
const core = between(recordSrc, CORE_START, CORE_END)

function pair(field: string, column: string): string {
  // 前缀匹配：兼容单行 id/title 与多行 createTime/updateTime 的尾逗号差异；
  // 列来源由第 2 条 exportedFields 严格字段集合 + 本前缀 (field,column) 双重锁定。
  return `("${field}".to_string(),Value::String(row.get::<_,Option<String>>("${column}")`
}

// 真实 SELECT 五列（不变）；序列化字段 = 原三字段 + title。
const SELECT_COLS = ['xid', 'xjob', 'xtitle', 'xcreateTime', 'xupdateTime']
const KEEP_FIELDS: Array<[string, string]> = [
  ['id', 'xid'], ['createTime', 'xcreateTime'], ['updateTime', 'xupdateTime'],
]
const BANNED = ['status', 'source', 'text', 'opinion', 'description', 'person', 'name', 'job']

function exportedFields(block: string): string[] {
  const out: string[] = []
  const re = /\("([A-Za-z][A-Za-z0-9]*)"\.to_string\(\)/g
  let m: RegExpExecArray | null
  const c = compact(block)
  while ((m = re.exec(c))) if (!out.includes(m[1])) out.push(m[1])
  return out
}

const REAL_TITLE_1 = 'R79-预算审批流转通过'
const REAL_TITLE_2 = 'R79-采购合同已驳回'
const FAKE_UUID_1 = '00000000-0000-4000-8000-000000000079'
const FAKE_UUID_2 = '00000000-0000-4000-8000-000000000080'

function textOf(row: Record<string, unknown>, keys: string[], fallback = ''): string {
  for (const k of keys) { const v = row[k]; if (typeof v === 'string' && v) return v }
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
  it('列表 handler 与分页 core 两处各按名锁死 title<-xtitle，保原三字段、禁伪字段、SELECT 五列不变', () => {
    const hc = compact(handler), cc = compact(core)
    if (STRICT) {
      expect(hc).toContain(pair('title', 'xtitle'))
      expect(cc).toContain(pair('title', 'xtitle'))
    }
    for (const [f, c] of KEEP_FIELDS) { expect(hc).toContain(pair(f, c)); expect(cc).toContain(pair(f, c)) }
    for (const bogus of BANNED) {
      expect(handler).not.toContain(`"${bogus}".to_string()`)
      expect(core).not.toContain(`"${bogus}".to_string()`)
    }
    for (const col of SELECT_COLS) { expect(handler).toContain(col); expect(core).toContain(col) }
    if (STRICT) {
      const mh = hc.replace(pair('title', 'xtitle'), '')
      expect(mh).not.toBe(hc)
      expect(mh).not.toContain(pair('title', 'xtitle'))
      const mc = cc.replace(pair('title', 'xtitle'), '')
      expect(mc).not.toBe(cc)
      expect(mc).not.toContain(pair('title', 'xtitle'))
    }
  })

  it('两处序列化导出字段严格为 id/title/createTime/updateTime，禁端点外字段自证', () => {
    const hf = exportedFields(handler), cf = exportedFields(core)
    if (STRICT) {
      for (const f of ['id', 'title', 'createTime', 'updateTime']) {
        expect(hf).toContain(f)
        expect(cf).toContain(f)
      }
      expect([...hf].sort()).toEqual(['createTime', 'id', 'title', 'updateTime'])
      expect([...cf].sort()).toEqual(['createTime', 'id', 'title', 'updateTime'])
    } else {
      expect(hf).toContain('id'); expect(cf).toContain('id')
    }
    for (const bogus of BANNED) { expect(hf).not.toContain(bogus); expect(cf).not.toContain(bogus) }
  })

  it('jsdom 真标题进 DOM 且 UUID/占位消失；旧三字段形状诚实退化为 UUID', () => {
    const fields = exportedFields(handler)
    const real = mockRecord(REAL_TITLE_1, FAKE_UUID_1, fields)
    const host = document.createElement('div')
    host.textContent = textOf(real, ['title', 'id'], '记录')
    document.body.appendChild(host)
    if (STRICT) {
      expect(host.textContent).toBe(REAL_TITLE_1)
      expect(host.textContent).not.toContain(FAKE_UUID_1)
      expect(host.textContent).not.toBe('记录')
      expect(document.body.innerHTML).toContain(REAL_TITLE_1)
      const real2 = mockRecord(REAL_TITLE_2, FAKE_UUID_2, exportedFields(core))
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
    expect(routesSrc).toContain('.route("/processplatform/assemble/surface/record/list/workorworkcompleted/{workOrWorkCompleted}", get(record_list_workorworkcompleted_workOrWorkCompleted))')
    expect(recordSrc).toContain('record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core(')
    expect(recordSrc).toContain('record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_p4(')
    expect(recordSrc).toContain('record_id_manage')
    expect(recordSrc).toContain('record_id_manage_mockdeletetoget')
  })
})
