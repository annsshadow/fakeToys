// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t58 契约：H5 审批页第四个「抄送」页签。
 * 静态钉 services 端点与页签表；运行时经 esbuild + vm 真执行 fetchPage，钉 read 分派与三旧页签不回归；
 * 并为页签项/read 分支各做变异体反证（删掉后判定必须变红）。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const pageSrc = readFileSync(path.join(here, 'process.vue'), 'utf8')
const servicesSrc = readFileSync(path.join(here, '../../services/index.ts'), 'utf8')

function scriptBody(): string {
  const open = pageSrc.indexOf('>', pageSrc.indexOf('<script setup'))
  const close = pageSrc.indexOf('</script>', open)
  return pageSrc.slice(open + 1, close)
}

interface Call {
  method: string
  page: number
  size: number
}

async function fetchPageHarness(
  mutate?: (src: string) => string,
): Promise<{ fetchPage: (tab: string, page: number, size: number) => Promise<unknown>; calls: Call[] }> {
  const body = scriptBody()
  const start = body.indexOf('function fetchPage')
  const end = body.indexOf('async function loadFirst', start)
  expect(start).toBeGreaterThan(-1)
  expect(end).toBeGreaterThan(start)
  const raw = body.slice(start, end)
  const snippet = (
    await transformWithEsbuild(mutate ? mutate(raw) : raw, 't58-process.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  const calls: Call[] = []
  const record = (method: string) => async (page: number, size: number) => {
    calls.push({ method, page, size })
    return { data: [] }
  }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    processApi: {
      pendingList: record('pendingList'),
      completedList: record('completedList'),
      startedList: record('startedList'),
      readList: record('readList'),
    },
  }
  vm.createContext(sandbox)
  new vm.Script(snippet + '\nmodule.exports = { fetchPage }').runInContext(sandbox)
  return { fetchPage: sandbox.module.exports.fetchPage, calls }
}

describe('processApi.readList 端点', () => {
  it('新增 read 读端走 /read/list/my/paging 的 GET', () => {
    expect(servicesSrc).toContain('readList: (page: number, size: number) =>')
    expect(servicesSrc).toContain('/processplatform/assemble/surface/read/list/my/paging/')
    expect(servicesSrc).toMatch(/readList:[\s\S]{0,120}mapi\.get<ProcessTaskRow\[\]>\(/)
  })

  it('三个既有方法路径与动词未改', () => {
    expect(servicesSrc).toContain('/processplatform/assemble/surface/task/list/my/paging/')
    expect(servicesSrc).toContain('/processplatform/assemble/surface/taskcompleted/list/my/paging/')
    expect(servicesSrc).toContain('mapi.post<ProcessWorkRow[]>(')
    expect(servicesSrc).toContain('/processplatform/assemble/surface/work/list/my/paging/')
  })
})

describe('抄送页签', () => {
  const tabTable = pageSrc.slice(pageSrc.indexOf('const tabs:'), pageSrc.indexOf('const active ='))

  it('四个页签含抄送，TabKey 同步扩展', () => {
    expect(pageSrc).toContain("type TabKey = 'pending' | 'done' | 'started' | 'read'")
    for (const key of ['pending', 'done', 'started', 'read']) expect(tabTable).toContain("key: '" + key + "'")
    expect(tabTable).toContain("label: '抄送'")
  })

  it('正向反证：删掉抄送页签后判定必须为假', () => {
    const hasRead = (src: string): boolean => src.includes("key: 'read', label: '抄送'")
    expect(hasRead(pageSrc)).toBe(true)
    expect(hasRead(pageSrc.replace("{ key: 'read', label: '抄送' },", ''))).toBe(false)
  })

  it('持久化恢复与空态模板天然覆盖新页签', () => {
    expect(pageSrc).toContain('tabs.some((t) => t.key === stored)')
    expect(pageSrc).toContain('暂无{{ tabs.find((t) => t.key === active)?.label }}')
  })
})

describe('fetchPage 分派', () => {
  it('read 页签请求 readList', async () => {
    const h = await fetchPageHarness()
    await h.fetchPage('read', 2, 50)
    expect(h.calls).toEqual([{ method: 'readList', page: 2, size: 50 }])
  })

  it('三个旧页签分派不回归', async () => {
    const h = await fetchPageHarness()
    await h.fetchPage('pending', 1, 50)
    await h.fetchPage('done', 1, 50)
    await h.fetchPage('started', 1, 50)
    expect(h.calls.map((c) => c.method)).toEqual(['pendingList', 'completedList', 'startedList'])
  })

  it('正向反证：删掉 read 分支后同一调用不再命中 readList', async () => {
    const h = await fetchPageHarness((src) => src.replace(': processApi.readList(targetPage, size)', ': Promise.resolve(undefined)'))
    await h.fetchPage('read', 1, 50)
    expect(h.calls).toEqual([])
  })
})

describe('抄送行复用中文化与清洗口径', () => {
  it('标题经 titleOf、状态经 statusLabel，不直出原始字段', () => {
    expect(pageSrc).toContain('{{ titleOf(row, i) }}')
    expect(pageSrc).toContain('statusLabel(row.taskStatus || row.workStatus)')
    expect(pageSrc).toContain('statusLabel(v)')
    expect(pageSrc).not.toMatch(/\{\{\s*(?:row\.)?title\s*\}\}/)
  })
})
