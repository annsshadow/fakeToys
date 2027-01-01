// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t27 · 内容审核动作防重入。
 *
 * 业务缺口：approve()/reject() 先弹确认框，busy 在用户确认之后才置位。确认框打开的
 * 这段时间里再点一次（或键盘再次触发）会叠出第二个弹窗；两个弹窗都确认后会发两次
 * 相同的写请求。复现：内容审核 → 打开详情 → 快速双击「通过」→ 两个确认框 → 两次通过。
 *
 * 修法：进入动作即置 busy（含弹窗阶段），取消/失败在 finally 释放。本测试抽取真实
 * approve() 片段在 vm 驱动，断言运行时请求次数。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'review.vue'), 'utf8')

let approveCode = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('async function approve')
  expect(start, 'review.vue 必须有 approve').toBeGreaterThan(-1)
  const end = body.length
  expect(end, 'approve 之后必须有脚本结尾').toBeGreaterThan(start)
  expect(body.slice(start, end), 'review.vue 必须有 reject').toContain('async function reject')
  const code = (
    await transformWithEsbuild(body.slice(start, end), 't27-review.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  approveCode = `${code}\nmodule.exports = { approve, reject }`
})

interface Harness {
  approve: (row: Record<string, unknown>) => Promise<void>
  reject: (row: Record<string, unknown>) => Promise<void>
  modals: Array<(confirmed: boolean) => void>
  calls: { approve: number; reject: number }
  busy: { value: boolean }
  actionError: { value: string }
}

function run(opts: { approve?: () => Promise<unknown>; reject?: () => Promise<unknown>; reason?: string } = {}): Harness {
  const modals: Array<(confirmed: boolean) => void> = []
  const calls = { approve: 0, reject: 0 }
  const busy = { value: false }
  const actionError = { value: '' }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    Error,
    Promise,
    busy,
    detailToken: { value: 0 },
    selected: { value: { id: 'doc-1' } },
    error: { value: '' },
    actionError,
    rejectReason: { value: opts.reason ?? '材料不全' },
    idOf: (row: Record<string, unknown>) => String(row.id ?? ''),
    titleOf: () => '文档标题',
    closeDetail: () => {},
    load: () => Promise.resolve(),
    uni: {
      showModal: (o: Record<string, any>) => {
        modals.push((confirmed: boolean) => o.success?.({ confirm: confirmed }))
      },
      showToast: () => {},
    },
    contentCenter: {
      approve: () => {
        calls.approve += 1
        return opts.approve ? opts.approve() : Promise.resolve({})
      },
      reject: () => {
        calls.reject += 1
        return opts.reject ? opts.reject() : Promise.resolve({})
      },
    },
  }
  vm.createContext(sandbox)
  new vm.Script(approveCode).runInContext(sandbox)
  return { approve: sandbox.module.exports.approve, reject: sandbox.module.exports.reject, modals, calls, busy, actionError }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('内容审核动作防重入（t27）', () => {
  it('确认框未关闭时再次触发不叠第二个弹窗、只发一次写请求', async () => {
    const h = run()
    const first = h.approve({ id: 'doc-1' })
    const second = h.approve({ id: 'doc-1' })
    await flush()
    expect(h.modals.length, '在途期间不得叠第二个确认框').toBe(1)
    h.modals.forEach((resolve) => resolve(true))
    await Promise.all([first, second])
    await flush()
    expect(h.calls.approve).toBe(1)
    expect(h.busy.value).toBe(false)
  })

  it('取消后释放 busy，允许再次操作', async () => {
    const h = run()
    const first = h.approve({ id: 'doc-1' })
    await flush()
    h.modals[0](false)
    await first
    expect(h.calls.approve).toBe(0)
    expect(h.busy.value).toBe(false)

    const retry = h.approve({ id: 'doc-1' })
    await flush()
    expect(h.modals.length).toBe(2)
    h.modals[1](true)
    await retry
    expect(h.calls.approve).toBe(1)
  })

  it('写失败后释放 busy 并保留服务端原文', async () => {
    const h = run({ approve: () => Promise.reject(new Error('文档已发布，不能重复审核')) })
    const first = h.approve({ id: 'doc-1' })
    await flush()
    h.modals[0](true)
    await first
    expect(h.actionError.value).toContain('文档已发布，不能重复审核')
    expect(h.busy.value).toBe(false)
  })

  it('reject 与 approve 对称：确认框未关闭时再次触发只发一次退回请求', async () => {
    const h = run()
    const first = h.reject({ id: 'doc-1' })
    const second = h.reject({ id: 'doc-1' })
    await flush()
    expect(h.modals.length, '在途期间不得叠第二个确认框').toBe(1)
    h.modals[0](true)
    await Promise.all([first, second])
    await flush()
    expect(h.calls.reject).toBe(1)
    expect(h.busy.value).toBe(false)
  })

  it('reject 意见必填：空白意见不弹确认框也不发请求', async () => {
    const h = run({ reason: '   ' })
    await h.reject({ id: 'doc-1' })
    expect(h.modals.length).toBe(0)
    expect(h.calls.reject).toBe(0)
    expect(h.actionError.value).toBe('退回意见必填')
  })
})
