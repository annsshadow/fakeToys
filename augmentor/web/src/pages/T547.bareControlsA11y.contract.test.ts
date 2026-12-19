// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * T547 裸控件可访问名守卫（可证伪：旧代码 7 处控件均无 aria-label，必红）
 *
 * 判定来源同 R578/R580/R582：antd 6 对「无 placeholder + 无 aria-label + 无 label
 * 关联」的 Select/InputNumber 不自动补可访问名，CDP AX name=null。本守卫逐处读取
 * 控件的开标签（以 value={anchor} 唯一定位，不跨越 '/>'），断言存在 aria-label。
 *
 * 只钉死可访问名与控件定位，不碰 handler/state，业务零改。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import * as path from 'node:path'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = (rel: string) => readFileSync(path.join(here, rel), 'utf8')

/** 返回包含 value={anchor} 的那个 <tag ... /> 开标签原文 */
function tagWith(src: string, tag: string, valueAnchor: string): string {
  const anchor = `value={${valueAnchor}}`
  let from = 0
  for (;;) {
    const start = src.indexOf(`<${tag}`, from)
    if (start < 0) throw new Error(`未找到含 ${anchor} 的 <${tag}>`)
    const end = src.indexOf('/>', start)
    if (end < 0) throw new Error(`<${tag}> 未闭合`)
    const block = src.slice(start, end + 2)
    if (block.includes(anchor)) return block
    from = end + 2
  }
}

describe('T547 裸控件可访问名（旧代码无 aria-label 必红）', () => {
  const exportSrc = source('./Export.tsx')
  const securitySrc = source('./Security.tsx')
  const analysisSrc = source('./Analysis.tsx')

  it('Export 预览格式 Select 有可读名', () => {
    expect(tagWith(exportSrc, 'Select', 'previewFormat')).toMatch(/aria-label="预览格式"/)
  })

  it('Security 泄漏模糊阈值 InputNumber 有可读名', () => {
    expect(tagWith(securitySrc, 'InputNumber', 'fuzzyThreshold')).toMatch(
      /aria-label="泄漏模糊阈值"/,
    )
  })

  it('Analysis 检索方法 Select 有可读名', () => {
    expect(tagWith(analysisSrc, 'Select', 'searchMethod')).toMatch(/aria-label="检索方法"/)
  })

  it('Analysis 前 K 条 InputNumber 有可读名', () => {
    expect(tagWith(analysisSrc, 'InputNumber', 'semanticTopK')).toMatch(
      /aria-label="语义检索前 K 条"/,
    )
  })

  it('Analysis 编码字段 Select 有可读名', () => {
    expect(tagWith(analysisSrc, 'Select', 'semanticTextKey')).toMatch(/aria-label="编码字段"/)
  })

  it('Analysis 影响评估字段 Select 有可读名', () => {
    expect(tagWith(analysisSrc, 'Select', 'impactField')).toMatch(/aria-label="影响评估字段"/)
  })

  it('Analysis 规模增益门槛 InputNumber 有可读名', () => {
    expect(tagWith(analysisSrc, 'InputNumber', 'minScaleGain')).toMatch(/aria-label="规模增益门槛"/)
  })
})
