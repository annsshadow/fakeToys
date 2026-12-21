// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t14 · 发起流程「部分失败」不得重复建单。
 *
 * 业务缺口：submit() 先 POST 建工作实例（startWork），再 PUT 表单数据（saveWorkData）。
 * 建单成功、保存表单失败（网络超时 / 5xx / 会话刷新失败）时，旧实现只提示「发起失败」
 * 并留在原页；用户再点一次「发起」会再建一个工作实例，产生重复审批单。
 *
 * 本测试沿用本包既有约定（process.rollback.test.ts / process.detailSection.test.ts）：
 * node 环境无法挂载 .vue，因此抽取 start.vue 的真实 submit() 脚本片段，
 * 在 vm 沙箱里用真实门面桩驱动，断言运行时行为而非源码文本。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'
import { PENDING_WORK_KEY, clearPendingWork, readPendingWork, savePendingWork } from './pendingWork'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'start.vue'), 'utf8')

let submitCode = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('async function submit')
  expect(start, 'start.vue 必须有 submit').toBeGreaterThan(-1)
  const end = body.indexOf('\nfunction onFieldInput', start)
  const snippet = body.slice(start, end >= 0 ? end : undefined)
  const code = (
    await transformWithEsbuild(snippet, 't14-start.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  submitCode = `${code}\nmodule.exports = { submit }`
})

interface Calls {
  starts: number
  saves: number
  switched: number
  success: string[]
}

function run(opts: { startWork?: () => Promise<unknown>; saveWorkData?: () => Promise<unknown> }): {
  submit: () => Promise<void>
  calls: Calls
  tip: { value: string }
  storage: { data: Map<string, unknown>; getStorageSync: (k: string) => unknown; setStorageSync: (k: string, v: unknown) => void; removeStorageSync: (k: string) => void }
} {
  const calls: Calls = { starts: 0, saves: 0, switched: 0, success: [] }
  const tip = { value: '' }
  const data = new Map<string, unknown>()
  const storage = {
    data,
    getStorageSync: (key: string) => data.get(key),
    setStorageSync: (key: string, value: unknown) => void data.set(key, value),
    removeStorageSync: (key: string) => void data.delete(key),
  }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    Error,
    submitting: { value: false },
    onceAction: () => true,
    selectedProcessId: { value: 'process-1' },
    selectedProcessName: { value: '差旅报销' },
    title: { value: '差旅报销' },
    submitTip: tip,
    fields: { value: [{ key: 'f1', type: 'text', label: '事由', required: false }] },
    values: { value: { f1: '出差' } },
    errors: { value: {} },
    attachments: { value: {} },
    createdWorkId: { value: '' },
    validateSimpleForm: () => ({}),
    processApi: {
      startWork: () => {
        calls.starts += 1
        return opts.startWork ? opts.startWork() : Promise.resolve({ data: { id: 'work-1' } })
      },
      saveWorkData: () => {
        calls.saves += 1
        return opts.saveWorkData ? opts.saveWorkData() : Promise.resolve({})
      },
    },
    feedback: {
      success: (m: string) => calls.success.push(m),
      error: () => {},
    },
    uni: {
      setStorageSync: storage.setStorageSync,
      getStorageSync: storage.getStorageSync,
      removeStorageSync: storage.removeStorageSync,
      switchTab: () => {
        calls.switched += 1
      },
    },
    savePendingWork,
    clearPendingWork,
    dropPendingWork: (processId?: string) => clearPendingWork(storage, processId),
  }
  vm.createContext(sandbox)
  new vm.Script(submitCode).runInContext(sandbox)
  return { submit: sandbox.module.exports.submit, calls, tip, storage }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('发起流程部分失败不重复建单（t14）', () => {
  it('表单保存失败后重试只重试保存，不再建第二个工作实例', async () => {
    let saveAttempts = 0
    const h = run({
      saveWorkData: () => {
        saveAttempts += 1
        return saveAttempts === 1 ? Promise.reject(new Error('network timeout')) : Promise.resolve({})
      },
    })
    await h.submit()
    await flush()
    expect(h.calls.starts, '第一次提交应建单').toBe(1)
    expect(h.calls.saves, '第一次提交应尝试保存表单').toBe(1)
    // 失败提示必须说明「流程已创建」，不能伪装成完全没发生。
    expect(h.tip.value).toContain('已创建')

    await h.submit()
    await flush()
    expect(h.calls.starts, '重试不得重复建单').toBe(1)
    expect(h.calls.saves, '重试应再次保存表单').toBe(2)
    expect(h.calls.switched, '保存成功后应回到审批列表').toBe(1)
    expect(h.calls.success).toContain('流程已发起')
  })

  it('建单本身失败时仍允许重试建单（不过度拦截）', async () => {
    let startAttempts = 0
    const h = run({
      startWork: () => {
        startAttempts += 1
        return startAttempts === 1 ? Promise.reject(new Error('server error')) : Promise.resolve({ data: { id: 'work-2' } })
      },
    })
    await h.submit()
    await flush()
    expect(h.calls.starts).toBe(1)
    expect(h.calls.saves).toBe(0)
    await h.submit()
    await flush()
    expect(h.calls.starts).toBe(2)
    expect(h.calls.saves).toBe(1)
    expect(h.calls.switched, 'tip=' + h.tip.value).toBe(1)
  })

  it('部分失败把已创建实例落盘，重试成功后清除（跨页面幂等）', async () => {
    let saveAttempts = 0
    const h = run({
      saveWorkData: () => {
        saveAttempts += 1
        return saveAttempts === 1 ? Promise.reject(new Error('network timeout')) : Promise.resolve({})
      },
    })
    await h.submit()
    await flush()
    const stored = readPendingWork(h.storage, 'process-1')
    expect(stored, '部分失败必须留下续作记录').not.toBeNull()
    expect(stored?.workId).toBe('work-1')
    expect(stored?.processId).toBe('process-1')
    expect(stored?.title).toBe('差旅报销')
    expect(stored?.values, '已填写表单值必须一并落盘').toEqual({ f1: '出差' })

    await h.submit()
    await flush()
    expect(h.storage.data.has(PENDING_WORK_KEY), '彻底成功后必须清除').toBe(false)
  })

  it('服务端说实例不存在（404）时清除续作记录并允许重新发起', async () => {
    let saveAttempts = 0
    const h = run({
      saveWorkData: () => {
        saveAttempts += 1
        if (saveAttempts === 1) {
          const gone = new Error('请求的资源不存在或已被删除') as Error & { status?: number }
          gone.status = 404
          return Promise.reject(gone)
        }
        return Promise.resolve({})
      },
    })
    await h.submit()
    await flush()
    expect(h.storage.data.has(PENDING_WORK_KEY), '失效实例不得继续占用续作槽').toBe(false)
    expect(h.tip.value).toContain('重新发起')

    await h.submit()
    await flush()
    expect(h.calls.starts, '失效后重试必须重新建单').toBe(2)
    expect(h.calls.switched).toBe(1)
  })

  it('非 404 失败仍复用实例，不因普通网络错误重开新单', async () => {
    let saveAttempts = 0
    const h = run({
      saveWorkData: () => {
        saveAttempts += 1
        if (saveAttempts === 1) {
          const err = new Error('网络连接失败') as Error & { status?: number }
          err.status = 0
          return Promise.reject(err)
        }
        return Promise.resolve({})
      },
    })
    await h.submit()
    await flush()
    await h.submit()
    await flush()
    expect(h.calls.starts).toBe(1)
  })

  it('建单失败不落盘（没有可复用的实例）', async () => {
    const h = run({ startWork: () => Promise.reject(new Error('server error')) })
    await h.submit()
    await flush()
    expect(h.storage.data.has(PENDING_WORK_KEY)).toBe(false)
  })
})
