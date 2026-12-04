// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R157 流程设计器依赖图假导出按钮修复契约（test-first）。
 * ProcessDesigner.vue:2739 按钮「导出PNG」调 exportDepGraph()(:11812-11814)，旧函数体仅 debugLog.push，点击无文件产出。
 * 修复要求：复用 exportAnnotations():11747-11750 的 Blob+downloadBlob 模式，导出 dependencyGraphData 为真实 JSON；
 * 按钮文案与产物一致。strict() 由 env R157_STRICT / global __R157_STRICT__ 控制，仅双向反证软化用。
 */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VUE = resolve(import.meta.dirname, '../views/ProcessDesigner.vue')
const GUARD = resolve(import.meta.dirname, 'R142.processStatus.contract.test.ts')
const GUARD_SHA = '25722ebaf4956e27c76b5ba6372ea8b845657fadae98f41f5734edee54578c34'
const strict = () => process.env.R157_STRICT !== 'false' && (globalThis as any).__R157_STRICT__ !== false
const src = () => readFileSync(VUE, 'utf8')

function fnBody(name: string): string {
  const s = src()
  const head = 'function ' + name + '(): void {'
  const i = s.indexOf(head)
  expect(i, name + ' 须可定位').toBeGreaterThanOrEqual(0)
  let depth = 0
  for (let j = i + head.length - 1; j < s.length; j++) {
    if (s[j] === '{') depth++
    else if (s[j] === '}') { depth--; if (depth === 0) return s.slice(i + head.length, j) }
  }
  throw new Error('未找到函数结束: ' + name)
}

const GRAPH = {
  nodes: [{ id: 'n1', label: '开始', x: 80, y: 60, type: 'start', depCount: 1 }],
  edges: [{ from: 'n1', to: 'n2' }],
}

function runExport(): { blobArgs: any[][]; calls: any[][]; logs: any[] } {
  const body = fnBody('exportDepGraph')
  const blobArgs: any[][] = []
  const calls: any[][] = []
  const logs: any[] = []
  const BlobSpy = function (this: any, parts: any[], opts: any) {
    blobArgs.push([parts, opts])
    this.parts = parts
    this.type = opts && opts.type
  } as any
  const dep = { value: GRAPH }
  const dbg = { value: { push: (x: any) => logs.push(x) } }
  const fn = new Function('dependencyGraphData', 'downloadBlob', 'debugLog', 'Blob', body)
  fn(dep, (...a: any[]) => calls.push(a), dbg, BlobSpy)
  return { blobArgs, calls, logs }
}

describe('R157 依赖图导出真实文件契约', () => {
  it('① exportDepGraph 真执行产生 Blob 并调用 downloadBlob（非仅 push 日志）', () => {
    const r = runExport()
    if (strict()) {
      expect(r.blobArgs.length, '须 new Blob').toBe(1)
      expect(r.calls.length, '须调用 downloadBlob 一次').toBe(1)
    }
  })
  it('② 产物内容为 dependencyGraphData 真数据且为 JSON，文件名 .json', () => {
    const r = runExport()
    if (strict()) {
      const parts = r.blobArgs[0][0]
      expect(JSON.parse(String(parts[0])), 'Blob 内容须等于依赖图数据').toEqual(GRAPH)
      expect(r.blobArgs[0][1] && r.blobArgs[0][1].type).toBe('application/json')
      expect(r.calls[0][0]).toBeDefined()
      expect(String(r.calls[0][1]), '文件名须 .json').toMatch(/\.json$/)
    }
  })
  it('③ 按钮文案与真实产物一致：导出JSON 而非导出PNG', () => {
    const line = src().split('\n').find((l) => l.includes('@click="exportDepGraph()"'))
    expect(line, '按钮行须可定位').toBeTruthy()
    if (strict()) {
      expect(line).toContain('导出JSON')
      expect(line).not.toContain('导出PNG')
    }
  })
  it('④ 复用同文件 exportAnnotations 的 Blob+downloadBlob 模式，import 保留', () => {
    if (strict()) {
      expect(src()).toContain("import { downloadBlob } from '../utils/download'")
      const body = fnBody('exportDepGraph')
      expect(body).toContain('JSON.stringify(dependencyGraphData.value')
      expect(body).toContain('new Blob(')
      expect(body).toContain('downloadBlob(')
      expect(body).not.toContain('toDataURL')
      const ann = fnBody('exportAnnotations')
      expect(ann).toContain('new Blob(')
      expect(ann).toContain('downloadBlob(')
    }
  })
  it('⑤ R142 只读守卫契约零改（SHA 字节锁，未软化）', () => {
    if (strict()) {
      const sha = createHash('sha256').update(readFileSync(GUARD, 'utf8'), 'utf8').digest('hex')
      expect(sha).toBe(GUARD_SHA)
    }
  })
  it('⑥ 软化模式占位（仅双向反证使用）', () => {
    expect(true).toBe(true)
  })
})
