// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t27 · 跨页面回归：离开 start 页再回来，已创建的实例必须被复用。
 *
 * createdWorkId 只活在页面内存里，t14 的续作提示只覆盖「不离开页面」。这里断言
 * restorePendingWork() 从 storage 恢复流程选择、标题与实例 id，从而让重试只保存表单；
 * 过期记录不恢复。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'
import { PENDING_WORK_KEY, PENDING_WORK_TTL_MS, readPendingWork, savePendingWork, type SyncStorage } from './pendingWork'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'start.vue'), 'utf8')

let restoreCode = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('function restorePendingWork')
  expect(start, 'start.vue 必须有 restorePendingWork').toBeGreaterThan(-1)
  const end = body.indexOf('onLoad(async', start)
  expect(end, 'restorePendingWork 之后必须有 onLoad 边界').toBeGreaterThan(start)
  const code = (
    await transformWithEsbuild(body.slice(start, end), 't27-start.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  restoreCode = `${code}\nmodule.exports = { restorePendingWork, dropPendingWork }`
})

function fakeStorage(): SyncStorage & { data: Map<string, unknown> } {
  const data = new Map<string, unknown>()
  return {
    data,
    getStorageSync: (key) => data.get(key),
    setStorageSync: (key, value) => void data.set(key, value),
    removeStorageSync: (key) => void data.delete(key),
  }
}

function run(storage: SyncStorage, now = 2_000): Record<string, any> {
  const refs = {
    selectedProcessId: { value: '' },
    selectedProcessName: { value: '' },
    title: { value: '' },
    createdWorkId: { value: '' },
    submitTip: { value: '' },
  }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    uni: storage,
    readPendingWork: (s: SyncStorage) => readPendingWork(s, now),
    ...refs,
  }
  vm.createContext(sandbox)
  new vm.Script(restoreCode).runInContext(sandbox)
  sandbox.module.exports.restorePendingWork()
  return { ...refs, sandbox }
}

describe('start 页跨页面续作（t27）', () => {
  it('进入页面即恢复流程、标题与已创建实例 id', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-9', processId: 'process-9', processName: '采购申请', title: '9 月采购' }, 1_000)
    const state = run(storage)
    expect(state.selectedProcessId.value).toBe('process-9')
    expect(state.selectedProcessName.value).toBe('采购申请')
    expect(state.title.value).toBe('9 月采购')
    expect(state.createdWorkId.value).toBe('work-9')
    expect(state.submitTip.value).toContain('work-9')
  })

  it('过期记录不恢复（用户从干净的发起页开始）', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { workId: 'work-9', processId: 'process-9', processName: '采购申请', title: '9 月采购' }, 1_000)
    const state = run(storage, 1_000 + PENDING_WORK_TTL_MS + 1)
    expect(state.selectedProcessId.value).toBe('')
    expect(state.createdWorkId.value).toBe('')
    expect(storage.data.has(PENDING_WORK_KEY)).toBe(false)
  })

  it('onLoad 在有草稿时不恢复半成品记录（草稿走自己的续作路径）', () => {
    expect(source).toMatch(/if \(!draftId\) restorePendingWork\(\)/)
  })
})
