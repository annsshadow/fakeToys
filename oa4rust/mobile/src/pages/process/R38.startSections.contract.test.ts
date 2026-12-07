// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './start.vue')
const SRC = readFileSync(P, 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

const HEAD_SCRIPT = 'e4deba573c34c4098b79bcb57e77147cd1d2e4e9abbdc5e9438b4001ac1f9769'
const HEAD_STYLE = '84eba93b2b92e26ad2a2ff5f18019186a74fcf63dbfdbaf68b8473f01a60e410'

const A_OPEN = '<view class="start-section" role="region" aria-label="流程选择">'
const B_OPEN = '<view class="start-section" role="region" aria-label="工作信息">'
const C_OPEN = '<view class="start-section" role="region" aria-label="发起操作">'
const TPL_END = '</template>'

function between(start: string, end: string): string {
  const a = SRC.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = SRC.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return SRC.slice(a + start.length, b)
}

const selectSlice = between(A_OPEN, B_OPEN)
const infoSlice = between(B_OPEN, C_OPEN)
const actionSlice = between(C_OPEN, TPL_END)
const SCRIPT = SRC.slice(0, SRC.indexOf('<template>'))
const STYLE = SRC.slice(SRC.indexOf('<style'))

describe('R38 start.vue 发起流程页三分区 IA 契约', () => {
  it('①三分区 role=region 顺序与切片归属', () => {
    expect((SRC.match(/role="region"/g) ?? []).length).toBe(3)
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(SRC.match(/aria-label="流程选择"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="工作信息"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="发起操作"/g)?.length ?? 0).toBe(1)
    expect(selectSlice).toContain('v-if="loading"')
    expect(selectSlice).toContain('v-else-if="processes.length === 0 && processError"')
    expect(selectSlice).toContain('v-else-if="processes.length === 0"')
    expect(selectSlice).toContain('v-else class="proc-list"')
    expect(selectSlice).not.toContain('v-model="title"')
    expect(infoSlice).toContain('v-model="title"')
    expect(infoSlice).toContain('v-if="showForm"')
    expect(infoSlice).toContain('formError')
    expect(infoSlice).not.toContain('proc-list')
    expect(actionSlice).toContain('submitTip')
    expect(actionSlice).toContain('@tap="submit"')
    expect(actionSlice).not.toContain('v-model=')
  })

  it('②三分区顶层开标签严格相邻 b=a+1/c=b+1，禁 spacer 插空', () => {
    const openings = SRC.split('\n').filter((l) => /^ {4}<view\b/.test(l))
    expect(openings.length).toBe(3)
    const a = openings.findIndex((l) => l.includes('aria-label="流程选择"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(openings[a + 1]).toContain('aria-label="工作信息"')
    expect(openings[a + 2]).toContain('aria-label="发起操作"')
  })

  it('③A区四态互斥链严格相邻 loading-error-empty-proc-list', () => {
    const opens = selectSlice.split('\n').filter((l) => /^ {8}<view\b/.test(l))
    const i = opens.findIndex((l) => l.includes('v-if="loading"'))
    expect(i, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'error 态未紧随 loading').toContain('v-else-if="processes.length === 0 && processError"')
    expect(opens[i + 2], 'empty 态未紧随 error').toContain('v-else-if="processes.length === 0"')
    expect(opens[i + 3], 'proc-list 未紧随 empty').toContain('v-else class="proc-list"')
  })

  it('④字段控件与事件真消费、按名取值禁位置拆分', () => {
    for (const t of ["f.type === 'text'", "f.type === 'textarea'", "f.type === 'number'", "f.type === 'date'", "f.type === 'select'", "f.type === 'checkbox'", "f.type === 'attachment'"]) {
      expect(infoSlice).toContain(t)
    }
    expect(infoSlice).toContain('@input="onFieldInput(f, $event)"')
    expect(infoSlice).toContain('@change="onFieldSelect(f, $event)"')
    expect(infoSlice).toContain('@tap="toggleCheck(f, o.value)"')
    expect(infoSlice).toContain('@tap="removeAttachment(f, a.id)"')
    expect(infoSlice).toContain('@tap="pickAttachment(f)"')
    expect(infoSlice).toContain('values[f.key]')
    expect(infoSlice).toContain('attachments[f.key]')
    expect(selectSlice).toContain('@tap="pickProcess(p)"')
    expect(selectSlice).toContain('@tap="loadProcesses"')
    expect(infoSlice).not.toContain('.split(')
    expect(infoSlice).not.toMatch(/\[[01]\]/)
  })

  it('⑤script/style 逐字零改与在途守卫锚点保留', () => {
    expect(sha256(SCRIPT)).toBe(HEAD_SCRIPT)
    expect(sha256(STYLE)).toBe(HEAD_STYLE)
    expect(SCRIPT).toContain('if (submitting.value) return')
    expect(SCRIPT).toContain("onceAction('process-start-submit')")
    expect(SCRIPT).toContain('submitting.value = true')
    expect(SCRIPT).toContain('processApi.startWork(')
    expect(SCRIPT).toContain("feedback.success('流程已发起')")
    expect(SCRIPT).toContain('function shortProcessId(')
    expect(SCRIPT).toContain('async function uploadAttachment(')
    expect(SCRIPT).not.toContain('role="region"')
  })

  it('⑥守卫锚点保留、样式零改、职责边界无死控件', () => {
    expect(SRC).toContain('<view class="page ai-surface-gradient">')
    expect(SRC).toContain('class="submit ai-brand-fill"')
    expect(SRC).toContain('aria-label="流程标题"')
    expect(SRC).toContain('class="ai-skeleton-list"')
    expect(STYLE).not.toContain('role="region"')
    expect(STYLE).not.toContain('@tap')
    expect(SRC).not.toContain('href="#"')
    expect(selectSlice).not.toContain('流程已发起')
    expect(actionSlice).not.toContain('v-model=')
  })
})
