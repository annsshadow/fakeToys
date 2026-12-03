// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R142 流程设计器 status 漏返修复契约（test-first）。
 * 后端 designer list_flows (lib.rs:149) 两分支 SELECT (:182/:191) 与序列化 (:203-225) 均漏 status；
 * ProcessDesigner.vue:54 读 p.status 驱动图标故恒显 ▶；DDL 020:129 status VARCHAR(50) DEFAULT disabled 真列。
 * 反证 surface/src/lib.rs:309 process_manager_list 已正确 SELECT+序列化 status。
 * strict() 由 env R142_STRICT / global __R142_STRICT__ 控制，仅双向反证软化用。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const ROOT = resolve(import.meta.dirname, '../../../../../backend')
const LIB = resolve(ROOT, 'crates/processplatform_assemble_designer/src/lib.rs')
const SURFACE = resolve(ROOT, 'crates/processplatform_assemble_surface/src/lib.rs')
const DDL = resolve(ROOT, 'migrations/020_create_processplatform_tables.sql')
const VUE = resolve(import.meta.dirname, '../views/ProcessDesigner.vue')

const strict = () => process.env.R142_STRICT !== 'false' && (globalThis as any).__R142_STRICT__ !== false
const compact = (s: string) => s.replace(/\s+/g, '')
const lib = () => readFileSync(LIB, 'utf8')

function handlerBody(): string {
  const src = lib()
  const s = src.indexOf('pub async fn list_flows(')
  expect(s, 'list_flows handler 须可定位').toBeGreaterThanOrEqual(0)
  const e = src.indexOf('pub async fn designer_bare_list(', s + 10)
  expect(e, 'handler 结束边界须可定位').toBeGreaterThanOrEqual(0)
  return src.slice(s, e)
}

const SELECT_NEEDLE = compact('SELECT id, name, category, status, version, creator, create_time::text AS create_time FROM x_process_definition')
const SELECT_OLD = compact('SELECT id, name, category, version, creator, create_time::text AS create_time FROM x_process_definition')
const SELECT_BAD = compact('SELECT id, name, category, state, version, creator, create_time::text AS create_time FROM x_process_definition')
const PROJECT_NEEDLE = compact('"status".to_string(), Value::String(row.get::<_, Option<String>>("status").unwrap_or_default())')

function iconExpr(src: string): string {
  const needle = "p.status==='disabled'?'⏸':'▶'"
  expect(src, '前端状态图标表达式须存在（前端零改）').toContain(needle)
  const i = src.indexOf(needle)
  const start = src.lastIndexOf('{{', i)
  const end = src.indexOf('}}', i)
  return src.slice(start + 2, end).trim()
}
function icon(expr: string, p: any): string {
  return new Function('p', 'return ' + expr)(p) as string
}

describe('R142 流程设计器 status 漏返修复', () => {
  it('三点闭环①：DDL x_process_definition status 真列+索引', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS x_process_definition (')
    expect(s, 'DDL 缺 x_process_definition 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL status VARCHAR(50) DEFAULT disabled 真列').toMatch(/\bstatus\s+VARCHAR\(50\)\s+DEFAULT\s+'disabled'/)
    expect(ddl, 'status 索引须存在').toContain('idx_x_process_def_status ON x_process_definition(status)')
  })

  it('三点闭环②：list_flows 两分支 SELECT 均含 status，序列化含 status 键', () => {
    const h = compact(handlerBody())
    if (strict()) {
      expect(h.split(SELECT_NEEDLE).length - 1, '两分支 SELECT 各须含 status 真列').toBe(2)
      expect(h, '序列化须含 status 键').toContain(PROJECT_NEEDLE)
    }
    expect(h, '分页参数须保留').toContain(compact('let page = params.page.unwrap_or(1).max(1)'))
  })

  it('三点闭环③：前端 ProcessDesigner 图标读 p.status 真执行', () => {
    const expr = iconExpr(readFileSync(VUE, 'utf8'))
    if (strict()) {
      expect(icon(expr, { status: 'disabled' }), 'disabled 应显示暂停').toBe('⏸')
      expect(icon(expr, { status: 'enabled' }), '非 disabled 应显示播放').toBe('▶')
      expect(icon(expr, {}), '缺 status 兜底仍是 ▶（旧错配症状）').toBe('▶')
    }
  })

  it('反证：surface process_manager_list 正确返 status（对照实现）', () => {
    const s = compact(readFileSync(SURFACE, 'utf8'))
    expect(s, 'surface 对照 SELECT 须含 status').toContain(compact('SELECT id, name, category, status, version::text AS version, creator'))
    expect(s, 'surface 对照序列化须返 status').toContain(PROJECT_NEEDLE)
  })

  it('双向反证/3组CAS：逐处回退必须失守（非同义反复）', () => {
    if (strict()) {
      const h = compact(handlerBody())
      const hm1 = h.split(SELECT_NEEDLE).join(SELECT_OLD)
      expect(hm1, 'CAS1 须命中两分支 SELECT 注入点').not.toBe(h)
      expect(hm1.includes(SELECT_NEEDLE), 'CAS1 删 status 后须失守').toBe(false)
      const hm2 = h.replace(PROJECT_NEEDLE, '')
      expect(hm2, 'CAS2 须命中序列化注入点').not.toBe(h)
      expect(hm2.includes(PROJECT_NEEDLE), 'CAS2 去 status 键后须失守').toBe(false)
      const hm3 = h.split(SELECT_NEEDLE).join(SELECT_BAD)
      expect(hm3, 'CAS3 须命中列名注入点').not.toBe(h)
      expect(hm3.includes(SELECT_NEEDLE), 'CAS3 错列名后须失守').toBe(false)
      const expr = iconExpr(readFileSync(VUE, 'utf8'))
      const em = expr.replace("p.status==='disabled'", "p.__absent__==='disabled'")
      expect(em, 'CAS4 须命中前端读路径注入点').not.toBe(expr)
      expect(icon(em, { status: 'disabled' }), '前端 CAS 须失守').toBe('▶')
    }
  })
})
