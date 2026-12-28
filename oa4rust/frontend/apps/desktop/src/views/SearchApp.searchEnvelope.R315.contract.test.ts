// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

/**
 * R315 D1 真 bug 回归契约（t1005 精简版）。
 *
 * 原 5 条纯源码文本断言已全部转为行为断言，覆盖者 =
 * SearchApp.business.behavior.test.ts：
 * - 信封不得整体赋给 results / 必须解包 designList+viewList / 扁平映射字段 /
 *   results 必须是合并数组 → 「R315 D1：后端分组信封解包后真的渲染出设计/视图结果」
 *   （注入旧实现 results.value = envelope 时该用例精确红）；
 * - 失败提示 describeListError → 「搜索失败时渲染 describeListError 的提示」。
 *
 * 此处只保留「真调用」级接线守卫：搜索端点与 Runner 必须仍被真实调用。
 * 本文件无 CSS/样式断言，故无 jsdom 不可观测项需保留。
 */
const src = readFileSync(fileURLToPath(new URL('./SearchApp.vue', import.meta.url)), 'utf8')

function doSearchBody(source: string): string {
  const start = source.indexOf('async function doSearch()')
  expect(start, '未找到 doSearch 函数').toBeGreaterThan(-1)
  // t11：doSearch 的切片边界改为「下一个顶层 function 声明」，不再依赖已删除的 loadSearchTwin 锚点。
  const rest = source.slice(start + 1)
  const next = /\n(?:async )?function \w+\(/.exec(rest)
  return source.slice(start, next ? start + 1 + next.index : source.indexOf('</script>', start))
}

describe('SearchApp 搜索接线契约（R315 D1）', () => {
  const body = doSearchBody(src)

  it('真调用：搜索端点与 Runner 仍在 doSearch 内', () => {
    expect(body).toMatch(/searchService\.queryView\(/)
    expect(readFileSync(fileURLToPath(new URL('../../../../packages/apis/src/domainFacades.ts', import.meta.url)), 'utf8'))
      .toMatch(/queryView:\s*\(key: string, options\?: \{ signal\?: AbortSignal \}\)\s*=>\s*guardEnvelope\(api\.post\('\/queryview\/search'/)
    expect(body).toMatch(/searchRun\.run\(/)
  })
})
