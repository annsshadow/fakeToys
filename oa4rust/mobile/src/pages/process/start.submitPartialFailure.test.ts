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
import { START_IDEMPOTENCY_KEY, clearStartIdempotencyKey, getOrCreateStartIdempotencyKey } from './startIdempotency'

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
  startKeys: Array<string | undefined>
  saves: number
  switched: number
  success: string[]
}

function run(opts: { startWork?: () => Promise<unknown>; saveWorkData?: () => Promise<unknown> } = {}): {
  submit: () => Promise<void>
  calls: Calls
  tip: { value: string }
  selectedProcessId: { value: string }
  createdWorkId: { value: string }
  storage: { data: Map<string, unknown>; getStorageSync: (k: string) => unknown; setStorageSync: (k: string, v: unknown) => void; removeStorageSync: (k: string) => void }
} {
  const calls: Calls = { starts: 0, startKeys: [], saves: 0, switched: 0, success: [] }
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
    formResolved: { value: true },
    formLoading: { value: false },
    formError: { value: '' },
    uploadingKey: { value: '' },
    isGeneralApproval: { value: false },
    approverId: { value: '' },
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
      startWork: (_pid: string, _title: string, idemKey?: string) => {
        calls.starts += 1
        calls.startKeys.push(idemKey)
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
    // t31：抽取片段里的 submit 会调用建单幂等键函数，绑到同一份假 storage。
    getOrCreateStartIdempotencyKey: () => getOrCreateStartIdempotencyKey(storage, 'process-1'),
    clearStartIdempotencyKey: () => clearStartIdempotencyKey(storage, 'process-1'),
    // 抽取片段里的 dropPendingWorkIfOwned 会调用这两个；绑到同一份假 storage。
    readPendingWork: (s: unknown, processId?: string) => readPendingWork(storage, processId),
    dropPendingWork: (processId?: string) => clearPendingWork(storage, processId),
  }
  vm.createContext(sandbox)
  new vm.Script(submitCode).runInContext(sandbox)
  return { submit: sandbox.module.exports.submit, calls, tip, storage, selectedProcessId: sandbox.selectedProcessId, createdWorkId: sandbox.createdWorkId }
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

  it('提交在途时切走：失败仍按本次流程/实例落盘，不写进别的流程的槽', async () => {
    let rejectSave!: (e: Error) => void
    const h = run({
      saveWorkData: () => new Promise((_, reject) => { rejectSave = reject }),
    })
    const task = h.submit()
    await flush()
    // 切到 process-2（UI 已有守护，这里直接改状态验证快照兜底）。
    h.selectedProcessId.value = 'process-2'
    h.createdWorkId.value = ''
    rejectSave(new Error('network timeout'))
    await task
    const stored = readPendingWork(h.storage, 'process-1', Date.now())
    expect(stored?.workId, '自己的实例不能因切走而丢').toBe('work-1')
    expect(readPendingWork(h.storage, 'process-2', Date.now()), '不得写进别的流程').toBeNull()
  })

  it('重试成功只清自己的槽：切到别的流程时不误删它的未完成续作', async () => {
    let resolveSave!: () => void
    const h = run({ saveWorkData: () => new Promise<void>((resolve) => { resolveSave = resolve }) })
    // 用真实时间戳：生产代码的读路径按 Date.now() 判 TTL，写死过去的时间会被当成过期。
    const now = Date.now()
    savePendingWork(h.storage, { workId: 'work-1', processId: 'process-1', processName: '报销', title: '单 A' }, now)
    savePendingWork(h.storage, { workId: 'work-2', processId: 'process-2', processName: '采购', title: '单 B' }, now + 1)
    h.createdWorkId.value = 'work-1'
    const task = h.submit()
    await flush()
    // 在保存请求真正在途时切走：修复前成功分支会用「当前选中」清掉 p2 的槽。
    h.selectedProcessId.value = 'process-2'
    resolveSave()
    await task
    await flush()
    expect(readPendingWork(h.storage, 'process-1', Date.now()), '本次实例已成功应清除').toBeNull()
    expect(readPendingWork(h.storage, 'process-2', Date.now())?.workId, '别的流程的续作不得被误删').toBe('work-2')
  })

  it('建单失败不落盘（没有可复用的实例）', async () => {
    const h = run({ startWork: () => Promise.reject(new Error('server error')) })
    await h.submit()
    await flush()
    expect(h.storage.data.has(PENDING_WORK_KEY)).toBe(false)
  })

  it('t31: 建单响应丢失重试复用同一幂等键，成功后清除', async () => {
    let startAttempts = 0
    const h = run({
      startWork: () => {
        startAttempts += 1
        // 第一次：服务端已建单但响应丢失（客户端拿不到 id）。
        return startAttempts === 1
          ? Promise.reject(new Error('response lost'))
          : Promise.resolve({ data: { id: 'work-k' } })
      },
    })
    await h.submit()
    await flush()
    expect(h.calls.starts).toBe(1)
    const key1 = h.calls.startKeys[0]
    expect(key1, '建单请求必须带幂等键').toBeTruthy()
    expect(h.storage.data.has(START_IDEMPOTENCY_KEY), '键须持久化以供重试复用').toBe(true)

    await h.submit()
    await flush()
    expect(h.calls.starts, '重试仍会请求建单（客户端无法确知上次是否成功）').toBe(2)
    expect(h.calls.startKeys[1], '重试必须复用同一键，服务端才能按 (creator,key) 去重').toBe(key1)
    expect(h.calls.switched, '重试成功后回到列表').toBe(1)
    expect(h.storage.data.has(START_IDEMPOTENCY_KEY), '成功后清除幂等键').toBe(false)
  })
})
