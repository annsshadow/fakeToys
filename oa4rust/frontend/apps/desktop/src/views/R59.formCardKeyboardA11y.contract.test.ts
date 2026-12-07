// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R59.formCardKeyboardA11y.contract.test.ts: 钉住 FormApp.vue 四处卡片伪按钮的键盘可达，
// 行为级活断言：按行定位卡片并逐字比对 @keydown.enter/.space handler 与同行 @click handler，
// 含 :123 搜索结果的复合语句，任一处缺属性/错 handler 即转红（R41-F1/R43-F1 反空洞）。
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(fileURLToPath(new URL('./FormApp.vue', import.meta.url)), 'utf8')
const LINES = SRC.split('\n')
const sha = (s: string) => createHash('sha256').update(s, 'utf8').digest('hex')

const HEAD_SCRIPT_SHA = '7d5934bbf2a0134bcda5ef87159a08a8ce1ed5ca53bb903a0eeaecfbca60d260'
const STYLE_SHA = '6e445886598c4700cd865c75ecf1cc3ceadcdb4f1a29263b671109e1e63d75d6'

function attr(line: string, name: string): string | null {
  const key = name + '="'
  const i = line.indexOf(key)
  if (i < 0) return null
  const j = line.indexOf('"', i + key.length)
  return j < 0 ? null : line.slice(i + key.length, j)
}

interface Spec { id: string; marker: string; cls: string; label: string }
const SPECS: Spec[] = [
  { id: 'list',   marker: 'v-for="f in items"',             cls: 'item-card glass-card',        label: 'f.name' },
  { id: 'v2',     marker: 'v-for="f in itemsV2"',            cls: 'item-card glass-card',        label: 'f.name' },
  { id: 'tpl',    marker: 'v-for="(t,ti) in formTemplates"',  cls: 'template-card glass-card',    label: 't.name' },
  { id: 'search', marker: 'v-for="f in searchedForms"',      cls: 'search-result-item',          label: 'f.name' },
]

function locate(spec: Spec): string {
  const hits = LINES.filter((l) => l.includes(spec.marker) && l.includes(spec.cls) && l.includes('@click="'))
  expect(hits.length, spec.id + ' 卡片应恰好一行，实际 ' + hits.length).toBe(1)
  return hits[0]
}

describe('R59 FormApp 四处卡片键盘可达', () => {
  it('① 四处卡片均补齐 role=button + tabindex=0 + 动态 aria-label', () => {
    for (const spec of SPECS) {
      const line = locate(spec)
      expect(line, spec.id + ' 缺 role="button"').toContain('role="button"')
      expect(line, spec.id + ' 缺 tabindex="0"').toContain('tabindex="0"')
      const label = attr(line, ':aria-label')
      expect(label, spec.id + ' 缺动态 aria-label').not.toBeNull()
      expect(label, spec.id + ' aria-label 应动态含 ' + spec.label).toContain(spec.label)
    }
  })

  it('② 四处 @keydown.enter handler 与同行 @click handler 逐字一致', () => {
    for (const spec of SPECS) {
      const line = locate(spec)
      const click = attr(line, '@click')
      const enter = attr(line, '@keydown.enter.prevent')
      expect(click, spec.id + ' 缺 @click').not.toBeNull()
      expect(enter, spec.id + ' 缺 @keydown.enter.prevent').not.toBeNull()
      expect(enter, spec.id + ' enter handler 应与 @click 逐字一致').toBe(click)
    }
  })

  it('③ 四处 @keydown.space handler 与同行 @click handler 逐字一致', () => {
    for (const spec of SPECS) {
      const line = locate(spec)
      const click = attr(line, '@click')
      const space = attr(line, '@keydown.space.prevent')
      expect(click, spec.id + ' 缺 @click').not.toBeNull()
      expect(space, spec.id + ' 缺 @keydown.space.prevent').not.toBeNull()
      expect(space, spec.id + ' space handler 应与 @click 逐字一致').toBe(click)
    }
  })

  it('④ 搜索卡片复合 handler 逐字等价（含 showSearch=false）', () => {
    const line = locate(SPECS[3])
    const expected = 'viewDetail(f);showSearch=false'
    expect(attr(line, '@click'), '@click 原复合语句应保留').toBe(expected)
    expect(attr(line, '@keydown.enter.prevent'), 'enter 应复用同款复合语句').toBe(expected)
    expect(attr(line, '@keydown.space.prevent'), 'space 应复用同款复合语句').toBe(expected)
  })

  it('⑤ 键盘可达卡片恰好四处（防注入第五处放过）', () => {
    const kbd = LINES.filter((l) => l.includes('@keydown.enter.prevent') && l.includes('role="button"'))
    expect(kbd.length).toBe(4)
  })

  it('⑥ script/style 分段 SHA256 HEAD==WT 逐字零改', () => {
    const a = SRC.indexOf('<template>')
    const b = SRC.indexOf('</template>') + '</template>'.length
    const c = SRC.indexOf('<style scoped>')
    expect(sha(SRC.slice(0, a) + SRC.slice(b, c)), 'script/head 段被改').toBe(HEAD_SCRIPT_SHA)
    expect(sha(SRC.slice(c)), 'style 段被改').toBe(STYLE_SHA)
  })
})
