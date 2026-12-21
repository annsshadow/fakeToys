// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t1006 · 移动端审批动作面对齐：退回（rollback）。
 *
 * oa4rust/mobile 的 vitest 环境是 node（vitest.config.ts:21），工作区未安装 jsdom /
 * happy-dom / @vue/test-utils，本单也不得新增依赖，所以无法像 desktop 那样真挂载
 * 页面组件。这里沿用本包既有约定（process.detailSection.test.ts）：从 process.vue
 * 抽取真实脚本片段，在 vm 沙箱里用真实依赖桩驱动，断言运行时行为而不是源码文本：
 *  - 原因必填：空原因不发请求并提示；
 *  - 成功：调用退出门面（workId + 原因）→ 成功提示 → 关闭详情 → 刷新列表；
 *  - 失败：原样展示服务端错误文案，且 busy 释放；
 *  - 取消：不发请求。
 * 另断言 services 里 rollbackTask 的真实端点/方法/请求体。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  puts: [] as Array<{ path: string; body: unknown; options?: unknown }>,
}))

vi.mock('@/services/http', () => ({
  mapi: {
    get: () => Promise.resolve({ type: 'success', data: null }),
    post: () => Promise.resolve({ type: 'success', data: null }),
    put: (p: string, body: unknown, options?: unknown) => {
      H.puts.push({ path: p, body, options })
      return Promise.resolve({ type: 'success', data: null })
    },
    delete: () => Promise.resolve({ type: 'success', data: null }),
    deleteWithBody: () => Promise.resolve({ type: 'success', data: null }),
  },
}))

import { processApi } from '@/services'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'process.vue'), 'utf8')

let rollbackCode = ''

beforeEach(async () => {
  H.puts.length = 0
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('function actRollback')
  expect(start, 'process.vue 必须有 actRollback').toBeGreaterThan(-1)
  const snippet = body.slice(start)
  const code = (
    await transformWithEsbuild(snippet, 't1006-process.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  rollbackCode = `${code}\nmodule.exports = { actRollback, runRollback }`
})

interface Harness {
  api: Record<string, any>
  calls: {
    rollback: Array<[string, string]>
    success: string[]
    errors: string[]
    closed: number
    reloaded: number
  }
  busy: { value: boolean }
}

function run(opts: {
  confirm: boolean
  content?: string
  rollback?: () => Promise<unknown>
}): Harness {
  const calls = {
    rollback: [] as Array<[string, string]>,
    success: [] as string[],
    errors: [] as string[],
    closed: 0,
    reloaded: 0,
  }
  const busy = { value: false }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    // vm 上下文有自己的 Error；把宿主 Error 注入进去，让 `e instanceof Error`
    // 与真实应用（同 realm）语义一致，避免测试桩造成的假阴性。
    Error,
    busy,
    detailTarget: { value: { row: { work: 'work-1', id: 'task-1' } } },
    workIdOf: (row: Record<string, unknown>) => row.work || row.workId || row.id,
    uni: {
      showModal: (o: Record<string, any>) => {
        o.success?.({ confirm: opts.confirm, content: opts.content })
      },
      showToast: () => {},
    },
    feedback: {
      success: (m: string) => calls.success.push(m),
      error: (m: string) => calls.errors.push(m),
    },
    onceAction: () => true,
    processApi: {
      rollbackTask: (id: string, reason: string) => {
        calls.rollback.push([id, reason])
        return opts.rollback ? opts.rollback() : Promise.resolve({})
      },
    },
    closeDetail: () => {
      calls.closed += 1
    },
    loadFirst: () => {
      calls.reloaded += 1
    },
  }
  vm.createContext(sandbox)
  new vm.Script(rollbackCode).runInContext(sandbox)
  return { api: sandbox.module.exports, calls, busy }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 5; i++) await Promise.resolve()
}

describe('process 退回动作（t1006）', () => {
  it('① 成功：调用门面（workId + 去空白原因）→ 成功提示 → 关闭详情 → 刷新列表', async () => {
    const h = run({ confirm: true, content: '  材料不全  ' })
    h.api.actRollback()
    await flush()
    expect(h.calls.rollback).toEqual([['work-1', '材料不全']])
    expect(h.calls.success).toContain('已退回上一节点')
    expect(h.calls.closed).toBe(1)
    expect(h.calls.reloaded).toBe(1)
    expect(h.busy.value).toBe(false)
  })

  it('② 原因必填：空白原因不发请求并提示', async () => {
    const h = run({ confirm: true, content: '   ' })
    h.api.actRollback()
    await flush()
    expect(h.calls.rollback).toEqual([])
    expect(h.calls.errors).toContain('请填写退回原因')
    expect(h.busy.value).toBe(false)
  })

  it('③ 失败：原样展示服务端错误文案且 busy 释放', async () => {
    const h = run({ confirm: true, content: '材料不全', rollback: () => Promise.reject(new Error('状态机拒绝：当前节点不可退回')) })
    h.api.actRollback()
    await flush()
    expect(h.calls.rollback.length).toBe(1)
    expect(h.calls.errors.join(' ')).toContain('状态机拒绝：当前节点不可退回')
    expect(h.calls.closed).toBe(0)
    expect(h.busy.value).toBe(false)
  })

  it('④ 取消：不发请求、不提示、busy 释放', async () => {
    const h = run({ confirm: false })
    h.api.actRollback()
    await flush()
    expect(h.calls.rollback).toEqual([])
    expect(h.calls.errors).toEqual([])
    expect(h.busy.value).toBe(false)
  })

  it('⑤ services.rollbackTask 命中真实端点：PUT /processplatform/service/processing/work/v2/{id}/rollback {reason}', async () => {
    await processApi.rollbackTask('work-1', '材料不全')
    expect(H.puts.length).toBe(1)
    expect(H.puts[0].path).toBe('/processplatform/service/processing/work/v2/work-1/rollback')
    expect(H.puts[0].body).toEqual({ reason: '材料不全' })
    expect(H.puts[0].options).toEqual({ discardResponse: true })
  })
})
