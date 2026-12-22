// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t14 · 自助假期申请必须有在途守卫。
 *
 * 业务缺口：applyLeave() 只写 leaveBusy 却从不检查它。按钮上的 :disabled 要等 Vue
 * 下一次渲染才生效，连点两下（或回车 + 点击）会在同一 tick 里发两次
 * POST /attendance/assemble/control/selfholidaysimple，生成两条假期申请。
 * 同文件的 doCheck / doCheckFromOut 都有 if (in-flight) return 守卫，此处是唯一漏点。
 *
 * 沿用本包约定：node 环境不挂载 .vue，抽取真实 applyLeave() 片段在 vm 沙箱里驱动。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'attendance.vue'), 'utf8')

let leaveCode = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('async function applyLeave')
  expect(start, 'attendance.vue 必须有 applyLeave').toBeGreaterThan(-1)
  const end = body.indexOf('\nfunction todayRecords', start)
  const snippet = body.slice(start, end >= 0 ? end : undefined)
  const code = (
    await transformWithEsbuild(snippet, 't14-attendance.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  leaveCode = `${code}\nmodule.exports = { applyLeave }`
})

interface Harness {
  applyLeave: () => Promise<void>
  calls: { apply: number; toasts: string[] }
  busy: { value: boolean }
  release: () => void
}

function run(opts: { date?: string; fail?: boolean } = {}): Harness {
  const calls = { apply: 0, toasts: [] as string[] }
  const busy = { value: false }
  let release!: () => void
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    Error,
    leaveDate: { value: opts.date ?? '2026-10-09' },
    leaveReason: { value: '事假' },
    leaveBusy: busy,
    attendanceApi: {
      selfHolidayApply: async () => {
        calls.apply += 1
        await gate
        if (opts.fail) throw new Error('服务端拒绝')
        return { type: 'success' }
      },
    },
    uni: { showToast: (o: { title?: string }) => calls.toasts.push(String(o.title ?? '')) },
  }
  vm.createContext(sandbox)
  new vm.Script(leaveCode).runInContext(sandbox)
  return { applyLeave: sandbox.module.exports.applyLeave, calls, busy, release }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('自助假期申请在途守卫（t14）', () => {
  it('连点两次只发一次请求', async () => {
    const h = run()
    const first = h.applyLeave()
    const second = h.applyLeave()
    await flush()
    expect(h.calls.apply, '在途期间第二次点击必须被守卫拦下').toBe(1)
    h.release()
    await Promise.all([first, second])
    expect(h.busy.value, '结束后必须释放 busy').toBe(false)
  })

  it('失败后释放 busy，允许再次提交', async () => {
    const h = run({ fail: true })
    const first = h.applyLeave()
    h.release()
    await first
    expect(h.busy.value).toBe(false)
    expect(h.calls.toasts.join(' ')).toContain('服务端拒绝')
  })

  it('未选日期不发请求', async () => {
    const h = run({ date: '' })
    await h.applyLeave()
    expect(h.calls.apply).toBe(0)
    expect(h.calls.toasts).toContain('请选择假期日期')
    expect(h.busy.value).toBe(false)
  })
})
