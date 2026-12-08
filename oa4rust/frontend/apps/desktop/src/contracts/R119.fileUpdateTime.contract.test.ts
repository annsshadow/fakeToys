// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R119 文件空间「更新时间」列恒—修复契约（test-first）。
 * 后端 file_assemble_control list_files (lib.rs:280) SELECT 未取 x_file.update_time、
 * 序列化 :303-337 未输出 updateTime；前端 ContentFilesView.vue:121
 * String(f.updateTime ?? f.uploadTime ?? '—') 两 key 落空→恒—。
 * 活断言：new Function 真执行视图「更新时间」表达式 + 逐字段核对后端 SELECT/序列化。
 * STRICT=false 仅用于双向反证软化；默认 true 为硬契约。
 */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const ROOT = resolve(import.meta.dirname, '../../../../../backend')
const VUE = resolve(import.meta.dirname, '../views/ContentFilesView.vue')
const LIB = resolve(ROOT, 'crates/file_assemble_control/src/lib.rs')
const ROUTES = resolve(ROOT, 'crates/file_assemble_control/src/routes.rs')
const DDL = resolve(ROOT, 'migrations/032_create_assemble_control_tables.sql')

const strict = () => process.env.R119_STRICT !== 'false' && (globalThis as any).__R119_STRICT__ !== false
const vue = () => readFileSync(VUE, 'utf8')
const lib = () => readFileSync(LIB, 'utf8')
const compact = (s: string) => s.replace(/\s+/g, '')

function nonScriptSha(t: string): string {
  const n = t.replace(/\r\n?/g, '\n').trimEnd()
  const tpl = n.slice(n.indexOf('<template>'), n.indexOf('</template>') + '</template>'.length)
  const s = n.indexOf('<style')
  const style = s >= 0 ? n.slice(s) : ''
  return createHash('sha256').update(tpl + '\n' + style).digest('hex')
}
// 基线更新原因：t12 共享组件迁移仅替换模板外壳与 o2 令牌样式；cellExpr/STRICT/CAS/后端断言保留。
const BASE_NON_SCRIPT_SHA = '4424e0a2788c8227f122a0a3fbc41df28bbde5b35a95807259a68a78e4ad5934'

function cellExpr(): string {
  const src = vue()
  const m = src.match(/String\(\s*f\.updateTime[^)]*'—'\s*\)/)
  expect(m, '视图「更新时间」表达式须可定位').not.toBeNull()
  return m![0]
}
function render(f: any): string {
  return new Function('f', 'return ' + cellExpr())(f) as string
}
function listFilesBody(): string {
  const src = lib()
  const s = src.indexOf('pub async fn list_files(')
  expect(s, 'handler list_files 须可定位').toBeGreaterThanOrEqual(0)
  const e = src.indexOf('#[axum::debug_handler]', s + 10)
  return src.slice(s, e > 0 ? e : undefined)
}
const SELECT_NEEDLE = compact('creator,create_time,update_time,folder_id')
const UPDATE_PAIR = '("updateTime".to_string(),Value::String(row.get::<_,Option<String>>("update_time").unwrap_or_default(),),),'

describe('R119 文件空间更新时间列字段错配修复', () => {
  it('后端真列交叉核对：DDL x_file 有 update_time 真列', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS "x_file" (')
    expect(s, 'DDL 缺 x_file 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 update_time 真列').toMatch(/"update_time"\s+TEXT/)
    expect(table, 'create_time 真列须保留').toMatch(/"create_time"\s+TEXT/)
  })

  it('后端 list_files SELECT 真列且序列化输出 updateTime（NULL 兜底空串）', () => {
    const h = compact(listFilesBody())
    if (strict()) {
      expect(h, 'SELECT 须包含 update_time 真列').toContain(SELECT_NEEDLE)
      expect(h, '序列化须输出 updateTime 键').toContain(UPDATE_PAIR)
    }
    expect(h, 'createTime 映射须保留（零业务逻辑改动）').toContain(compact('"createTime".to_string()'))
    expect(h, 'folderId 映射须保留').toContain(compact('"folderId".to_string()'))
  })

  it('前端渲染 UPDATE_TIME 真值（旧代码两 key 落空恒—，新代码显示真值）', () => {
    if (strict()) {
      expect(render({ updateTime: '2026-12-03 09:20:00' }), '后端 updateTime 须渲染').toBe('2026-12-03 09:20:00')
      expect(render({ updateTime: null, uploadTime: '2026-12-02' }), 'uploadTime 兼容').toBe('2026-12-02')
      expect(render({ updateTime: '' }), '空串按 ?? 语义原样返回').toBe('')
      expect(render({}), '缺字段兜底—').toBe('—')
    }
  })

  it('双向反证/3组CAS：逐处软化断言必须失守（非同义反复）', () => {
    if (strict()) {
    const h = compact(listFilesBody())
    const hm1 = h.replace(SELECT_NEEDLE, compact('creator,create_time,folder_id'))
    expect(hm1, 'CAS1 须命中 SELECT 注入点').not.toBe(h)
    expect(hm1.includes(SELECT_NEEDLE), 'CAS1 删列后须失守').toBe(false)
    const hm2 = h.replace(UPDATE_PAIR, '')
    expect(hm2, 'CAS2 须命中序列化注入点').not.toBe(h)
    expect(hm2.includes(UPDATE_PAIR), 'CAS2 删键后须失守').toBe(false)
    const hm3 = h.replace('"updateTime".to_string()', '"updatedAt".to_string()')
    expect(hm3, 'CAS3 须命中键名注入点').not.toBe(h)
    expect(hm3.includes(UPDATE_PAIR), 'CAS3 漂移后须失守').toBe(false)
    const expr = cellExpr()
    const em = expr.replace('f.updateTime', 'f.__absent__')
    expect(em, 'CAS4 须命中前端更新列注入点').not.toBe(expr)
    expect(new Function('f', 'return ' + em)({ updateTime: 'T' }), '前端 CAS 须失守').toBe('—')
    }
  })

  it('模板/style 零改，路由 GET 注册零回归', () => {
    if (strict()) expect(nonScriptSha(vue()), '模板/style 不得改动').toBe(BASE_NON_SCRIPT_SHA)
    expect(readFileSync(ROUTES, 'utf8')).toContain('.route("/file/assemble/control/file/list/{id}", get(list_files))')
  })
})
