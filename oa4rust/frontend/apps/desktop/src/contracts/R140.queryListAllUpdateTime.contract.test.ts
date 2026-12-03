// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R140 查询设计 list/all「更新时间」列恒空修复契约（test-first）。
 * 后端 query_assemble_designer query_list_all (lib.rs:2076) SELECT :2081
 * 未取 x_query_design.update_time、序列化 :2090-2114 未输出 updateTime；
 * 前端 QueryManager.vue:25 / QueryManagerDeep.vue:107 /
 * QueryStatementDesigner.vue:64 读 q.updateTime → 两 key 落空→空串。
 * 活断言：new Function 真执行三视图「更新时间」表达式 + 逐字段核对后端 SELECT/序列化。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const ROOT = resolve(import.meta.dirname, '../../../../../backend')
const LIB = resolve(ROOT, 'crates/query_assemble_designer/src/lib.rs')
const DDL = resolve(ROOT, 'migrations/032_create_assemble_control_tables.sql')
const V1 = resolve(import.meta.dirname, '../views/QueryManager.vue')
const V2 = resolve(import.meta.dirname, '../views/QueryManagerDeep.vue')
const V3 = resolve(import.meta.dirname, '../views/QueryStatementDesigner.vue')

const strict = () => process.env.R140_STRICT !== 'false' && (globalThis as any).__R140_STRICT__ !== false
const compact = (s: string) => s.replace(/\s+/g, '')

function queryListAllBody(): string {
  const src = readFileSync(LIB, 'utf8')
  const s = src.indexOf('pub async fn query_list_all(')
  expect(s, 'handler query_list_all 须可定位').toBeGreaterThanOrEqual(0)
  const e = src.indexOf('#[allow(non_snake_case)]', s + 10)
  expect(e, 'handler 边界 #[allow(non_snake_case)] 须可定位').toBeGreaterThan(s)
  return src.slice(s, e)
}

// 三视图「更新时间」读取点：字段名 + fmt 函数体（真执行，formatServerDateTime mock 恒等）
const VIEW_READS = [
  { path: V1, re: /fmtT\(\s*(\w+)\.updateTime\s*\)/, fnRe: /function fmtT\(t[^\n]*\)\s*\{([\s\S]*?)\}/ },
  { path: V2, re: /fmtTime\(\s*(\w+)\.updateTime\s*\)/, fnRe: /function fmtTime\(t[^\n]*\)\s*\{([\s\S]*?)\}/ },
  { path: V3, re: /fmtTime\(\s*(\w+)\.updateTime\s*\)/, fnRe: /function fmtTime\(t[^\n]*\)\s*\{([\s\S]*?)\}/ },
]

function readField(i: number): string {
  const m = readFileSync(VIEW_READS[i].path, 'utf8').match(VIEW_READS[i].re)
  expect(m, '视图「更新时间」读取点须可定位').not.toBeNull()
  return m![1]
}
function renderByView(i: number, value: string | undefined): string {
  const fm = readFileSync(VIEW_READS[i].path, 'utf8').match(VIEW_READS[i].fnRe)
  expect(fm, '视图 fmt 函数体须可定位').not.toBeNull()
  return new Function('t', 'formatServerDateTime', fm![1])(value, (x: string) => x) as string
}

const SELECT_NEEDLE = compact('creator,create_time,update_time FROM x_query_design')
const UPDATE_PAIR =
  '("updateTime".to_string(),Value::String(row.get::<_,Option<String>>("update_time").unwrap_or_default(),),),'

describe('R140 查询设计 list/all 更新时间字段错配修复', () => {
  it('后端真列交叉核对：DDL x_query_design 有 update_time 真列', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS "x_query_design" (')
    expect(s, 'DDL 缺 x_query_design 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 update_time 真列').toMatch(/"update_time"\s+TEXT/)
    expect(table, 'create_time 真列须保留').toMatch(/"create_time"\s+TEXT/)
  })

  it('后端 query_list_all SELECT 真列且序列化输出 updateTime（NULL 兜底空串）', () => {
    const h = compact(queryListAllBody())
    if (strict()) {
      expect(h, 'SELECT 须包含 update_time 真列').toContain(SELECT_NEEDLE)
      expect(h, '序列化须输出 updateTime 键').toContain(UPDATE_PAIR)
    }
    expect(h, 'createTime 映射须保留（零业务逻辑改动）').toContain(compact('"createTime".to_string()'))
    expect(h, 'legacy_success 分页结构须保留').toContain('legacy_success')
  })

  it('前端三视图渲染 updateTime 真值（后端缺字段→空串，补字段→真值）', () => {
    const T = '2026-12-03 09:20:00'
    if (strict()) {
      for (let i = 0; i < 3; i++) {
        expect(readField(i), '视图读取点变量名').toMatch(/^[qs]$/)
        expect(renderByView(i, T)).toBe(T)
        expect(renderByView(i, '')).toBe('')
        expect(renderByView(i, undefined)).toBe('')
      }
    }
  })

  it('双向反证/3组CAS：逐处软化断言必须失守（非同义反复）', () => {
    if (strict()) {
      const h = compact(queryListAllBody())
      const hm1 = h.replace(SELECT_NEEDLE, compact('creator,create_time FROM x_query_design'))
      expect(hm1, 'CAS1 须命中 SELECT 注入点').not.toBe(h)
      expect(hm1.includes(SELECT_NEEDLE), 'CAS1 删列后须失守').toBe(false)
      const hm2 = h.replace(UPDATE_PAIR, '')
      expect(hm2, 'CAS2 须命中序列化注入点').not.toBe(h)
      expect(hm2.includes(UPDATE_PAIR), 'CAS2 删键后须失守').toBe(false)
      const hm3 = h.replace('"updateTime".to_string()', '"updatedAt".to_string()')
      expect(hm3, 'CAS3 须命中键名注入点').not.toBe(h)
      expect(hm3.includes(UPDATE_PAIR), 'CAS3 漂移后须失守').toBe(false)
      const src = readFileSync(V1, 'utf8')
      const expr = src.match(VIEW_READS[0].re)![0]
      const inner = expr.slice(expr.indexOf('(') + 1, expr.lastIndexOf(')'))
      const driftInner = inner.replace('updateTime', '__absent__')
      const casT = '2026-12-03 09:20:00'
      const obj: any = { updateTime: casT }
      expect(new Function('q', 'return ' + inner)(obj)).toBe(casT)
      expect(new Function('q', 'return ' + driftInner)(obj)).toBeUndefined()
      expect(driftInner, 'CAS4 须命中前端读取点').not.toBe(inner)
    }
  })

  it('三视图读取点/函数体零回归 + 两条 GET 路由注册零改动', () => {
    if (strict()) {
      for (let i = 0; i < 3; i++) {
        expect(readFileSync(VIEW_READS[i].path, 'utf8')).toMatch(VIEW_READS[i].re)
      }
      const src = readFileSync(LIB, 'utf8')
      expect(src).toContain('.route("/api/query/assemble/designer/list/all", get(query_list_all))')
      expect(src).toContain('.route("/api/query/assemble/designer/query/list/all", get(crate::query_list_all))')
    }
  })
})
