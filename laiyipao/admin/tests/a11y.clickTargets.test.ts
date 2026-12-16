// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 键盘可达性守卫：可点击的元素必须能被键盘聚焦并触发。
 *
 * 背景（实测）：`el-link` 在没有 `href` 时渲染成 `<a>`（无 href、无 tabindex），
 * 浏览器不会把它放进 Tab 序列；`<div @click>` 同理。鼠标用户毫无感觉，
 * 键盘/辅助技术用户则完全点不到这些入口（用户详情、发起验真……）。
 *
 * 两条规则：
 *  1. `<el-link>` 带 @click 时必须给 href，或显式 role+tabindex（+ keydown）；
 *  2. 非交互标签（div/span/p/li/td…）带 @click 时必须有 role/tabindex/@keydown，
 *     `@click.self`（遮罩关闭）除外。
 *
 * 这是静态契约测试：它只防回归，不代替真实浏览器验证。
 */
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = join(__dirname, '..', 'src')

function vueFiles(dir: string): string[] {
  const out: string[] = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, entry.name)
    if (entry.isDirectory()) out.push(...vueFiles(p))
    else if (entry.name.endsWith('.vue')) out.push(p)
  }
  return out
}

/** 自带键盘语义的标签：它们的可聚焦性由浏览器或组件库保证。 */
const NATIVE_INTERACTIVE = new Set([
  'a', 'button', 'input', 'select', 'textarea', 'label', 'summary', 'details',
  'router-link', 'el-button', 'el-link', 'el-switch', 'el-checkbox', 'el-radio',
  'el-option', 'el-menu-item', 'el-dropdown-item', 'el-tab-pane', 'el-upload',
  'el-pagination', 'el-select', 'el-input', 'el-tree',
])

function violations(src: string, file: string): string[] {
  const bad: string[] = []
  // 1) el-link 块（跨行）：带 @click 却没有 href/role+tabindex。
  for (const m of src.matchAll(/<el-link\b([\s\S]*?)>([\s\S]*?)<\/el-link>/g)) {
    const attrs = m[1]
    if (!attrs.includes('@click')) continue
    const focusable = attrs.includes('href=') || (attrs.includes('tabindex=') && attrs.includes('role='))
    if (!focusable) bad.push(`${file}: <el-link @click> 缺少 href 或 role+tabindex`)
  }
  // 2) 普通标签上的裸 @click。
  for (const m of src.matchAll(/<([a-z][a-z0-9-]*)\b([^<>]*?)>/g)) {
    const tag = m[1]
    if (NATIVE_INTERACTIVE.has(tag)) continue
    const attrs = m[2]
    if (!attrs.includes('@click')) continue
    if (attrs.includes('@click.self')) continue // 遮罩：Esc 关闭，不需要聚焦
    if (attrs.includes('role=') || attrs.includes('tabindex=') || attrs.includes('@keydown')) continue
    bad.push(`${file}: <${tag} @click> 缺少 role/tabindex/@keydown`)
  }
  return bad
}

describe('键盘可达性', () => {
  it('可点击元素必须键盘可达（el-link 需要 href 或 role+tabindex；裸标签需要 role/tabindex/keydown）', () => {
    const bad = vueFiles(SRC).flatMap((f) => violations(readFileSync(f, 'utf8'), f.slice(SRC.length + 1)))
    expect(bad, bad.join('\n')).toEqual([])
  })
})
