// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #556：埋点属性值按 UTF-8 64 字节截断且不切开码点，
 * 与服务端 telemetry.go 的 len(v)>64 + utf8.RuneStart 回退口径一致。
 */
import { beforeEach, afterEach, describe, expect, it, vi } from 'vitest'
import { installUniMock } from '../test/uni-mock'

let um: ReturnType<typeof installUniMock>
beforeEach(() => {
  um = installUniMock()
  vi.resetModules()
})
afterEach(() => {
  vi.unstubAllGlobals()
})

/** 与服务端 telemetry.go:128-143 同算法的 JS 参考实现（UTF-8 字节 + 码点边界）。 */
function serverTruncate(v: string): string {
  const bytes = new TextEncoder().encode(v)
  if (bytes.length <= 64) return v
  let cut = 64
  while (cut > 0 && (bytes[cut] & 0xc0) === 0x80) cut--
  return new TextDecoder('utf-8').decode(bytes.subarray(0, cut))
}

describe('#556 埋点属性 UTF-8 字节截断口径', () => {
  it('长中文值与 emoji 的客户端裁剪结果与服务端一致，且不切开码点', async () => {
    const t = await import('./telemetry')
    const cases = [
      '汉'.repeat(40), // 120 字节 → 21 汉字（63 字节）
      'a'.repeat(70), // 70 ASCII → 64 字节
      '汉'.repeat(20) + '🎯'.repeat(20), // 60 + 80 = 140 字节，64 字节边界落在一个 emoji 内
      'ab' + '🔥'.repeat(30),
      '汉'.repeat(21), // 恰好 63 字节
      '汉'.repeat(21) + 'a', // 恰好 64 字节
      '汉'.repeat(21) + 'ab', // 65 字节 → 回退到 63 字节
    ]
    t.resetTelemetry()
    for (const value of cases) {
      t.track('page_view', { page: value })
    }
    const events = t.telemetryEvents()
    expect(events).toHaveLength(cases.length)
    for (let i = 0; i < cases.length; i++) {
      const actual = events[i]!.props.page
      const expected = serverTruncate(cases[i]!)
      expect(actual, 'case ' + i).toBe(expected)
      expect(new TextEncoder().encode(actual).length).toBeLessThanOrEqual(64)
    }
    expect(um.mock.setStorageSync).toHaveBeenCalled()
  })
})
