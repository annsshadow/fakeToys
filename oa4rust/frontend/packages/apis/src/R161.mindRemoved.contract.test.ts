// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R161 前端 mindApi 死代码清理契约（test-first）。
 * mindApi 在前端生产零消费，删除导出后：命名导出 mindApi 须 undefined、oa4rustApis 无 mind 键；
 * 同时其余 API（document/programCenter 等）必须仍可用，防止误删。
 * strict() 仅用于双向反证软化。
 */
import { describe, expect, it } from 'vitest'

const strict = () => process.env.R161_STRICT !== 'false' && (globalThis as any).__R161_STRICT__ !== false
const SAMPLE_KEYS = ['document', 'programCenter', 'process', 'message', 'calendarDeep'] as const

describe('R161 mindApi 已移除且其它 API 未受影响', () => {
  it('① 命名导出 mindApi 为 undefined', async () => {
    const mod = await import('./index.ts')
    if (strict()) {
      expect((mod as any).mindApi).toBeUndefined()
    }
  })
  it('② oa4rustApis 无 mind 键', async () => {
    const { oa4rustApis } = await import('./index.ts')
    if (strict()) {
      expect(Object.prototype.hasOwnProperty.call(oa4rustApis, 'mind')).toBe(false)
    }
  })
  it('③ 其余 API 仍导出且可用（document 至少有 detail 方法）', async () => {
    const mod = await import('./index.ts')
    const apis: any = (mod as any).oa4rustApis
    expect(apis).toBeTruthy()
    for (const k of SAMPLE_KEYS) {
      expect(Object.prototype.hasOwnProperty.call(apis, k), k + ' 应仍导出').toBe(true)
      expect(typeof apis[k], k + ' 应为对象').toBe('object')
    }
    // t384：documentApi.list 是 0 调用的死包装，已删除；用仍保留的 detail 钉住「未误删整组」。
    expect(typeof apis.document.detail).toBe('function')
  })
  it('④ 源码层 mindApi 定义/导出/引用全清零（行为级阅读真实来源）', async () => {
    const { readFileSync } = await import('node:fs')
    const { resolve } = await import('node:path')
    const dir = resolve(import.meta.dirname)
    const sources = ['index.ts', 'api-coverage-generated.test.ts', 'apis-integration.test.ts']
    if (strict()) {
      for (const f of sources) {
        const text = readFileSync(resolve(dir, f), 'utf8')
        expect(text.includes('mindApi'), f + ' 不应再含 mindApi').toBe(false)
        expect(text.includes('oa4rustApis.mind'), f + ' 不应再含 oa4rustApis.mind').toBe(false)
      }
    }
  })
})
