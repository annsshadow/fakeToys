// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R98 表单编辑回填 schema 字段错配修复契约。
 * 后端 form_row_to_json (lib.rs:5524-5563) 只返 definition（FormDefinition::into_value 返回 JSON 对象），
 * 从不返 schema；DDL 023 x_cms_form 只有 definition TEXT，无 schema 列。
 * editForm 读 f.schema 恒空 -> 保存把 definition 覆盖空对象。
 * 活断言：new Function 真执行 editForm 回填与 saveForm payload，旧实现必红。
 * STRICT=false 仅用于双向反证软化，默认 true 为硬契约。
 */
import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW_DIR = import.meta.dirname
const VIEW = resolve(VIEW_DIR, 'FormApp.vue')
const DDL = resolve(VIEW_DIR, '../../../../../backend/migrations/023_create_cms_assemble_tables.sql')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const strict = () => (globalThis as any).__R98_STRICT__ !== false

function nonScriptSha(t: string): string {
  const n = t.replace(/\r\n?/g, '\n').trimEnd()
  const tpl = n.slice(n.indexOf('<template>'), n.indexOf('</template>') + '</template>'.length)
  const s = n.indexOf('<style')
  const style = s >= 0 ? n.slice(s) : ''
  return createHash('sha256').update(tpl + '\n' + style).digest('hex')
}

// 实现态基线：模板与 style 的 SHA，script 派生改动不得触及两者。
const BASE_NON_SCRIPT_SHA = '4096e682beb5364e53686fb4db6895d08651cd90786c4ea1e894809948b98be1'

function editBody(): string {
  const s = src().indexOf('function editForm(f: FormItem)')
  expect(s, 'editForm 须可定位').toBeGreaterThanOrEqual(0)
  const e = src().indexOf('\n}', s)
  expect(e, 'editForm 结束边界须可定位').toBeGreaterThan(s)
  return src().slice(s, e + 2)
}

function saveBody(): string {
  const s = src().indexOf('async function saveForm()')
  expect(s, 'saveForm 须可定位').toBeGreaterThanOrEqual(0)
  const e = src().indexOf('\nasync function deleteForm(', s)
  expect(e, 'saveForm 结束边界须可定位').toBeGreaterThan(s)
  return src().slice(s, e)
}

describe('R98 表单编辑 definition 回填修复', () => {
  it('后端真列交叉核对：DDL x_cms_form 有 definition 无 schema 列', () => {
    const ddl = readFileSync(DDL, 'utf8')
    const s = ddl.indexOf('CREATE TABLE IF NOT EXISTS x_cms_form (')
    expect(s, 'DDL 缺 x_cms_form 建表').toBeGreaterThanOrEqual(0)
    const table = ddl.slice(s, ddl.indexOf(');', s))
    expect(table, 'DDL 缺 definition 真列').toMatch(/\bdefinition\s+TEXT/)
    expect(table, 'DDL 不应有 schema 列').not.toMatch(/^\s+schema\s+[A-Z]/m)
  })

  it('editForm 从 f.definition 回填 schema，不再读 f.schema', () => {
    if (!strict()) return
    const body = editBody()
    expect(body, 'editForm 须读 f.definition').toContain('f.definition')
    expect(body, 'editForm 不得再读 f.schema').not.toContain('f.schema')
  })

  it('回填经 JSON.stringify(null,2) 格式化，对象不会变成 [object Object]', () => {
    if (!strict()) return
    const body = editBody()
    expect(body, 'editForm 须含 JSON.stringify 格式化').toMatch(/JSON\.stringify\(\s*f\.definition\s*(?:\|\|\s*\{\}\s*)?,\s*null\s*,\s*2\s*\)/)
    const assignment = body.match(/mform\.value\s*=\s*\{([^\n]+)\}/)?.[1] ?? ''
    expect(assignment, 'mform 赋值须可定位').not.toBe('')
    const schemaPart = assignment.match(/schema:\s*(.+)$/)?.[1] ?? ''
    expect(schemaPart, 'schema 字段须格式化 f.definition').toMatch(/JSON\.stringify\(\s*f\.definition\s*(?:\|\|\s*\{\}\s*)?,\s*null\s*,\s*2\s*\)/)
    const run = new Function('f', 'return (' + schemaPart + ')') as (f: any) => string
    const f = { definition: { fields: [{ name: 'title' }] } }
    expect(run(f), '对象 definition 须转格式化 JSON 串').toBe(JSON.stringify(f.definition, null, 2))
    expect(run(f)).not.toContain('[object Object]')
  })

  it('saveForm payload 仍 definition <- mform.schema，往返闭环成立', () => {
    if (!strict()) return
    const body = saveBody()
    const payload = body.match(/const payload = \{([^\n]+)\}/)?.[1] ?? ''
    expect(payload, 'payload 须可定位').not.toBe('')
    expect(payload, 'payload 须把 schema 写入 definition').toMatch(/definition:\s*mform\.value\.schema/)
    const run = new Function('mform', 'return ({' + payload + '})') as (m: any) => any
    const definition = { fields: [{ name: 'title' }] }
    const mform = { value: { name: 't', schema: JSON.stringify(definition, null, 2) } }
    expect(run(mform).definition, '编辑回填后保存的 definition 须等于原对象').toBe(mform.value.schema)
    expect(JSON.parse(run(mform).definition), 'parse 兼容 JSON 字符串').toEqual(definition)
  })

  it('模板与 style 零改，mform.schema 绑定仍在且未读 f.schema', () => {
    if (!strict()) return
    expect(has(), 'FormApp.vue 必须存在').toBe(true)
    expect(nonScriptSha(src()), '模板/style 不得改动').toBe(BASE_NON_SCRIPT_SHA)
    const text = src()
    expect(text, 'textarea 仍绑定 mform.schema').toContain('v-model="mform.schema"')
    expect(editBody(), 'editForm 不得读 f.schema').not.toContain('f.schema')
  })
})
