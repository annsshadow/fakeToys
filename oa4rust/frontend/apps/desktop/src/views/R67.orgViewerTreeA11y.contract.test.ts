// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R67 RED→GREEN 契约：OrgViewer.vue 组织树节点键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * :143/:151 .nr div(selectNode(n)/selectNode(c)) + :144 .nt span(toggleNode(n) 内层 @click.stop 冒泡型)
 * 各补 role=button + tabindex=0 + 动态 aria-label + @keydown.enter.prevent/.space.prevent 复用同名 handler；
 * 内层 .nt keydown 额外 .stop.prevent 防冒泡双触发（R527 教训）。
 * 行为级活断言：按行 attr() 逐字比对 @click/@keydown handler 一致，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * script/style 分段 SHA256 逐字锁死 HEAD==WT；三点实证 N/A（纯前端键盘可达零端点/字段/权限/id 域改动）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'OrgViewer.vue'), 'utf8')
const LINES = src.split('\n')
const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')

const SCRIPT_SHA = '89b0087612a07e5c1489c21f3a777ced9d45071240acefb554b4cac1cb4c78c4'
const STYLE_SHA = '35a1394501a69b1c1bf8e137d244d9b4610ab6cb60e8824cb9139e341a173d5e'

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
function nrs(): { line: number; text: string }[] {
  const hits = linesWith('class="nr"')
  expect(hits.length, '.nr 恰 2 处').toBe(2)
  return hits
}
function nt(): { line: number; text: string } {
  return lineWith('@click.stop="toggleNode(n)"')
}

describe('R67 OrgViewer 组织树节点键盘可达契约', () => {
  it('① 两处 .nr 与一处 .nt 均补齐 role/tabindex/动态aria-label/enter/space keydown', () => {
    nrs().forEach((hit) => {
      expect(hit.text, 'L'+hit.line+' role').toContain('role="button"')
      expect(hit.text, 'L'+hit.line+' tabindex').toContain('tabindex="0"')
      expect(attr(hit.text, ':aria-label'), 'L'+hit.line+' aria-label 含节点名').toMatch(/n\.name|c\.name/)
      expect(hit.text, 'L'+hit.line+' enter').toContain('@keydown.enter.prevent=')
      expect(hit.text, 'L'+hit.line+' space').toContain('@keydown.space.prevent=')
      expect(hit.line, 'L'+hit.line+' 落 template 4-244').toBeGreaterThan(3)
      expect(hit.line, 'L'+hit.line+' 落 template 4-244').toBeLessThan(245)
    })
    const t = nt()
    expect(t.text).toContain('role="button"')
    expect(t.text).toContain('tabindex="0"')
    expect(attr(t.text, ':aria-label'), 'nt aria-label 含 n.name').toContain('n.name')
    expect(t.text).toContain('@keydown.enter.stop.prevent=')
    expect(t.text).toContain('@keydown.space.stop.prevent=')
    expect(t.line, 'nt 落 template').toBeGreaterThan(3)
    expect(t.line, 'nt 落 template').toBeLessThan(245)
    expect(nrs().map(h=>h.line)).toEqual([143,151])
    expect(t.line).toBe(144)
  })

  it('② 三处 @click 原 handler 逐字保留（.nr selectNode / .nt toggleNode）', () => {
    const nrHits = nrs()
    expect(attr(nrHits[0].text, '@click')).toBe('selectNode(n)')
    expect(attr(nrHits[1].text, '@click')).toBe('selectNode(c)')
    expect(attr(nt().text, '@click.stop')).toBe('toggleNode(n)')
    expect(linesWith('class="nr"').every(h=>h.text.includes('@click='))).toBe(true)
  })

  it('③ 决定性活断言：keydown handler 逐字复用同行 @click，.nt 额外 .stop 防双触发', () => {
    nrs().forEach((hit) => {
      const click = attr(hit.text, '@click')
      const enter = attr(hit.text, '@keydown.enter.prevent')
      const space = attr(hit.text, '@keydown.space.prevent')
      expect(click, 'L'+hit.line+' @click').toBeTruthy()
      expect(enter, 'L'+hit.line+' enter 复用 @click').toBe(click)
      expect(space, 'L'+hit.line+' space 复用 @click').toBe(click)
    })
    const t = nt()
    const click = attr(t.text, '@click.stop')
    expect(attr(t.text, '@keydown.enter.stop.prevent'), 'nt enter 复用 toggleNode').toBe(click)
    expect(attr(t.text, '@keydown.space.stop.prevent'), 'nt space 复用 toggleNode').toBe(click)
    expect(attr(t.text, '@keydown.enter.prevent'), 'nt 不得有非 stop 版 enter（防双触发）').toBe('')
    expect(attr(t.text, '@keydown.space.prevent'), 'nt 不得有非 stop 版 space（防双触发）').toBe('')
  })

  it('④ 全页 keydown 行恰 3、无独立 handler、L152 空 .nt 未误改', () => {
    const kd = linesWith('@keydown')
    expect(kd.length, '全页 keydown 行恰 3').toBe(3)
    expect(kd.map(h=>h.line)).toEqual([143,144,151])
    expect(src).not.toContain('function noop')
    const emptyNt = lineWith('<span class="nt"></span>')
    expect(emptyNt.line).toBe(152)
    expect(emptyNt.text, 'L152 空 nt 不得加 handler').not.toContain('@keydown')
    expect(emptyNt.text).not.toContain('role=')
    expect(emptyNt.text).not.toContain('tabindex')
  })

  it('⑤ script 幂等与只读锚点零改（toggleNode 本地切换 / selectNode 全 GET 只读）', () => {
    const scriptPart = src.slice(src.indexOf('<script'), src.indexOf('</script>'))
    expect(scriptPart).toContain('function toggleNode(n: N)')
    expect(scriptPart).toContain('n._exp = !n._exp')
    expect(scriptPart).toContain('async function selectNode(n: N)')
    expect(scriptPart).toContain('selected.value = n')
    expect(scriptPart).toContain('const settle = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)')
    expect(scriptPart).not.toContain('role="button"')
    expect(scriptPart).not.toContain('@keydown')
  })

  it('⑥ script/style SHA256 HEAD==WT 逐字零改 + 三点实证 N/A', () => {
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    const stylePart = src.slice(src.indexOf('<style'))
    expect(sha256(scriptPart), 'script 段被篡改').toBe(SCRIPT_SHA)
    expect(sha256(stylePart), 'style 段被篡改').toBe(STYLE_SHA)
    expect(stylePart).not.toContain('@keydown')
    expect(stylePart).not.toContain('role="button"')
    expect(src).toContain('function toggleNode(n: N)')
    expect(src).toContain('async function selectNode(n: N)')
  })
})
