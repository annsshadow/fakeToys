// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R573 草稿「继续编辑」契约：草稿记录的流程必须在已加载清单里匹配成功才自动选中，
 * 匹配不到只如实提示；两种提示文案都必须在「未选中/已选中流程」两种状态下真实渲染；
 * 草稿箱的流程名与状态列取后端真实字段并保留空值占位。
 *
 * 三条反证都从真实源文件文本做一次性变异，先证明变异确实发生，再证明对应守卫会失守：
 *  ⑥ 删掉自动选中 → 匹配守卫必红；
 *  ⑦ 提示回到旧的单一句子 → 文案守卫必红；
 *  ⑧ 直接用草稿记录的 id 赋值（凭空选中列表里没有的流程）→ 匹配守卫必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VDIR = import.meta.dirname
const START = resolve(VDIR, 'StartProcessView.vue')
const BOX = resolve(VDIR, 'DraftBoxView.vue')
const startSrc = readFileSync(START, 'utf8')
const boxSrc = readFileSync(BOX, 'utf8')

const OLD_NOTICE = '已载入草稿，请选择对应流程后核对内容'
const SELECTED_NOTICE = '已载入草稿，已按草稿记录选中流程，请核对内容后发起'
const UNSELECTED_NOTICE = '已载入草稿，但草稿记录的流程当前不可发起，请重新选择流程'

/** 草稿回填相关代码段：从 selectDraftProcess 到 onMounted 之前。 */
function draftSection(src: string): string {
  const start = src.indexOf('function selectDraftProcess')
  if (start < 0) return ''
  const end = src.indexOf('onMounted(')
  return end < 0 ? '' : src.slice(start, end)
}

/** 自动选中只发生在清单匹配成功之后，且绝不直接用草稿记录里的 id 赋值。 */
function selectsOnlyMatched(src: string): boolean {
  const s = draftSection(src)
  if (!s) return false
  const match = s.indexOf('const matched = processes.value.find(')
  const guard = s.indexOf('if (!matched)')
  const assign = s.indexOf('selectedProcessId.value = matched.id')
  return match >= 0 && guard > match && assign > guard && !s.includes('selectedProcessId.value = target')
}

/** 两种提示都在、旧的单一句子已消失。 */
function noticesComplete(src: string): boolean {
  return src.includes(SELECTED_NOTICE) && src.includes(UNSELECTED_NOTICE) && !src.includes(OLD_NOTICE)
}

/** 提示区块在 !selectedProcessId 分支判断之前，未选中流程时也能渲染。 */
function noticeOutsideSelectionBranch(src: string): boolean {
  const notice = src.indexOf('data-testid="start-draft-notice"')
  const branch = src.indexOf('<p v-if="!selectedProcessId"')
  return notice >= 0 && branch >= 0 && notice < branch
}

/** 草稿箱流程名列取 processName、空值占位「—」。 */
function boxProcessName(src: string): boolean {
  return src.includes("const raw = String(row.processName ?? row.xprocessName ?? '').trim()") && src.includes("return raw || '—'")
}

/** 草稿箱状态列取 status、空值「草稿」并交给 statusLabels 中文化。 */
function boxStatus(src: string): boolean {
  return (
    src.includes("const raw = String(row.status ?? row.xstatus ?? '').trim()")
    && src.includes("return raw || '草稿'")
    && src.includes(':label-map="DRAFT_STATUS_LABELS"')
  )
}

describe('R573 草稿继续编辑（自动选中流程 / 两种提示 / 草稿箱真实列值）', () => {
  it('① loadDraft 读取草稿时回填流程，并在已加载清单中匹配后才自动选中', () => {
    expect(startSrc).toContain('const matched = processes.value.find((p) => p.id === target)')
    expect(startSrc).toContain('selectedProcessId.value = matched.id')
    expect(startSrc).toContain('selectedProcessName.value = matched.displayName')
    expect(selectsOnlyMatched(startSrc)).toBe(true)
  })

  it('② 两种 draftNotice 文案都在，旧的单一句子已删除', () => {
    expect(noticesComplete(startSrc)).toBe(true)
  })

  it('③ 提示区块位于 !selectedProcessId 分支之前，未选中流程时也真实渲染', () => {
    expect(noticeOutsideSelectionBranch(startSrc)).toBe(true)
    expect(startSrc).toContain('<NoticeBar tone="info" :text="draftNotice" />')
    expect(startSrc).toContain('<router-link to="/approval/draft">前往草稿箱</router-link>')
  })

  it('④ 匹配不到时不选流程，只给如实提示', () => {
    const s = draftSection(startSrc)
    const guard = s.indexOf('if (!matched)')
    const notice = s.indexOf(UNSELECTED_NOTICE)
    const assign = s.indexOf('selectedProcessId.value = matched.id')
    expect(guard).toBeGreaterThanOrEqual(0)
    expect(notice).toBeGreaterThan(guard)
    expect(assign).toBeGreaterThan(notice)
    expect(s.slice(notice, assign)).toContain('return')
  })

  it('⑤ 草稿箱流程名列取 processName（空→—），状态列取 status（空→草稿，其余中文化）', () => {
    expect(boxProcessName(boxSrc)).toBe(true)
    expect(boxStatus(boxSrc)).toBe(true)
  })

  it('⑥ 反证一：删掉自动选中 → 匹配守卫必红', () => {
    expect(selectsOnlyMatched(startSrc)).toBe(true)
    const mutated = startSrc.replace('selectedProcessId.value = matched.id', '')
    expect(mutated).not.toBe(startSrc)
    expect(selectsOnlyMatched(mutated)).toBe(false)
  })

  it('⑦ 反证二：提示回到旧的单一句子 → 文案守卫必红', () => {
    expect(noticesComplete(startSrc)).toBe(true)
    const mutated = startSrc.split(SELECTED_NOTICE).join(OLD_NOTICE).split(UNSELECTED_NOTICE).join(OLD_NOTICE)
    expect(mutated).not.toBe(startSrc)
    expect(noticesComplete(mutated)).toBe(false)
  })

  it('⑧ 反证三：直接用草稿记录的 id 赋值（凭空选中）→ 匹配守卫必红', () => {
    expect(selectsOnlyMatched(startSrc)).toBe(true)
    const mutated = startSrc.replace('selectedProcessId.value = matched.id', 'selectedProcessId.value = target')
    expect(mutated).not.toBe(startSrc)
    expect(selectsOnlyMatched(mutated)).toBe(false)
  })
})
