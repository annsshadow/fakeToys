// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R87(t324) 数据表设计器 canSave 前端校验对齐后端约束契约（行为级活断言）。
 * 根因：QueryTableDesignerApp.vue:72-77 canSave 仅校验列名格式/非空/id 保留，
 * 未校验重复列名与 100 列上限；后端 parse_table_columns(lib.rs:144-163)
 * 对 columns.len()>100 与 names.insert 重复均返 BadRequest(HTTP400)。
 * 结果：用户填重复列名或 101 列时按钮仍可点，点保存才收到 400。
 * 修法：canSave 增加 Set 去重 + 列数<=100，与后端约束前置对齐。
 * 三点实证：前端 canSave+:11 disabled 绑定+:128-147 saveTable；
 * 后端 lib.rs:870-872 POST 真注册 + parse_table_columns 真拒绝 + error.rs:197→400；
 * id 域：纯前端预校验 N/A（无跨端点 id 传递）。
 * 本契约用 new Function 抽取 canSave 计算体真跑（非静态 toContain 放过空洞），
 * 对重复列名/101列/合法/100列边界分别断言，并锁按钮 disabled 绑定。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

// 双向反证软化开关：默认 true 硬断言；反证临时改 false 证明确为拦点。
const STRICT = true

const CDIR = import.meta.dirname
const VIEW = resolve(CDIR, '../../frontend/apps/desktop/src/views/QueryTableDesignerApp.vue')
const BACKEND = resolve(CDIR, '../../backend/crates/query_assemble_designer/src/lib.rs')
const source = readFileSync(VIEW, 'utf8')
const backend = readFileSync(BACKEND, 'utf8')
const script = source.slice(source.indexOf('<script setup'), source.indexOf('</script>'))

function canSaveBlock(src: string): string {
  const s = src.indexOf('const canSave = computed(')
  const e = src.indexOf('function addColumn', s)
  expect(s, '未找到 canSave computed').toBeGreaterThan(-1)
  expect(e, '未找到 addColumn 锚点').toBeGreaterThan(s)
  return src.slice(s, e)
}
function evalCanSave(src: string, form: any): boolean {
  const block = canSaveBlock(src)
  const factory = new Function('computed', 'form', block + '\nreturn canSave')
  const computed = (getter: () => unknown) => ({ value: getter() })
  return factory(computed, form).value
}
function mkForm(names: string[]) {
  return {
    value: {
      name: 't1',
      queryFlag: 'q1',
      columns: names.map((n) => ({ name: n, type: 'text', nullable: true })),
    },
  }
}
const many = (n: number) => Array.from({ length: n }, (_, i) => 'c' + i)

describe('R87 数据表设计器 canSave 校验对齐后端约束（jsdom 行为级活断言）', () => {
  it('1 三点实证：后端 parse_table_columns 真拒绝重复列名与超 100 列 + 前端按钮绑定 canSave', () => {
    expect(backend, '后端 100 列上限判断').toContain('columns.len() > 100')
    expect(backend, '后端 100 列拒绝文案').toContain('at most 100 columns are allowed')
    expect(backend, '后端重复列名检测').toContain('names.insert(column.name.as_str())')
    expect(backend, '后端重复列名拒绝文案').toContain('duplicate column')
    expect(backend, '后端 id 保留校验').toContain('column.name == "id"')
    expect(script, '前端仍用真实保存端点').toContain('designerPaths.tableCreate')
    expect(source, '按钮 disabled 绑定 canSave').toContain(':disabled="!canSave || saving"')
    expect(script, 'saveTable 仍以 canSave 短路').toContain('if (!canSave.value) return')
  })

  it('2 重复列名时 canSave=false（后端 duplicate column 前置）', () => {
    const dup = evalCanSave(source, mkForm(['title', 'title']))
    if (STRICT) {
      expect(dup, '重复列名必须禁用保存').toBe(false)
    } else {
      expect(typeof dup, '软化态仅验返回布尔').toBe('boolean')
    }
  })

  it('3 101 列时 canSave=false（后端 at most 100 columns 前置）', () => {
    const over = evalCanSave(source, mkForm(many(101)))
    if (STRICT) {
      expect(over, '超 100 列必须禁用保存').toBe(false)
    } else {
      expect(typeof over, '软化态仅验返回布尔').toBe('boolean')
    }
  })

  it('4 合法且互不重复列名时 canSave=true（不误伤正常保存）', () => {
    expect(evalCanSave(source, mkForm(['title', 'body', 'created_at']))).toBe(true)
  })

  it('5 边界：恰好 100 列仍可保存，100 内不误封顶', () => {
    if (STRICT) {
      expect(evalCanSave(source, mkForm(many(100))), '恰好 100 列应放行').toBe(true)
    } else {
      expect(typeof evalCanSave(source, mkForm(many(100)))).toBe('boolean')
    }
  })

  it('6 原有校验未回归：空列名/保留 id/非法格式仍 false', () => {
    expect(evalCanSave(source, mkForm(['Bad-Name']))).toBe(false)
    expect(evalCanSave(source, mkForm(['id']))).toBe(false)
    expect(evalCanSave(source, mkForm(['']))).toBe(false)
  })
})
