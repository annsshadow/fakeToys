// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R69 RED→GREEN 契约：QueryManager.vue:22 .qi2 查询列表项键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * :22 <li ... class="qi2" :class="{active:selected?.id===q.id}" @click="selQ(q)"> 是选中查询唯一入口
 * （runQ 依赖 selected 连带不可用），补 role=button + tabindex=0 + :aria-pressed 同源 + @keydown.enter/space 复用 selQ(q)。
 * 原 @click / v-for / :key / :class / selQ 函数体零改；内层 .qicon/.qi2i/.qit 无 @click 无双触发。
 * 行为级活断言：按 class="qi2" 定位开标签 + attr() 逐字比对 @click/@keydown handler 一致 + aria-pressed 同源，
 * 禁整体 sha256/toContain 静态放过（R41-F1/R43-F1）。
 * script/style 分段 SHA256 逐字锁死 HEAD==WT（纯 template 属性补充零越界）。
 * 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动，禁硬凑端点链路。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'QueryManager.vue'), 'utf8')
const LINES = src.split('\n')
const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')

const SCRIPT_SHA = '8f4f2d86f9a1868a85cf0cfc9b597468bfd1f550e84ff014c5e8f0884a47405a'
const STYLE_SHA = '88e2b81a8bcaa4cfe336e3396f58fa16422cfb5a68d6d976573a49c168d04e6c'

function linesWith(needle: string): { line: number; text: string }[] {
  return LINES.map((text, i) => ({ line: i + 1, text })).filter((x) => x.text.includes(needle))
}
function lineWith(needle: string): { line: number; text: string } {
  const hit = linesWith(needle)[0]
  expect(hit, '缺少锚点: ' + needle).toBeDefined()
  return hit
}
function attr(line: string, name: string): string {
  const key = name + '="'
  const i = line.indexOf(key)
  if (i < 0) return ''
  const s = i + key.length
  return line.slice(s, line.indexOf('"', s))
}
function qi2(): { line: number; text: string } {
  const hits = linesWith('class="qi2"')
  expect(hits.length, '.qi2 列表项恰 1 处').toBe(1)
  return hits[0]
}
function scriptPart(): string {
  return src.slice(src.indexOf('<script'), src.indexOf('</script>') + '</script>'.length)
}

describe('R69 QueryManager.vue:22 查询列表项键盘可达契约', () => {
  it('① :22 补 role=button/tabindex=0/:aria-pressed 同源/keydown.enter/space 复用 selQ', () => {
    const hit = qi2()
    expect(hit.line, '须落 template 行 22').toBe(22)
    expect(attr(hit.text, 'role'), 'role').toBe('button')
    expect(attr(hit.text, 'tabindex'), 'tabindex').toBe('0')
    expect(attr(hit.text, '@keydown.enter'), 'enter').toBe('selQ(q)')
    expect(attr(hit.text, '@keydown.space.prevent'), 'space').toBe('selQ(q)')
    expect(attr(hit.text, ':aria-pressed'), 'aria-pressed').toBe('selected?.id===q.id')
  })

  it('② 业务零改：@click/v-for/:key/:class 保留 + selQ 函数体零改', () => {
    const hit = qi2()
    expect(attr(hit.text, '@click'), '原 @click handler').toBe('selQ(q)')
    expect(hit.text).toContain('v-for="q in qsFiltered"')
    expect(hit.text).toContain(':key="q.id"')
    expect(hit.text).toContain(':class="{active:selected?.id===q.id}"')
    const script = src.slice(src.indexOf('<script'), src.indexOf('</script>'))
    expect(script).toContain('function selQ(q: Q) {')
    expect(script).toContain('selected.value = q')
    expect(script).toContain('rdata.value = []')
    expect(script).toContain('rheaders.value = []')
  })

  it('③ 决定性活断言：keydown handler 逐字复用 @click handler + aria-pressed 与 active 严格同源', () => {
    const hit = qi2()
    const tap = attr(hit.text, '@click')
    const enter = attr(hit.text, '@keydown.enter')
    const space = attr(hit.text, '@keydown.space.prevent')
    expect(tap, '@click 缺失').toBe('selQ(q)')
    expect(enter, 'enter 必须复用 @click handler').toBe(tap)
    expect(space, 'space 必须复用 @click handler').toBe(tap)
    // aria-pressed 表达式须与 :class active 判断严格同源
    const a = hit.text.indexOf('{active:')
    const activeExpr = hit.text.slice(a + '{active:'.length, hit.text.indexOf('}', a))
    expect(attr(hit.text, ':aria-pressed'), 'aria-pressed 须与 active 同源').toBe(activeExpr)
  })

  it('④ 无新增独立 handler：全页 keydown 恰 1 行 + 内层 .qicon/.qi2i/.qit 无 @click 无双触发', () => {
    const kd = linesWith('@keydown')
    expect(kd.length, '全页 keydown 行恰 1').toBe(1)
    expect(kd[0].line).toBe(22)
    expect(src).not.toContain('selQNoop')
    const inner = ['class="qicon"', 'class="qi2i"', 'class="qit"']
    inner.forEach((cls) => {
      const hit = lineWith(cls)
      expect(hit.text, 'L' + hit.line + ' 内层 ' + cls + ' 不得有 @click 双触发').not.toContain('@click')
    })
  })

  it('⑤ script/style SHA256 HEAD==WT 逐字零改 + 三点实证 N/A', () => {
    expect(sha256(scriptPart()), 'script 段被篡改').toBe(SCRIPT_SHA)
    expect(sha256(src.slice(src.indexOf('<style'))), 'style 段被篡改').toBe(STYLE_SHA)
    // 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动，禁硬凑端点链路
    expect(scriptPart()).not.toContain('selQNoop')
  })

  it('⑥ 守卫零改：confirm-await/dateParsing 业务锚点保留', () => {
    expect(src).toContain('if (await confirmMsg(')
    expect(scriptPart()).toContain('formatServerDateTime')
  })
})
