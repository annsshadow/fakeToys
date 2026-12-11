// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t9 契约：团队页写路由（加人 / 移人 / 转移负责人）。
 * 源码级函数体真执行（new AsyncFn），钉二次确认、403 锁定、真实错误文案、成功后刷新服务器态；
 * 同时钉 services/index.ts 的三个端点形状与 team.vue 的按钮禁用绑定。不引入新依赖。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const pageSrc = readFileSync(resolve(import.meta.dirname, './team.vue'), 'utf8')
const servicesSrc = readFileSync(resolve(import.meta.dirname, '../../services/index.ts'), 'utf8')

function bodyOf(source: string, signature: string): string {
  const start = source.indexOf(signature)
  if (start < 0) throw new Error('missing signature: ' + signature)
  const open = source.indexOf('{', start)
  let depth = 0
  for (let i = open; i < source.length; i++) {
    if (source[i] === '{') depth++
    else if (source[i] === '}') {
      depth--
      if (depth === 0) return source.slice(open + 1, i)
    }
  }
  throw new Error('unbalanced braces: ' + signature)
}

const strip = (s: string): string => s.replace(/:\s*any\b/g, '')

const AsyncFn = Object.getPrototypeOf(async () => {}).constructor
const Fn = Object.getPrototypeOf(() => {}).constructor

type Failure = { message: string; forbidden: boolean }
const failureFn = new Fn('e', strip(bodyOf(pageSrc, 'function teamWriteFailure('))) as (e: unknown) => Failure
const writeFn = new AsyncFn(
  'busy',
  'writeError',
  'forbidden',
  'confirmWrite',
  'teamWriteFailure',
  'uni',
  'load',
  'action',
  'successText',
  strip(bodyOf(pageSrc, 'async function runTeamWrite(')),
)

interface HarnessOptions {
  confirm?: boolean
  reject?: unknown
  resp?: unknown
  busy?: boolean
}

function harness(opts: HarnessOptions = {}) {
  const busy = { value: opts.busy === true }
  const writeError = { value: '' }
  const forbidden = { value: false }
  const toasts: Array<{ title: string; icon?: string }> = []
  const uni = {
    showToast: (o: { title: string; icon?: string }): void => {
      toasts.push(o)
    },
  }
  const confirmWrite = async (): Promise<boolean> => opts.confirm !== false
  let writes = 0
  let loads = 0
  const action = async (): Promise<unknown> => {
    writes++
    if ('reject' in opts) throw opts.reject
    return opts.resp ?? { data: { added: 1 } }
  }
  const successText = (resp: { data?: { added?: number } }): string => '成功:' + String(resp?.data?.added ?? 0)
  const load = async (): Promise<void> => {
    loads++
  }
  return {
    busy,
    writeError,
    forbidden,
    toasts,
    writes: (): number => writes,
    loads: (): number => loads,
    invoke: (): Promise<boolean> =>
      writeFn(busy, writeError, forbidden, confirmWrite, failureFn, uni, load, action, successText),
  }
}

describe('team.vue 团队写出口（t9）', () => {
  it('成功：调用后端一次、toast 成功、刷新服务器列表、busy 复位', async () => {
    const h = harness()
    await expect(h.invoke()).resolves.toBe(true)
    expect(h.writes()).toBe(1)
    expect(h.loads()).toBe(1)
    expect(h.toasts.map((t) => t.title)).toContain('成功:1')
    expect(h.busy.value).toBe(false)
    expect(h.writeError.value).toBe('')
  })

  it('403：锁定维护入口并保留权限文案，不刷新列表', async () => {
    const err = Object.assign(new Error('没有权限执行该操作'), { status: 403 })
    const h = harness({ reject: err })
    await expect(h.invoke()).resolves.toBe(false)
    expect(h.forbidden.value).toBe(true)
    expect(h.writeError.value).toBe('没有权限执行该操作')
    expect(h.loads()).toBe(0)
    expect(h.busy.value).toBe(false)
  })

  it('业务 400：展示后端真实原因且不误锁入口', async () => {
    const err = Object.assign(new Error('newLeaderId must be a member of the team'), { status: 400 })
    const h = harness({ reject: err })
    await expect(h.invoke()).resolves.toBe(false)
    expect(h.forbidden.value).toBe(false)
    expect(h.writeError.value).toBe('newLeaderId must be a member of the team')
    expect(h.loads()).toBe(0)
  })

  it('取消二次确认：零写、零刷新、busy 复位', async () => {
    const h = harness({ confirm: false })
    await expect(h.invoke()).resolves.toBe(false)
    expect(h.writes()).toBe(0)
    expect(h.loads()).toBe(0)
    expect(h.busy.value).toBe(false)
  })

  it('busy 重入守卫：进行中再次触发不写', async () => {
    const h = harness({ busy: true })
    await expect(h.invoke()).resolves.toBe(false)
    expect(h.writes()).toBe(0)
  })
})

describe('teamWriteFailure 错误分类', () => {
  it('status 403 → 锁定', () => {
    expect(failureFn({ status: 403 })).toEqual({ message: '操作失败，请稍后重试', forbidden: true })
  })
  it('仅权限文案（无 status）→ 锁定', () => {
    expect(failureFn(new Error('没有权限执行该操作'))).toEqual({
      message: '没有权限执行该操作',
      forbidden: true,
    })
  })
  it('普通业务错误 → 原文透传不锁定', () => {
    expect(failureFn(new Error('team not found'))).toEqual({ message: 'team not found', forbidden: false })
  })
  it('非 Error → 通用兜底', () => {
    expect(failureFn(undefined)).toEqual({ message: '操作失败，请稍后重试', forbidden: false })
  })
})

describe('团队写端点与页面绑定', () => {
  it('服务层三个写端点与后端 u2_router 同形', () => {
    expect(servicesSrc).toContain("mapi.post<TeamWriteResult>('/org/team/members'")
    expect(servicesSrc).toContain("mapi.deleteWithBody<TeamWriteResult>('/org/team/members'")
    expect(servicesSrc).toContain("mapi.put<TeamWriteResult>('/org/team/leader'")
    for (const m of ['teamAddMembers:', 'teamRemoveMembers:', 'teamSetLeader:']) expect(servicesSrc).toContain(m)
  })

  it('页面接三个写方法，成功后重新拉取服务器态', () => {
    for (const m of ['orgApi.teamAddMembers', 'orgApi.teamRemoveMembers', 'orgApi.teamSetLeader']) {
      expect(pageSrc).toContain(m)
    }
    expect(pageSrc).toContain('await load()')
  })

  it('二次确认先于写请求', () => {
    const body = bodyOf(pageSrc, 'async function runTeamWrite(')
    const confirm = body.indexOf('await confirmWrite(')
    expect(confirm).toBeGreaterThan(-1)
    expect(confirm).toBeLessThan(body.indexOf('await action()'))
  })

  it('403 有可读原因且写按钮绑定 disabled', () => {
    expect(pageSrc).toContain('团队维护入口已锁定')
    expect(pageSrc).toMatch(/:disabled="!canWrite/)
    expect(pageSrc).toContain('forbidden.value = true')
  })

  it('保留通讯录端点不参与本页面的既有说明与 ai-* 视觉锚点', () => {
    expect(pageSrc).toContain('personByUnitDirect')
    expect(pageSrc).toMatch(/class="[^"]*\bai-[a-z-]+\b[^"]*"/)
  })
})
