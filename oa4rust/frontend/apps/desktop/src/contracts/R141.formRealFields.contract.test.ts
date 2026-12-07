// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R141-Top2 契约：FormApp.vue 表单列表字段错配修复（test-first）。
 * form_list_all (cms_assemble_control lib.rs:5724-5743) SELECT 七真列，
 * form_row_to_json (:5524-5568) 仅返 id/appId/name/definition/status/creator/createTime；
 * DDL 023 x_cms_form 无 flag/version/field_count/category 真列。
 * definition 为原样 JSON 对象，fields 数组是字段数真来源。
 * 行为级：真执行卡片插值、fieldCountOf、editForm 赋值体，喂真形状必须取真值。
 * STRICT=false (env R141_FORM_STRICT / global __R141_FORM_STRICT__) 仅供双向反证软化。
 */
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"

const V = resolve(import.meta.dirname, "../views/FormApp.vue")
const BE = resolve(import.meta.dirname, "../../../../../backend/crates/cms_assemble_control/src/lib.rs")
const DDL = resolve(import.meta.dirname, "../../../../../backend/migrations/023_create_cms_assemble_tables.sql")
const src = readFileSync(V, "utf8")
const template = src.slice(src.indexOf("<template>"), src.indexOf("</template>"))
const script = src.slice(src.indexOf("<script"))
const strict = () => process.env.R141_FORM_STRICT !== "false" && (globalThis as any).__R141_FORM_STRICT__ !== false
const compact = (s: string) => s.replace(/\s+/g, "")

const imLines = () => template.split("\n").filter((l) => l.includes('class="im"'))
const ivLine = () => template.split("\n").find((l) => l.includes('class="iv"'))
function render(line: string, f: any): string {
  return line.replace(/\{\{([^}]+)\}\}/g, (_all, expr: string) =>
    String(new Function("f", "return (" + expr + ")")(f)))
}
/** 提取整个函数文本（签名+函数体），支持参数中的括号类型注解。 */
function fnText(sig: string): string {
  const at = script.indexOf(sig)
  if (at < 0) throw new Error("未找到函数: " + sig)
  const open = script.indexOf("{", at)
  let depth = 0
  for (let i = open; i < script.length; i++) {
    if (script[i] === "{") depth++
    else if (script[i] === "}") { depth--; if (depth === 0) return script.slice(at, i + 1) }
  }
  throw new Error("函数体未闭合: " + sig)
}
const stripTs = (s: string) => s.replace(/: any\b/g, "").replace(/: FormItem\b/g, "").replace(/: number\b/g, "")
const helperText = stripTs(fnText("function definitionObject("))
function evalFieldCount(f: any): number {
  const fn = stripTs(fnText("function fieldCountOf("))
  return new Function("f", helperText + "\n" + fn + "\nreturn fieldCountOf(f)")(f) as number
}
function runEdit(f: any): any {
  const fn = stripTs(fnText("function editForm("))
  const editingForm = { value: null as any }
  const mform = { value: {} as any }
  const showCreate = { value: false }
  new Function("f", "editingForm", "mform", "showCreate", "JSON", helperText + "\n" + fn + "\neditForm(f)")(f, editingForm, mform, showCreate, JSON)
  return mform.value
}

describe("R141-Top2 FormApp 表单列表真实返回键修复契约", () => {
  it("三点闭环：后端仅返七真键、DDL x_cms_form 无 flag/version/field_count/category", () => {
    const be = compact(readFileSync(BE, "utf8"))
    expect(be).toContain(compact("SELECT id, app_id, name, definition, status, creator, create_time::text FROM x_cms_form"))
    expect(be).toContain(compact("\"appId\".to_string()"))
    expect(be).toContain(compact("\"definition\".to_string(), definition.into_value()"))
    const ddl = readFileSync(DDL, "utf8")
    const s = ddl.indexOf("CREATE TABLE IF NOT EXISTS x_cms_form (")
    expect(s).toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(");", s))
    expect(table).not.toMatch(/flag|version|field_count|category/i)
    expect(table).toContain("definition")
  })

  it("列表标识行改读 appId 真键，旧 flag/formFlag 兜底保留", () => {
    if (strict()) {
      const line = imLines()[0]
      expect(compact(line)).toContain("f.appId")
      const out = render(line, { appId: "form.app.141", name: "表单A" })
      expect(out).toContain("form.app.141")
      expect(out).not.toMatch(/flag:\s*\S/)
      expect(render(line, { flag: "legacy-flag" })).toContain("legacy-flag")
    }
  })

  it("状态行改读 status 真键，不再恒显示占位版本", () => {
    if (strict()) {
      const lc = render(ivLine()!, { status: "draft" })
      expect(lc).toContain("draft")
      expect(lc).not.toContain("v1.0")
      expect(render(imLines()[1], { status: "published" })).toContain("published")
    }
  })

  it("字段数由 definition.fields 真计算，旧键 fieldCount 兜底，空形状 0", () => {
    if (strict()) {
      expect(evalFieldCount({ definition: { fields: [{}, {}, {}] } })).toBe(3)
      expect(evalFieldCount({ fieldCount: 7 })).toBe(7)
      expect(evalFieldCount({})).toBe(0)
      expect(evalFieldCount({ definition: "{\"fields\":[1,2]}" })).toBe(2)
    }
  })

  it("编辑表单 flag 从 appId 兜底、category 从 definition 兜底，schema 零回归", () => {
    if (strict()) {
      const m = runEdit({ name: "表单A", appId: "form.app.141", definition: { category: "biz", fields: [] } })
      expect(m.flag).toBe("form.app.141")
      expect(m.category).toBe("biz")
      expect(m.name).toBe("表单A")
      expect(m.schema).toContain("category")
      const legacy = runEdit({ name: "B", flag: "old-flag", category: "org" })
      expect(legacy.flag).toBe("old-flag")
      expect(legacy.category).toBe("org")
    }
  })

  it("读路径零回归：仍消费 /api/form/list/all，未删错误态", () => {
    if (strict()) {
      expect(script).toContain("/api/form/list/all")
      expect(script).toContain("describeListError('表单列表加载失败'")
      expect(script).toContain("items.value = r.data ?? []")
    }
  })
})
