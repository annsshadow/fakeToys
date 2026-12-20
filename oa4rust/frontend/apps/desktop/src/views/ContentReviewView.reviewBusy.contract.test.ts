// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 内容审核「确认执行」防重契约（t486）。
 *
 * 缺陷：ConfirmDialog(:140) 没有 busy，`review()` 也没有重入守卫 —— 确认框关闭后
 * 请求仍在飞，连点确认会重复提交同一份审核（后端会写多条审计）。
 *
 * 判据（可证伪）：busy 旗标存在、进入即置位、finally 复位、ConfirmDialog 绑定、
 * 失败仍回显服务端原文。
 */
// @vitest-environment node
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const SRC = readFileSync(resolve(import.meta.dirname, 'ContentReviewView.vue'), 'utf8')

describe('内容审核确认防重', () => {
  it('review() 有重入守卫与 finally 复位', () => {
    expect(SRC).toMatch(/const reviewBusy = ref\(false\)/)
    expect(SRC).toMatch(/if \(reviewBusy\.value\) return/)
    expect(SRC).toMatch(/reviewBusy\.value = true/)
    expect(SRC).toMatch(/finally \{ reviewBusy\.value = false \}/)
  })

  it('ConfirmDialog 绑定 busy，防连点', () => {
    expect(SRC).toMatch(/<ConfirmDialog[^>]*:busy="reviewBusy"/s)
  })

  it('失败仍回显服务端原文', () => {
    expect(normSrc(SRC)).toContain("describeFailure('审核失败', error)")
  })
})
