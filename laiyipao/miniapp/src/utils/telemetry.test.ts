// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * C13 客户端埋点闭环测试。
 *
 * 判据：
 *  - 恰好 10 个白名单事件；
 *  - 唯一网络出口是 api/client.ts 的 request('/events/batch')；
 *  - 隐私白名单：不采 guest_token / Authorization / 设备指纹 / 精确位置；
 *  - 队列容量上限与批量出口上限；
 *  - 上报失败静默丢弃，绝不 reject、绝不阻断战斗。
 */
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import { installUniMock } from '../test/uni-mock'
import { setTokenInternal, clearTokens } from '../api/client'

/** 造一个可用令牌，让 request 真的走到 uni.request（否则未登录时埋点只入队不发请求） */
function loginForTest() {
  setTokenInternal('telemetry-access-token', 'telemetry-refresh-token', new Date(Date.now() + 3600_000).toISOString())
}

const API_PATH = '/events/batch'

let um: ReturnType<typeof installUniMock>

beforeEach(() => {
  um = installUniMock()
  vi.resetModules()
  clearTokens()
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

async function loadTelemetry() {
  return await import('./telemetry')
}

/** 让 request 成功/失败的 uni.request 桩 */
function stubRequest(mode: 'ok' | 'fail' | 'http500') {
  um.mock.request.mockImplementation((opts: any) => {
    if (mode === 'fail') opts.fail({ errMsg: 'offline' })
    else if (mode === 'http500') opts.success({ statusCode: 500, data: {} })
    else opts.success({ statusCode: 202, data: { accepted: 1 } })
  })
}

describe('C13 客户端埋点单一出口与事件白名单', () => {
  it('恰好上报 10 个白名单事件', async () => {
    const t = await loadTelemetry()
    expect(t.telemetryEventNames()).toEqual([
      'app_open',
      'page_view',
      'battle_start',
      'battle_end',
      'battle_abandon',
      'energy_block',
      'shop_view',
      'purchase',
      'signin',
      'error',
    ])
  })

  it('非白名单事件被丢弃，不入队、不发请求', async () => {
    const t = await loadTelemetry()
    stubRequest('ok')
    t.resetTelemetry()
    t.track('super_secret_event' as any, { anything: 'x' })
    expect(t.telemetryQueueSize()).toBe(0)
    await t.flush()
    expect(um.mock.request).not.toHaveBeenCalled()
  })

  it('所有事件都由 request 发往同一个批量端点（单一出口）', async () => {
    const t = await loadTelemetry()
    stubRequest('ok')
    loginForTest()
    t.resetTelemetry()
    t.track('app_open', { session_id: 's1' })
    t.track('page_view', { page: 'stage' })
    await t.flush()
    expect(um.mock.request).toHaveBeenCalledTimes(1)
    const call = um.mock.request.mock.calls[0][0] as any
    expect(call.url).toContain(API_PATH)
    expect(call.method).toBe('POST')
    const body = JSON.parse(JSON.stringify(call.data))
    expect(body.events.map((e: any) => e.event)).toEqual(['app_open', 'page_view'])
  })

  it('源码里只有一处 request 调用（单一出口守卫）', async () => {
    const fs = await import('node:fs')
    const path = await import('node:path')
    const src = fs.readFileSync(path.resolve(process.cwd(), 'src/utils/telemetry.ts'), 'utf8')
    // 只数真正的调用（排除注释行）
    const code = src.split('\n').filter((line) => !line.trimStart().startsWith('*') && !line.trimStart().startsWith('//')).join('\n')
    const count = (code.match(/\brequest\s*\(/g) ?? []).length
    expect(count).toBe(1)
    expect(src).toContain("'/events/batch'")
    // 客户端不自己拼 Authorization —— 那是 api/client.ts 的职责
    expect(src).not.toContain('Authorization')
  })
})

describe('C13 隐私白名单', () => {
  it('凭证键、设备指纹与精确位置一律不进队列', async () => {
    const t = await loadTelemetry()
    t.resetTelemetry()
    t.track('battle_start', {
      level_id: '7',
      guest_token: 'GUEST_SECRET',
      Authorization: 'Bearer SECRET',
      authorization: 'Bearer SECRET',
      device_id: 'fingerprint-123',
      device_fingerprint: 'fp',
      imei: '123456',
      latitude: '31.23',
      longitude: '121.47',
      location: '上海某路1号',
      nickname: '真名',
      token: 'ACCESS_SECRET',
      token_id: 'ACCESS_SECRET',
      seed_prefix: { nested: 1 },
      replay_hash: 'abcdef0123456789',
    } as any)
    const q = t.telemetryEvents()
    expect(q).toHaveLength(1)
    // 隐私检查只针对用户可控数据入口 props：event_id（含 Math.random 后缀）与
    // ts 是系统生成元数据，不携带调用方传入的敏感值。对整段序列化串做子串匹配
    // 会让随机 event_id 偶然命中短禁词（如 'fp'）而假红（见 t555/t561）。
    const serialized = JSON.stringify(q.map((e) => e.props))
    for (const secret of [
      'GUEST_SECRET',
      'Bearer SECRET',
      'fingerprint-123',
      'fp',
      '123456',
      '31.23',
      '121.47',
      '上海某路1号',
      '真名',
      'ACCESS_SECRET',
      'abcdef0123456789',
    ]) {
      expect(serialized).not.toContain(secret)
    }
    // 合法属性保留，且 props 精确只剩白名单键 —— 语义比「敏感词不出现」更强：
    // 任何被误放进 props 的敏感键/值都会让这条精确断言变红。
    expect(q[0].props).toEqual({ level_id: '7' })
  })

  it('未知属性键与超长值被裁剪', async () => {
    const t = await loadTelemetry()
    t.resetTelemetry()
    t.track('signin', { day_index: '3', unknown_key: 'x', page: 'x'.repeat(200) } as any)
    const e = t.telemetryEvents()[0]
    expect(e.props).toEqual({ day_index: '3' })
  })
})

describe('C13 容量上限与失败静默', () => {
  it('队列最多 200 条，超出丢弃最新事件而不是无限增长', async () => {
    const t = await loadTelemetry()
    t.resetTelemetry()
    for (let i = 0; i < 250; i++) t.track('page_view', { page: 'stage' })
    expect(t.telemetryQueueSize()).toBe(200)
  })

  it('一次 flush 最多发 50 条', async () => {
    const t = await loadTelemetry()
    stubRequest('ok')
    loginForTest()
    t.resetTelemetry()
    for (let i = 0; i < 120; i++) t.track('page_view', { page: 'stage' })
    await t.flush()
    expect(um.mock.request).toHaveBeenCalledTimes(1)
    const body = JSON.parse(JSON.stringify((um.mock.request.mock.calls[0][0] as any).data))
    expect(body.events).toHaveLength(50)
    expect(t.telemetryQueueSize()).toBe(70)
  })

  it('网络失败时 flush 不 reject、批量静默丢弃，不影响后续战斗事件', async () => {
    const t = await loadTelemetry()
    stubRequest('fail')
    loginForTest()
    t.resetTelemetry()
    t.track('app_open', { session_id: 's1' })
    await expect(t.flush()).resolves.toBeUndefined()
    expect(t.telemetryQueueSize()).toBe(0)
    // 之后照常可埋点（不阻断游戏）
    t.track('battle_start', { level_id: '1' })
    expect(t.telemetryQueueSize()).toBe(1)
  })

  it('HTTP 5xx 同样静默丢弃，不重试风暴', async () => {
    const t = await loadTelemetry()
    stubRequest('http500')
    loginForTest()
    t.resetTelemetry()
    t.track('app_open', { session_id: 's1' })
    await t.flush()
    expect(um.mock.request).toHaveBeenCalledTimes(1)
    expect(t.telemetryQueueSize()).toBe(0)
  })

  it('未登录（无令牌）时不发请求，事件保留在本地队列', async () => {
    const t = await loadTelemetry()
    t.resetTelemetry()
    t.track('app_open', { session_id: 's1' })
    await t.flush()
    expect(um.mock.request).not.toHaveBeenCalled()
    expect(t.telemetryQueueSize()).toBe(1)
  })
})
