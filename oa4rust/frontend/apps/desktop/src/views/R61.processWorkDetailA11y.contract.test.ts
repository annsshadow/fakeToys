// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R61.processWorkDetailA11y.contract.test.ts: 钉住 ProcessWork.vue 附件/待阅两处详情 li 伪按钮的键盘可达，
// 行为级活断言：按行定位 li 并逐字比对 @keydown.enter/.space handler 与同行 @click handler，
// 任一处缺属性/错 handler 即转红（R41-F1/R43-F1 反空洞）。
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(fileURLToPath(new URL('./ProcessWork.vue', import.meta.url)), 'utf8')
const LINES = SRC.split('\n')
const sha = (s: string) => createHash('sha256').update(s, 'utf8').digest('hex')

const HEAD_SCRIPT_SHA = '5b89504f8ecdd8073f60e1276fcaf7c5b3cc716213bb63382af769cfc8af8544'
const STYLE_SHA = '0a48fa053a0c59a4b8dadb0de5565394831c686a897e22ceca0defcfbbdafe13'

function attr(line: string, name: string): string | null {
  const key = name + '="'
  const i = line.indexOf(key)
  if (i < 0) return null
  const j = line.indexOf('"', i + key.length)
  return j < 0 ? null : line.slice(i + key.length, j)
}

interface Spec { id: string; marker: string; cls: string; click: string; label: string }
const SPECS: Spec[] = [
  { id: 'attach', marker: 'v-for="att in attachments"', cls: 'clickable', click: 'viewAttachment(att.id)', label: 'att.name' },
  { id: 'read',   marker: 'v-for="rd in reads"',        cls: 'clickable', click: 'viewRead(rd.id)',        label: 'rd.person' },
]

function locate(spec: Spec): string {
  const hits = LINES.filter((l) => l.includes(spec.marker) && l.includes(spec.cls) && l.includes('@click="' + spec.click + '"'))
  expect(hits.length, spec.id + ' 详情 li 应恰好一行，实际 ' + hits.length).toBe(1)
  return hits[0]
}

describe('R61 ProcessWork 两处详情 li 键盘可达', () => {
  it('① 两处详情 li 均补齐 role=button + tabindex=0 + 动态 aria-label', () => {
    for (const spec of SPECS) {
      const line = locate(spec)
      expect(line, spec.id + ' 缺 role="button"').toContain('role="button"')
      expect(line, spec.id + ' 缺 tabindex="0"').toContain('tabindex="0"')
      const label = attr(line, ':aria-label')
      expect(label, spec.id + ' 缺动态 aria-label').not.toBeNull()
      expect(label, spec.id + ' aria-label 应动态含 ' + spec.label).toContain(spec.label)
    }
  })

  it('② 两处 @keydown.enter.prevent handler 与同行 @click handler 逐字一致', () => {
    for (const spec of SPECS) {
      const line = locate(spec)
      const click = attr(line, '@click')
      const enter = attr(line, '@keydown.enter.prevent')
      expect(click, spec.id + ' 缺 @click').not.toBeNull()
      expect(enter, spec.id + ' 缺 @keydown.enter.prevent').not.toBeNull()
      expect(enter, spec.id + ' enter handler 应与 @click 逐字一致').toBe(click)
    }
  })

  it('③ 两处 @keydown.space.prevent handler 与同行 @click handler 逐字一致', () => {
    for (const spec of SPECS) {
      const line = locate(spec)
      const click = attr(line, '@click')
      const space = attr(line, '@keydown.space.prevent')
      expect(click, spec.id + ' 缺 @click').not.toBeNull()
      expect(space, spec.id + ' 缺 @keydown.space.prevent').not.toBeNull()
      expect(space, spec.id + ' space handler 应与 @click 逐字一致').toBe(click)
    }
  })

  it('④ @click 原只读 handler 逐字保留（viewAttachment/viewRead）', () => {
    for (const spec of SPECS) {
      const line = locate(spec)
      expect(attr(line, '@click'), spec.id + ' @click 原 handler 应逐字保留').toBe(spec.click)
    }
  })

  it('⑤ 键盘可达 li 恰好两处 + 流转记录 li 无 @click 未误改', () => {
    const kbd = LINES.filter((l) => l.includes('class="clickable"') && l.includes('@keydown.enter.prevent') && l.includes('role="button"'))
    expect(kbd.length).toBe(2)
    const rec = LINES.filter((l) => l.includes('v-for="rec in records"'))
    expect(rec.length).toBe(1)
    expect(rec[0], '流转记录 li 不应有 @click').not.toContain('@click')
    expect(rec[0], '流转记录 li 不应被补 role').not.toContain('role="button"')
  })

  it('⑥ script/style 分段 SHA256 HEAD==WT 逐字零改', () => {
    const a = SRC.indexOf('<template>')
    const b = SRC.indexOf('</template>') + '</template>'.length
    const c = SRC.indexOf('<style scoped>')
    expect(sha(SRC.slice(0, a) + SRC.slice(b, c)), 'script/head 段被改').toBe(HEAD_SCRIPT_SHA)
    expect(sha(SRC.slice(c)), 'style 段被改').toBe(STYLE_SHA)
  })
})
