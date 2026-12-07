// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'RoleManager.vue'), 'utf8')
const authSrc = readFileSync(resolve(import.meta.dirname, '../../../../../backend/crates/auth/src/lib.rs'), 'utf8')
const mainSrc = readFileSync(resolve(import.meta.dirname, '../main.ts'), 'utf8')

interface RoleLike {
  id?: string
  name?: string
  description?: string
  flag?: string
}

// 从源码 :174 行提取过滤谓词，真实执行（非静态文本断言）
function extractPredicate(line: string): (x: RoleLike, r: RoleLike) => boolean {
  const match = line.match(/roles\.value\s*=\s*roles\.value\.filter\(\s*\(([^)]*)\)\s*=>\s*(.+)\)\s*$/)
  if (!match) throw new Error(`未找到过滤谓词: ${line}`)
  const params = match[1].split(',').map((s) => s.trim())
  // r 来自 deleteRole(r) 闭包，注入为显式参数供 new Function 求值
  const js = ts.transpileModule(`(${params.concat('r').join(',')}) => (${match[2]})`, {
    compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.None },
  }).outputText
  return new Function(`return ${js.trim().replace(/;$/, '')}`)() as (x: RoleLike, r: RoleLike) => boolean
}

function sourcePredicate(): (x: RoleLike, r: RoleLike) => boolean {
  const line = src.split(String.fromCharCode(10)).find((l) => l.includes('roles.value = roles.value.filter('))
  if (!line) throw new Error('源码 :174 过滤行缺失')
  return extractPredicate(line.trim())
}

// 后端 role_list 真实形状：只有 id / name / description，无 flag 键
const backendRows: RoleLike[] = [
  { id: 'uuid-a', name: '管理员', description: 'admin' },
  { id: 'uuid-b', name: '编辑', description: 'editor' },
  { id: 'uuid-c', name: '访客', description: 'guest' },
]

describe('R647a RoleManager 删除后即时全表清空真修复', () => {
  it('T1 源码锚点：:174 为 filter，:173/:25/:148/:114 兜底健在，后端无 flag 键', () => {
    expect(src).toMatch(/roles\.value\s*=\s*roles\.value\.filter\(/)
    expect(src).toContain('api.delete(`/api/role/${r.flag || r.id}`)')
    expect(src).toContain('{{ r.flag || r.id || "-" }}')
    expect(src).toContain("form.value = { name: r.name || '', flag: r.flag || r.id || '', desc: r.description || r.desc || '' }")
    expect(src).toContain('const flag = r.flag || r.id')
    expect(authSrc).toContain('SELECT id, name, description FROM auth_role WHERE deleted_at IS NULL LIMIT 50')
    expect(authSrc).toMatch(/map\.insert\("id"/)
    expect(authSrc).not.toMatch(/map\.insert\("flag"/)
  })

  it('T2 RED 反向臂：旧谓词 x.flag !== r.flag 删任一行 → 全表清空', () => {
    const old = extractPredicate('roles.value = roles.value.filter((x) => x.flag !== r.flag)')
    const r = backendRows[1]
    const after = backendRows.filter((x) => old(x, r))
    expect(after).toEqual([])
  })

  it('T3 GREEN 臂：源码当前谓词删任一行 → 仅移除被删行剩 2 行', () => {
    const pred = sourcePredicate()
    const r = backendRows[1]
    const after = backendRows.filter((x) => pred(x, r))
    expect(after).toHaveLength(2)
    expect(after.map((x) => x.id)).toEqual(['uuid-a', 'uuid-c'])
  })

  it('T4 GREEN 臂对任意被删行均只移除该行', () => {
    const pred = sourcePredicate()
    for (const r of backendRows) {
      const after = backendRows.filter((x) => pred(x, r))
      expect(after).toHaveLength(2)
      expect(after.find((x) => x.id === r.id)).toBeUndefined()
    }
  })

  it('T5 删除 URI 以 r.flag || r.id 兜底（源码守卫）', () => {
    expect(src).toContain('await api.delete(`/api/role/${r.flag || r.id}`)')
    expect(src).toContain('roles.value = roles.value.filter(')
  })

  it('T6 路由可达：main.ts 注册 role → RoleManager', () => {
    expect(mainSrc).toMatch(/path:\s*'role'/)
    expect(mainSrc).toMatch(/name:\s*'RoleManager'/)
    expect(mainSrc).toMatch(/import\('\.\/views\/RoleManager\.vue'\)/)
  })
})
