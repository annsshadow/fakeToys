// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

/**
 * R571 全局搜索结果副标题契约：副标题必须是后端真实给出的可读来源
 * （文档→栏目名或状态中文，组织→部门名），取不到就不渲染空行。
 *
 * 三条反证各自对真实源文件做一次性文本变异，并断言变异后守卫确实判红：
 *  ⑥ docDesc 回落到 id → ① 判红；
 *  ⑦ 组织行改回 p.category（裸 unit_id）→ ② 判红；
 *  ⑧ 去掉 .ri-desc 的 v-if → ④ 判红。
 */
const src = readFileSync(resolve(import.meta.dirname, 'SearchApp.vue'), 'utf8')

/** 去掉模板注释与整行 // 注释，避免「注释里写了就算过」。 */
function stripComments(text: string): string {
  return text.replace(/<!--[\s\S]*?-->/g, '').replace(/^\s*\/\/.*$/gm, '')
}
const code = stripComments(src)

function functionSource(source: string, name: string): string {
  const start = source.indexOf('function ' + name + '(')
  if (start < 0) return ''
  const end = source.indexOf('\n}', start)
  if (end < 0) return ''
  return source.slice(start, end + 2)
}

/** 去掉 TS 类型标注，让抽出的源码能被 new Function 当普通 JS 求值。 */
function toJs(fn: string): string {
  const brace = fn.indexOf('{')
  if (brace < 0) return fn
  const head = fn.slice(0, brace)
  const params = head.slice(head.indexOf('(') + 1, head.lastIndexOf(')'))
  const cleanParams = params.split(',').map((p) => p.split(':')[0].trim()).filter(Boolean).join(', ')
  const name = /function\s+(\w+)/.exec(head)?.[1] ?? ''
  return 'function ' + name + '(' + cleanParams + ') ' + fn.slice(brace)
}

/** 从真实源码抽出副标题相关函数并求值（变异后重新抽取即得变异实现）。 */
function evaluateHelpers(source: string): { docDesc: (d: any) => string; orgDesc: (p: any) => string } {
  const labels = /const DOC_STATUS_LABELS[^=]*=\s*(\{[^}]*\})/.exec(source)?.[1] ?? '{}'
  const fns = ['docStatusLabel', 'docDesc', 'orgDesc'].map((n) => toJs(functionSource(source, n))).join('\n')
  return new Function('const DOC_STATUS_LABELS = ' + labels + '\n' + fns + '\nreturn { docDesc, orgDesc }')()
}

function doSearchBody(source: string): string {
  const start = source.indexOf('async function doSearch()')
  if (start < 0) return ''
  const rest = source.slice(start + 1)
  const next = /\n(?:async )?function \w+\(/.exec(rest)
  return source.slice(start, next ? start + 1 + next.index : source.indexOf('</script>', start))
}

/** 组织结果映射行里的 desc 表达式（真实源码，不手写）。 */
function orgDescExpr(source: string): string {
  const line = doSearchBody(source).split('\n').find((l) => l.includes("type: 'org'")) ?? ''
  const m = /desc:\s*([^,}]+(?:\([^)]*\))?)/.exec(line)
  return m?.[1]?.trim() ?? ''
}

function orgDescAt(source: string, p: any): string {
  const expr = orgDescExpr(source)
  const helpers = evaluateHelpers(source)
  return new Function('p', 'orgDesc', 'return ' + expr)(p, helpers.orgDesc)
}

function descNodes(source: string): string[] {
  const template = source.slice(source.indexOf('<template>'), source.indexOf('</template>'))
  return template.split('\n').map((l) => l.trim()).filter((l) => l.includes('class="ri-desc"'))
}

function docDescCases(source: string): void {
  const h = evaluateHelpers(source)
  expect(h.docDesc({ id: 'doc-1', categoryName: '财务制度', status: 'published' }), '栏目名优先').toBe('财务制度')
  expect(h.docDesc({ id: 'doc-1', categoryName: '  ', status: 'published' }), '状态中文化').toBe('已发布')
  expect(h.docDesc({ id: 'doc-1', status: 'draft' }), '草稿').toBe('草稿')
  expect(h.docDesc({ id: 'doc-1', status: 'archived' }), '未登记状态原样').toBe('archived')
  expect(h.docDesc({ id: 'doc-1' }), '不得回落 id').not.toBe('doc-1')
  expect(h.docDesc({ id: 'doc-1' }), '无内容为空串').toBe('')
}

function orgDescCases(source: string): void {
  const p = { id: '9f8e7d6c-1234-4abc-8def-0123456789ab', name: '张三', category: 'unit-1', unitName: '研发部', mobile: '13800000000', email: 'zhangsan@example.com' }
  const desc = orgDescAt(source, p)
  expect(desc, '组织副标题必须是部门名').toBe('研发部')
  expect(desc, '不得出现裸 unit_id').not.toContain('unit-1')
  expect(desc, '不得出现手机号').not.toContain('13800000000')
  expect(desc, '不得出现邮箱').not.toContain('zhangsan@example.com')
  expect(desc, '不得出现裸 id').not.toContain('9f8e7d6c')
  expect(orgDescAt(source, { ...p, unitName: '' }), '无部门名为空串').toBe('')
}

function emptyDescHidden(source: string): void {
  const nodes = descNodes(source)
  expect(nodes.length, '六处结果行都必须有副标题节点').toBe(6)
  for (const node of nodes) expect(node.includes('v-if="r.desc"'), '空副标题不得渲染占位 div').toBe(true)
}

function failureOf(run: () => void): string {
  try {
    run()
    return ''
  } catch (e: any) {
    return String(e?.message ?? e).split('\n')[0]
  }
}

describe('R571 全局搜索结果副标题', () => {
  it('① 文档副标题优先栏目名，其次状态中文，绝不回落 id', () => {
    docDescCases(code)
  })

  it('② 组织副标题只取部门名，不出现 mobile/email/unit_id/id 裸值', () => {
    orgDescCases(code)
  })

  it('③ design/view/process 三域仍按 category 取值（与改动前一致）', () => {
    const body = doSearchBody(code)
    expect(body).toContain("type: 'design', desc: d.category")
    expect(body).toContain("type: 'view', desc: v.category")
    expect(body).toContain("type: 'process', desc: p.category")
  })

  it('④ 六处 .ri-desc 仅在 desc 非空时渲染，.ri-title 与整行可点击属性逐字保留', () => {
    emptyDescHidden(code)
    const rows = code.split('\n').map((l) => l.trim()).filter((l) => l.startsWith('<li') && l.includes('class="result-item"'))
    expect(rows.length).toBe(6)
    for (const row of rows) {
      expect(row).toContain('role="button"')
      expect(row).toContain('tabindex="0"')
      expect(row).toContain('@click="openResult(r)"')
      expect(row).toContain('@keydown.enter.prevent="openResult(r)"')
      expect(row).toContain('@keydown.space.prevent="openResult(r)"')
    }
    expect((code.match(/<div class="ri-title">\{\{ r\.title \}\}<\/div>/g) ?? []).length).toBe(6)
  })

  it('⑤ 文档/组织映射行改用 docDesc/orgDesc，而不是直出 category', () => {
    const body = doSearchBody(code)
    expect(body).toContain("type: 'doc', desc: docDesc(d)")
    expect(body).toContain("type: 'org', desc: orgDesc(p)")
  })

  it('⑥ 反证：docDesc 回落到 id → ① 判红', () => {
    const mutated = code.replace("return status ? docStatusLabel(status) : ''", "return status ? docStatusLabel(status) : String(d?.id ?? '')")
    expect(mutated).not.toBe(code)
    const msg = failureOf(() => docDescCases(mutated))
    expect(msg).toBe("不得回落 id: expected 'doc-1' not to be 'doc-1' // Object.is equality")
  })

  it('⑦ 反证：组织行改回 p.category（裸 unit_id）→ ② 判红', () => {
    const mutated = code.replace("type: 'org', desc: orgDesc(p)", "type: 'org', desc: p.category")
    expect(mutated).not.toBe(code)
    const msg = failureOf(() => orgDescCases(mutated))
    expect(msg).toBe("组织副标题必须是部门名: expected 'unit-1' to be '研发部' // Object.is equality")
  })

  it('⑧ 反证：去掉 .ri-desc 的 v-if → ④ 判红', () => {
    const mutated = code.replace('<div v-if="r.desc" class="ri-desc">', '<div class="ri-desc">')
    expect(mutated).not.toBe(code)
    const msg = failureOf(() => emptyDescHidden(mutated))
    expect(msg).toBe("空副标题不得渲染占位 div: expected false to be true // Object.is equality")
  })
})
