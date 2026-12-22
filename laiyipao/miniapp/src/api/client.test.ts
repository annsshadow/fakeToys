// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * API 客户端单元测试（node 环境，mock 全局 uni）。
 *
 * 覆盖目标：
 *  - uni.request 的成功 / HTTP 错误 / 网络失败 / 401 刷新重试全部分支
 *  - refresh token 的单飞（single-flight）：并发 401 只发一次刷新请求
 *    （不做单飞会把刚换来的新令牌 clearTokens 掉，静默登出 —— 必须锁死）
 *  - token 注入与 auth:false 的差异
 *  - 本地存储封装 get/set/del 的容错分支
 *  - 每个导出函数的 URL / method / body 拼装（与 Go 侧路由逐字对应）
 */
import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest'
import {
  request,
  onAuthFailure,
  ApiError,
  getToken,
  hasUsableToken,
  getGuestToken,
  setGuestToken,
  setTokenInternal,
  clearTokens,
  guestLogin,
  fetchWallet,
  fetchConfigIfVersion,
  fetchMe,
  fetchLoadout,
  saveLoadout,
  upgradeSkill,
  startBattle,
  settleBattle,
  getReplay,
  verifyReplay,
  fetchMastery,
  allocateMastery,
  resetMastery,
  fetchTasks,
  claimTask,
  signIn,
  fetchShop,
  buyItem,
  washGem,
  synthesizeSkills,
  redeem,
  fetchShareCard,
  fetchLeaderboard,
  fetchDefenses,
  saveDefense,
  challengeDefense,
  diagnose,
  BASE_URL,
} from './client'
import { installUniMock } from '../test/uni-mock'

/** 预排好的 uni.request 响应队列：按调用顺序弹出并同步回调 success/fail */
function queueResponses(
  resps: Array<{ statusCode?: number; data?: unknown; errMsg?: string; header?: Record<string, unknown> }>,
) {
  um.mock.request.mockImplementation((opts: any) => {
    const r = resps.shift()
    expect(r, 'uni.request 调用次数超出队列长度').toBeTruthy()
    if (r!.errMsg !== undefined) opts.fail({ errMsg: r!.errMsg })
    else opts.success({ statusCode: r!.statusCode, data: r!.data, header: r!.header ?? {} })
  })
}

/** 取第 n 次请求的参数 */
function callOf(n: number): any {
  return um.mock.request.mock.calls[n][0]
}

let um: ReturnType<typeof installUniMock>

beforeEach(() => {
  um = installUniMock()
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('本地存储封装（uni storage 容错）', () => {
  it('token 读写与清除', () => {
    expect(getToken()).toBe('')
    setTokenInternal('acc-1', 'ref-1')
    expect(getToken()).toBe('acc-1')
    clearTokens()
    expect(getToken()).toBe('')
  })

  it('游客令牌读写', () => {
    expect(getGuestToken()).toBe('')
    setGuestToken('guest-1')
    expect(getGuestToken()).toBe('guest-1')
  })

  it('getStorageSync 抛异常时返回默认值（存储 API 不可用不炸）', () => {
    um.mock.getStorageSync.mockImplementation(() => {
      throw new Error('storage unavailable')
    })
    expect(getToken()).toBe('')
    expect(getGuestToken()).toBe('')
  })

  it('getStorageSync 返回非字符串（数字）时按缺失处理', () => {
    um.mock.getStorageSync.mockImplementation(() => 42 as unknown as string)
    expect(getToken()).toBe('')
  })

  it('setStorageSync 抛异常时静默退化（写失败不抛出）', () => {
    um.mock.setStorageSync.mockImplementation(() => {
      throw new Error('write failed')
    })
    expect(() => setGuestToken('g')).not.toThrow()
  })

  it('removeStorageSync 抛异常时 clearTokens 不抛出', () => {
    setTokenInternal('a', 'b')
    um.mock.removeStorageSync.mockImplementation(() => {
      throw new Error('remove failed')
    })
    expect(() => clearTokens()).not.toThrow()
  })
})

describe('鉴权失败信号（onAuthFailure）', () => {
  it('刷新也失败的 401 → 通知订阅者一次；刷新成功的 401 → 不通知', async () => {
    const onFailure = vi.fn()
    const unsub = onAuthFailure(onFailure)
    try {
      // 刷新失败路径：无 refresh token → 直接 unauthorized + 信号
      setTokenInternal('expired', '')
      queueResponses([{ statusCode: 401, data: {} }])
      const err = (await request('/me').catch((e) => e)) as ApiError
      expect(err.code).toBe('unauthorized')
      expect(onFailure).toHaveBeenCalledTimes(1)

      // 刷新成功路径：换到新令牌重试 200 —— 会话恢复，不该报失败
      setTokenInternal('expired', 'refresh-1')
      queueResponses([
        { statusCode: 401, data: {} },
        { statusCode: 200, data: { access_token: 'new-acc', refresh_token: 'r' } },
        { statusCode: 200, data: { ok: true } },
      ])
      await expect(request('/me')).resolves.toEqual({ ok: true })
      expect(onFailure).toHaveBeenCalledTimes(1) // 没有新增
    } finally {
      unsub()
    }
  })

  it('取消订阅后不再收到通知', async () => {
    const onFailure = vi.fn()
    const unsub = onAuthFailure(onFailure)
    setTokenInternal('expired', '')
    queueResponses([{ statusCode: 401, data: {} }])
    await request('/me').catch(() => {})
    expect(onFailure).toHaveBeenCalledTimes(1)

    unsub()
    setTokenInternal('expired', '')
    queueResponses([{ statusCode: 401, data: {} }])
    await request('/me').catch(() => {})
    expect(onFailure).toHaveBeenCalledTimes(1) // 仍是 1
  })

  it('auth:false 的 401 不触发信号（登录接口的失败是调用方的事）', async () => {
    const onFailure = vi.fn()
    const unsub = onAuthFailure(onFailure)
    try {
      queueResponses([{ statusCode: 401, data: { error: { code: 'bad_token' } } }])
      await request('/public', { auth: false }).catch(() => {})
      expect(onFailure).not.toHaveBeenCalled()
    } finally {
      unsub()
    }
  })
})

describe('request：基础分支', () => {
  it('2xx 直接 resolve 响应体；默认 GET、带 Content-Type、超时 20s', async () => {
    queueResponses([{ statusCode: 200, data: { hello: 1 } }])
    const p = request<{ hello: number }>('/ping')
    await expect(p).resolves.toEqual({ hello: 1 })

    const c = callOf(0)
    expect(c.url).toBe(`${BASE_URL}/ping`)
    expect(c.method).toBe('GET')
    expect(c.timeout).toBe(20000)
    expect(c.header['Content-Type']).toBe('application/json')
  })

  it('res.data 为 null 时按空对象收敛（?? 分支）', async () => {
    queueResponses([{ statusCode: 204, data: null }])
    await expect(request('/ping')).resolves.toEqual({})
  })

  it('有 token 时注入 Authorization；无 token 时不注入', async () => {
    setTokenInternal('acc-1', 'ref-1')
    queueResponses([{ statusCode: 200, data: {} }, { statusCode: 200, data: {} }])
    await request('/a')
    clearTokens()
    await request('/b')

    expect(callOf(0).header.Authorization).toBe('Bearer acc-1')
    expect(callOf(1).header.Authorization).toBeUndefined()
  })

  it('auth:false 不注入 Authorization（登录接口本身不能带过期令牌）', async () => {
    setTokenInternal('acc-1', 'ref-1')
    queueResponses([{ statusCode: 200, data: {} }])
    await request('/public', { auth: false })
    expect(callOf(0).header.Authorization).toBeUndefined()
  })

  it('非 2xx 非 401：拒绝 ApiError，优先用服务端 error.code/message', async () => {
    queueResponses([
      { statusCode: 422, data: { error: { code: 'energy_not_enough', message: '体力不足' } } },
    ])
    const err = (await request('/battle/token', { method: 'POST' }).catch((e) => e)) as ApiError
    expect(err).toBeInstanceOf(ApiError)
    expect(err.status).toBe(422)
    expect(err.code).toBe('energy_not_enough')
    expect(err.message).toBe('体力不足')
    expect(err.name).toBe('ApiError')
  })

  it('非 2xx 且响应体没有 error 字段：回退 http_error / HTTP {status}', async () => {
    queueResponses([{ statusCode: 500, data: { foo: 'bar' } }])
    const err = (await request('/x').catch((e) => e)) as ApiError
    expect(err.status).toBe(500)
    expect(err.code).toBe('http_error')
    expect(err.message).toBe('请求失败 HTTP 500')
  })

  // ===== t508：429 Retry-After 响应头 → ApiError.retryAfterSec（note 048）=====
  describe('429 Retry-After 响应头（t508）', () => {
    it('数字秒：Retry-After: 15 → retryAfterSec=15，且不改变 status/code/message 判定', async () => {
      queueResponses([
        {
          statusCode: 429,
          data: { error: { code: 'rate_limited', message: '请求过于频繁' } },
          header: { 'Retry-After': '15' },
        },
      ])
      const err = (await request('/x').catch((e) => e)) as ApiError
      expect(err.status).toBe(429)
      expect(err.code).toBe('rate_limited')
      expect(err.message).toBe('请求过于频繁')
      expect((err as any).retryAfterSec, '应把服务端 Retry-After 秒数带到错误对象').toBe(15)
    })

    it('小写键 retry-after 同样解析（uni-app 两端 header 键大小写不一致）', async () => {
      queueResponses([
        { statusCode: 429, data: { error: { code: 'rate_limited' } }, header: { 'retry-after': '7' } },
      ])
      const err = (await request('/x').catch((e) => e)) as ApiError
      expect((err as any).retryAfterSec).toBe(7)
    })

    it('HTTP-date 格式：按与当前时刻的差值折算成剩余秒数', async () => {
      const target = new Date(Date.now() + 25_000)
      queueResponses([
        {
          statusCode: 429,
          data: { error: { code: 'rate_limited' } },
          header: { 'Retry-After': target.toUTCString() },
        },
      ])
      const err = (await request('/x').catch((e) => e)) as ApiError
      const sec = (err as any).retryAfterSec
      expect(sec, 'HTTP-date 应折算为剩余秒数（约 25s）').toBeGreaterThanOrEqual(24)
      expect(sec, 'HTTP-date 不应超过给定值').toBeLessThanOrEqual(25)
    })

    it('缺失 / 非法 Retry-After：retryAfterSec 保持 undefined（由 battle 层回退默认）', async () => {
      queueResponses([{ statusCode: 429, data: { error: { code: 'rate_limited' } } }])
      const e1 = (await request('/x').catch((e) => e)) as ApiError
      expect((e1 as any).retryAfterSec).toBeUndefined()

      queueResponses([
        {
          statusCode: 429,
          data: { error: { code: 'rate_limited' } },
          header: { 'Retry-After': 'garbage' },
        },
      ])
      const e2 = (await request('/x').catch((e) => e)) as ApiError
      expect((e2 as any).retryAfterSec, '非法值不应被当成秒数').toBeUndefined()
    })
  })

  it('网络失败（fail 回调）：ApiError(0, network_error)', async () => {
    queueResponses([{ errMsg: 'request:fail timeout' }])
    const err = (await request('/x').catch((e) => e)) as ApiError
    expect(err.status).toBe(0)
    expect(err.code).toBe('network_error')
    expect(err.message).toBe('无法连接服务器：request:fail timeout')
  })

  it('body 透传给 uni.request 的 data', async () => {
    queueResponses([{ statusCode: 200, data: {} }])
    await request('/x', { method: 'POST', body: { level_id: 3 } })
    expect(callOf(0).data).toEqual({ level_id: 3 })
  })
})

describe('request：401 刷新与重试', () => {
  // ---- 第 150 轮：expires_at 的主动续期 ----
  //
  // 此前 expires_at 下发了却从没人读，令牌到期只能等 401 才发现 ——
  // 于是「息屏很久后回来看一眼」必然浪费一次往返。
  describe('expires_at 主动续期', () => {
    /** 距今 n 毫秒后的 RFC3339。 */
    function inMs(n: number): string {
      return new Date(Date.now() + n).toISOString()
    }

    it('已知快过期 → 发请求前先刷新，主请求不再吃 401', async () => {
      setTokenInternal('old', 'refresh-1', inMs(5_000))
      queueResponses([
        {
          statusCode: 200,
          data: { access_token: 'fresh-acc', refresh_token: 'fresh-ref', expires_at: inMs(3_600_000) },
        }, // /auth/refresh
        { statusCode: 200, data: { ok: true } }, // 主请求，一次成功
      ])
      await expect(request('/me')).resolves.toEqual({ ok: true })

      // 关键断言：**第一个**发出去的就是刷新，不是业务请求
      expect(callOf(0).url).toBe(`${BASE_URL}/auth/refresh`)
      expect(callOf(1).url).toBe(`${BASE_URL}/me`)
      expect(callOf(1).header.Authorization).toBe('Bearer fresh-acc')
      expect(callOf(1).data).toBeUndefined()
    })

    it('过期时间还早 → 不刷新，直接发主请求（不白花一次 refresh）', async () => {
      setTokenInternal('good', 'refresh-1', inMs(3_600_000))
      queueResponses([{ statusCode: 200, data: { ok: true } }])
      await expect(request('/me')).resolves.toEqual({ ok: true })
      expect(callOf(0).url).toBe(`${BASE_URL}/me`)
      expect(callOf(0).header.Authorization).toBe('Bearer good')
    })

    it('没有过期信息（旧版本登录）→ 保持旧行为，等 401 再说', async () => {
      setTokenInternal('old', 'refresh-1') // 不带 expires_at
      queueResponses([{ statusCode: 200, data: { ok: true } }])
      await expect(request('/me')).resolves.toEqual({ ok: true })
      expect(callOf(0).url).toBe(`${BASE_URL}/me`)
    })

    it('expires_at 解析不了 → 不猜，照旧走 401 兜底（不因脏数据拒绝登录）', async () => {
      setTokenInternal('old', 'refresh-1', 'not-a-timestamp')
      queueResponses([{ statusCode: 200, data: { ok: true } }])
      await expect(request('/me')).resolves.toEqual({ ok: true })
      expect(callOf(0).url).toBe(`${BASE_URL}/me`)
    })

    it('主动刷新失败 → 不阻断，仍发主请求并由既有 401 兜底处理', async () => {
      setTokenInternal('old', 'refresh-1', inMs(1_000))
      queueResponses([
        { errMsg: 'request:fail abort' }, // 刷新直接网络失败
        { statusCode: 200, data: { ok: true } }, // 主请求（此时令牌已被清掉）
      ])
      await expect(request('/me')).resolves.toEqual({ ok: true })
      expect(callOf(1).url).toBe(`${BASE_URL}/me`)
      // 刷新失败 → 令牌被清 → 主请求不带 Authorization
      expect(callOf(1).header.Authorization).toBeUndefined()
    })

    it('免鉴权请求不触发主动续期（/config 热路径不该被令牌状态拖累）', async () => {
      setTokenInternal('old', 'refresh-1', inMs(1_000))
      queueResponses([{ statusCode: 200, data: { ok: true } }])
      await expect(request('/config', { auth: false })).resolves.toEqual({ ok: true })
      expect(callOf(0).url).toBe(`${BASE_URL}/config`)
      expect(callOf(0).header.Authorization).toBeUndefined()
    })

    it('clearTokens 后过期信息一并清掉（不留脏状态）', async () => {
      setTokenInternal('old', 'refresh-1', inMs(1_000))
      clearTokens()
      queueResponses([{ statusCode: 200, data: { ok: true } }])
      await expect(request('/me')).resolves.toEqual({ ok: true })
      expect(callOf(0).url).toBe(`${BASE_URL}/me`)
      expect(callOf(0).header.Authorization).toBeUndefined()
    })
  })

  it('401 → 刷新成功 → 用新令牌重试成功', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([
      { statusCode: 401, data: {} }, // 原请求
      {
        statusCode: 200,
        data: { access_token: 'new-acc', refresh_token: 'new-ref' },
      }, // /auth/refresh
      { statusCode: 200, data: { ok: true } }, // 重试
    ])
    await expect(request('/me')).resolves.toEqual({ ok: true })

    // 刷新请求的拼装
    const refresh = callOf(1)
    expect(refresh.url).toBe(`${BASE_URL}/auth/refresh`)
    expect(refresh.method).toBe('POST')
    expect(refresh.data).toEqual({ refresh_token: 'refresh-1' })

    // 重试带的是**新** access token；存储里也换成新令牌对
    expect(callOf(2).header.Authorization).toBe('Bearer new-acc')
    expect(getToken()).toBe('new-acc')
  })

  it('刷新成功但重试仍非 2xx：拒绝重试响应的 ApiError', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([
      { statusCode: 401, data: {} },
      { statusCode: 200, data: { access_token: 'new-acc', refresh_token: 'r' } },
      { statusCode: 403, data: { error: { code: 'forbidden', message: '禁止访问' } } },
    ])
    const err = (await request('/me').catch((e) => e)) as ApiError
    expect(err.status).toBe(403)
    expect(err.code).toBe('forbidden')
    expect(err.message).toBe('禁止访问')
  })

  it('刷新成功但重试网络失败：拒绝 network_error', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([
      { statusCode: 401, data: {} },
      { statusCode: 200, data: { access_token: 'new-acc', refresh_token: 'r' } },
      { errMsg: 'request:fail abort' },
    ])
    const err = (await request('/me').catch((e) => e)) as ApiError
    expect(err.status).toBe(0)
    expect(err.code).toBe('network_error')
    // 与首请求(487)、配置请求(784)同口径：弱网文案必须归一化，
    // 不能把 'request:fail abort' 这类技术串直接透给玩家。
    expect(err.message).toBe('无法连接服务器：request:fail abort')
  })

  it('重试时新 access token 缺失 → 重试头不带 Authorization（if (t) 假分支）', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([
      { statusCode: 401, data: {} },
      { statusCode: 200, data: { refresh_token: 'r' } }, // 没有 access_token
      { statusCode: 200, data: {} },
    ])
    await expect(request('/me')).resolves.toEqual({})
    expect(callOf(2).header.Authorization).toBeUndefined()
  })

  it('重试路径：data 为 null 且响应无 error 字段 → 回退 http_error / HTTP {status}', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([
      { statusCode: 401, data: {} },
      { statusCode: 200, data: { access_token: 'new-acc', refresh_token: 'r' } },
      { statusCode: 502, data: null },
    ])
    const err = (await request('/me').catch((e) => e)) as ApiError
    expect(err.status).toBe(502)
    expect(err.code).toBe('http_error')
    expect(err.message).toBe('HTTP 502')
  })

  it('无 refresh token：清空令牌并拒绝 401 unauthorized（让上层重新登录）', async () => {
    setTokenInternal('expired', '')
    queueResponses([{ statusCode: 401, data: {} }])
    const err = (await request('/me').catch((e) => e)) as ApiError
    expect(err.status).toBe(401)
    expect(err.code).toBe('unauthorized')
    expect(err.message).toBe('登录已过期，请重新进入')
    expect(getToken()).toBe('')
  })

  it('刷新接口返回非 2xx：同样清空令牌并拒绝 401 unauthorized', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([
      { statusCode: 401, data: {} },
      { statusCode: 400, data: { error: { code: 'bad_refresh' } } },
    ])
    const err = (await request('/me').catch((e) => e)) as ApiError
    expect(err.code).toBe('unauthorized')
    expect(getToken()).toBe('')
  })

  it('刷新请求网络失败：同样走 unauthorized', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([{ statusCode: 401, data: {} }, { errMsg: 'request:fail net' }])
    const err = (await request('/me').catch((e) => e)) as ApiError
    expect(err.code).toBe('unauthorized')
  })

  it('401 但 auth:false：不走刷新，直接按普通错误拒绝', async () => {
    queueResponses([{ statusCode: 401, data: { error: { code: 'bad_token', message: '令牌无效' } } }])
    const err = (await request('/public', { auth: false }).catch((e) => e)) as ApiError
    expect(err.status).toBe(401)
    expect(err.code).toBe('bad_token')
    // 只有一次请求：没有刷新、没有重试
    expect(um.mock.request).toHaveBeenCalledTimes(1)
  })

  it('并发 401 单飞：N 个请求只发一次刷新（防止新令牌被误 clearTokens）', async () => {
    setTokenInternal('expired', 'refresh-1')
    // 注意时序：请求1 的 401 会**同步**发起刷新（doRefresh 的 Promise executor
    // 同步执行），所以刷新请求排在请求2 的 401 之前。
    queueResponses([
      { statusCode: 401, data: {} }, // 请求1
      { statusCode: 200, data: { access_token: 'new-acc', refresh_token: 'new-ref' } }, // 刷新（仅一次）
      { statusCode: 401, data: {} }, // 请求2（与1并发，命中同一个 in-flight 刷新）
      { statusCode: 200, data: { which: 1 } }, // 重试1
      { statusCode: 200, data: { which: 2 } }, // 重试2
    ])
    const [r1, r2] = await Promise.all([request('/wallet'), request('/me')])
    expect(r1).toEqual({ which: 1 })
    expect(r2).toEqual({ which: 2 })
    expect(um.mock.request).toHaveBeenCalledTimes(5)
    expect(callOf(1).url).toBe(`${BASE_URL}/auth/refresh`)
    // 两次重试都用新令牌
    expect(callOf(3).header.Authorization).toBe('Bearer new-acc')
    expect(callOf(4).header.Authorization).toBe('Bearer new-acc')
  })
})

/**
 * 刷新回写 expires_at：TokenPair 契约一致性。
 *
 * 服务端 /auth/refresh 与登录共用 service.TokenPair（json:"expires_at"），
 * routes.go refresh 直接 c.JSON(tp)，所以刷新响应里的 expires_at 是
 * **本次新签发 access token 的过期时刻**。登录路径把它交给 setTokenInternal
 * 落盘；刷新却只写 token/refresh —— 旧的（已快到期的）expiry 留着，
 * 于是下一次请求 tokenExpiringSoon() 又判「快过期」→ 再刷一次，
 * 形成每次请求都刷新的风暴（还可能撞上 /auth/refresh 的 500ms 限流）。
 */
describe('刷新回写 expires_at（TokenPair 契约一致性）', () => {
  function inMs(n: number): string {
    return new Date(Date.now() + n).toISOString()
  }

  it('主动刷新后下次请求直连业务接口，不再重复刷新', async () => {
    const freshExpiry = inMs(3_600_000)
    setTokenInternal('old', 'refresh-1', inMs(5_000))
    queueResponses([
      {
        statusCode: 200,
        data: {
          access_token: 'fresh-acc',
          refresh_token: 'fresh-ref',
          expires_at: freshExpiry,
        },
      },
      { statusCode: 200, data: { ok: true } },
    ])
    await expect(request('/me')).resolves.toEqual({ ok: true })
    expect(callOf(0).url).toBe(`${BASE_URL}/auth/refresh`)

    // 新令牌还有 1 小时有效：下一次请求直连业务接口，不该再发刷新。
    // 队列里只放一个响应 —— 若代码又去刷新，多出来的 uni.request 会拿到
    // undefined 响应而断言失败（queueResponses 对越界调用直接报错）。
    expect(um.storage.get('lyp_token_exp')).toBe(freshExpiry)
    queueResponses([{ statusCode: 200, data: { ok: true } }])
    await expect(request('/wallet')).resolves.toEqual({ ok: true })
    expect(callOf(2).url).toBe(`${BASE_URL}/wallet`)
    expect(um.mock.request).toHaveBeenCalledTimes(3)
  })

  it('401 刷新后落盘服务端下发的 expires_at（hasUsableToken 不再误判）', async () => {
    const freshExpiry = inMs(3_600_000)
    setTokenInternal('expired', 'refresh-1') // 无过期信息 → 走 401 兜底刷新
    queueResponses([
      { statusCode: 401, data: {} },
      {
        statusCode: 200,
        data: {
          access_token: 'new-acc',
          refresh_token: 'new-ref',
          expires_at: freshExpiry,
        },
      },
      { statusCode: 200, data: { ok: true } },
    ])
    await expect(request('/me')).resolves.toEqual({ ok: true })

    expect(um.storage.get('lyp_token_exp')).toBe(freshExpiry)
    expect(hasUsableToken()).toBe(true)
  })
})

/**
 * 购买幂等键（R135 客户端侧）。
 *
 * 服务端已支持可选的 `Idempotency-Key`：同 key + 同商品 24h 内只执行一次。
 * 客户端不发的后果是「同一请求重发 → 双扣」；客户端发的姿势错了（重试重新生成）
 * 后果一样。所以这里钉住的不是「有没有这个头」，而是**重试复用同一枚**。
 */
describe('购买幂等键', () => {
  const KEY_PATTERN = /^[A-Za-z0-9_\-.:]{8,128}$/

  it('buyItem 首请求带 Idempotency-Key，且符合服务端白名单', async () => {
    queueResponses([{ statusCode: 200, data: { granted: {} } }])
    await buyItem(5)

    const key = callOf(0).header['Idempotency-Key']
    expect(typeof key).toBe('string')
    expect(key).toMatch(KEY_PATTERN)
  })

  it('401 刷新后的重试复用首请求的 key（重新生成 = 第二笔扣款）', async () => {
    setTokenInternal('expired', 'refresh-1')
    queueResponses([
      { statusCode: 401, data: {} }, // 首请求
      { statusCode: 200, data: { access_token: 'new-acc', refresh_token: 'new-ref' } }, // 刷新
      { statusCode: 200, data: { granted: {} } }, // 重试
    ])
    await buyItem(5)

    const first = callOf(0).header['Idempotency-Key']
    const retry = callOf(2).header['Idempotency-Key']
    expect(first).toMatch(KEY_PATTERN)
    expect(retry).toBe(first)
  })

  it('两次独立的 buyItem 生成不同的 key（真点两次就是两笔成交）', async () => {
    queueResponses([{ statusCode: 200, data: {} }, { statusCode: 200, data: {} }])
    await buyItem(5)
    await buyItem(5)

    expect(callOf(0).header['Idempotency-Key']).toMatch(KEY_PATTERN)
    expect(callOf(1).header['Idempotency-Key']).toMatch(KEY_PATTERN)
    expect(callOf(1).header['Idempotency-Key']).not.toBe(callOf(0).header['Idempotency-Key'])
  })

  it('未声明 idempotencyKey 的请求不带该头（其它写端点保持现状）', async () => {
    queueResponses([{ statusCode: 200, data: {} }])
    await request('/signin', { method: 'POST' })
    expect(callOf(0).header['Idempotency-Key']).toBeUndefined()
  })
})

/**
 * 结果未知的失败（断网/超时/5xx）后，用户再点同一动作必须复用幂等键。
 *
 * 服务端同 key + 同请求 24h 内只执行一次：首请求可能已经成交、只是响应丢了。
 * 换新键重试 = 第二笔购买/洗练/升级/熔炼，玩家资产被重复扣减。
 * 4xx 是服务端明确拒绝（未生效），下次点击必须是新键。
 */
describe('写操作幂等键：结果未知的失败后重试复用', () => {
  it('buyItem 断网失败后重试同一商品复用 key', async () => {
    queueResponses([{ errMsg: 'request:fail timeout' }, { statusCode: 200, data: {} }])
    await expect(buyItem(501)).rejects.toMatchObject({ status: 0 })
    await buyItem(501)
    expect(callOf(1).header['Idempotency-Key']).toBe(callOf(0).header['Idempotency-Key'])
  })

  it('buyItem 5xx 后重试同一商品复用 key', async () => {
    queueResponses([{ statusCode: 503, data: {} }, { statusCode: 200, data: {} }])
    await expect(buyItem(502)).rejects.toMatchObject({ status: 503 })
    await buyItem(502)
    expect(callOf(1).header['Idempotency-Key']).toBe(callOf(0).header['Idempotency-Key'])
  })

  it('buyItem 4xx 明确拒绝后重试换新 key（上一笔未生效）', async () => {
    queueResponses([{ statusCode: 400, data: {} }, { statusCode: 200, data: {} }])
    await expect(buyItem(503)).rejects.toMatchObject({ status: 400 })
    await buyItem(503)
    expect(callOf(1).header['Idempotency-Key']).not.toBe(callOf(0).header['Idempotency-Key'])
  })

  it('washGem 断网失败后重试同一颗宝石复用 key', async () => {
    queueResponses([{ errMsg: 'request:fail' }, { statusCode: 200, data: { gem: {} } }])
    await expect(washGem(701)).rejects.toMatchObject({ status: 0 })
    await washGem(701)
    expect(callOf(1).header['Idempotency-Key']).toBe(callOf(0).header['Idempotency-Key'])
  })

  it('upgradeSkill 断网失败后重试同一技能复用 key', async () => {
    queueResponses([{ errMsg: 'request:fail' }, { statusCode: 200, data: {} }])
    await expect(upgradeSkill(801)).rejects.toMatchObject({ status: 0 })
    await upgradeSkill(801)
    expect(callOf(1).header['Idempotency-Key']).toBe(callOf(0).header['Idempotency-Key'])
  })

  it('synthesizeSkills 断网失败后重试同一对材料复用 key', async () => {
    queueResponses([{ errMsg: 'request:fail' }, { statusCode: 200, data: {} }])
    await expect(synthesizeSkills(901, 902)).rejects.toMatchObject({ status: 0 })
    await synthesizeSkills(901, 902)
    expect(callOf(1).header['Idempotency-Key']).toBe(callOf(0).header['Idempotency-Key'])
  })
})

describe('接口封装：URL / method / body 拼装', () => {
  /** 逐个导出函数断言请求参数 —— 路由与服务端逐字对应，拼错路径 404 很难从 UI 察觉 */
  const cases: Array<{
    name: string
    call: () => Promise<unknown>
    url: string
    method: string
    data?: unknown
    noAuth?: boolean
  }> = [
    { name: 'guestLogin 默认匿名', call: () => guestLogin(), url: '/auth/guest', method: 'POST', data: { guest_token: '', nickname: '' }, noAuth: true },
    { name: 'guestLogin 带昵称与游客令牌', call: () => { setGuestToken('gt-1'); return guestLogin('小明') }, url: '/auth/guest', method: 'POST', data: { guest_token: 'gt-1', nickname: '小明' }, noAuth: true },
    { name: 'fetchWallet', call: () => fetchWallet(), url: '/wallet', method: 'GET' },
    { name: 'fetchConfigIfVersion 免鉴权', call: () => fetchConfigIfVersion(), url: '/config', method: 'GET', noAuth: true },
    { name: 'fetchMe', call: () => fetchMe(), url: '/me', method: 'GET' },
    { name: 'fetchLoadout', call: () => fetchLoadout(), url: '/me/loadout', method: 'GET' },
    { name: 'saveLoadout', call: () => saveLoadout([1, 2, 3]), url: '/me/loadout', method: 'PUT', data: { skill_ids: [1, 2, 3] } },
    { name: 'upgradeSkill', call: () => upgradeSkill(7), url: '/me/skills/7/upgrade', method: 'POST' },
    { name: 'startBattle', call: () => startBattle(3), url: '/battle/token', method: 'POST', data: { level_id: 3 } },
    { name: 'settleBattle', call: () => settleBattle({ seed: '1' }), url: '/battle/settle', method: 'POST', data: { seed: '1' } },
    { name: 'getReplay', call: () => getReplay(9), url: '/battle/9/replay', method: 'GET' },
    { name: 'verifyReplay', call: () => verifyReplay(9, 'abc'), url: '/battle/verify', method: 'POST', data: { battle_id: 9, replay_hash: 'abc' } },
    { name: 'fetchMastery', call: () => fetchMastery(), url: '/mastery', method: 'GET' },
    { name: 'allocateMastery', call: () => allocateMastery(4), url: '/mastery/allocate', method: 'POST', data: { node_id: 4 } },
    { name: 'resetMastery', call: () => resetMastery(), url: '/mastery/reset', method: 'POST' },
    { name: 'fetchTasks 默认 daily', call: () => fetchTasks(), url: '/tasks?scope=daily', method: 'GET' },
    { name: 'fetchTasks 指定 scope', call: () => fetchTasks('weekly'), url: '/tasks?scope=weekly', method: 'GET' },
    { name: 'fetchTasks 赛季 scope=season', call: () => fetchTasks('season'), url: '/tasks?scope=season', method: 'GET' },
    { name: 'claimTask', call: () => claimTask(2), url: '/tasks/2/claim', method: 'POST' },
    { name: 'signIn', call: () => signIn(), url: '/signin', method: 'POST' },
    { name: 'fetchShop', call: () => fetchShop(), url: '/shop', method: 'GET' },
    { name: 'buyItem', call: () => buyItem(5), url: '/shop/5/buy', method: 'POST' },
    { name: 'redeem', call: () => redeem('LYP2026'), url: '/redeem', method: 'POST', data: { code: 'LYP2026' } },
    { name: 'fetchShareCard 生成分享码', call: () => fetchShareCard(7), url: '/share/card/7', method: 'GET' },
    { name: 'fetchLeaderboard 默认 power', call: () => fetchLeaderboard(), url: '/leaderboard?type=power', method: 'GET' },
    { name: 'fetchLeaderboard 指定类型', call: () => fetchLeaderboard('efficiency'), url: '/leaderboard?type=efficiency', method: 'GET' },
    { name: 'fetchDefenses', call: () => fetchDefenses(), url: '/defenses', method: 'GET' },
    { name: 'saveDefense', call: () => saveDefense({ name: 'x' }), url: '/defenses/save', method: 'POST', data: { name: 'x' } },
    { name: 'challengeDefense', call: () => challengeDefense(3, { won: true }), url: '/defenses/3/challenge', method: 'POST', data: { won: true } },
    { name: 'diagnose', call: () => diagnose(2, 3), url: '/diagnose?level_id=2&failed_times=3', method: 'GET' },
  ]

  for (const c of cases) {
    it(c.name, async () => {
      queueResponses([{ statusCode: 200, data: {} }])
      if (c.noAuth) {
        // 带着旧令牌也必须不带 Authorization（免鉴权接口）
        setTokenInternal('stale', 'stale')
      }
      await c.call()
      expect(um.mock.request).toHaveBeenCalledTimes(1)
      const req = callOf(0)
      expect(req.url).toBe(`${BASE_URL}${c.url}`)
      expect(req.method).toBe(c.method)
      if (c.data === undefined) expect(req.data).toBeUndefined()
      else expect(req.data).toEqual(c.data)
      if (c.noAuth) expect(req.header.Authorization).toBeUndefined()
    })
  }
})

// 条件请求 `fetchConfigIfVersion` 的 URL 拼装与 304 语义。
//
// 为什么要单独测：它是**唯一**不退化成 ApiError 的非 2xx 路径。
// 通用的 `request()` 把一切非 2xx 当失败，而这里 304 是**成功** ——
// 一旦哪天有人把它并回 `request()`，症状是每次冷启动都报「配置拉取失败」
// 并永远拉不到配置（而不是省下的流量没省到）。
describe('fetchConfigIfVersion：条件请求', () => {
  it('有本地 version → URL 带 if_version，且对 version 做 URL 编码', async () => {
    um.mock.request.mockImplementation((opts: any) => {
      opts.success({ statusCode: 200, data: { version: 'abc', server_time: '' }, header: {} })
    })
    await fetchConfigIfVersion('a b&c=d')
    expect(callOf(0).url).toBe(`${BASE_URL}/config?if_version=a%20b%26c%3Dd`)
  })

  it('没有本地 version → 不带查询串（首次冷启动拉全量）', async () => {
    um.mock.request.mockImplementation((opts: any) => {
      opts.success({ statusCode: 200, data: { version: 'abc', server_time: '' }, header: {} })
    })
    await fetchConfigIfVersion()
    expect(callOf(0).url).toBe(`${BASE_URL}/config`)
  })

  it('200 → 解析成 modified，server_time 从响应体取', async () => {
    um.mock.request.mockImplementation((opts: any) => {
      opts.success({
        statusCode: 200,
        data: { version: 'v2', server_time: '2026-05-01T00:00:00Z' },
        header: {},
      })
    })
    const r = await fetchConfigIfVersion('v1')
    expect(r.status).toBe('modified')
    if (r.status !== 'modified') throw new Error('should be modified')
    expect(r.config.version).toBe('v2')
    expect(r.serverTimeMs).toBe(Date.parse('2026-05-01T00:00:00Z'))
  })

  it('304 → 解析成 unmodified，**不抛错**，server_time 从 Date 头取', async () => {
    um.mock.request.mockImplementation((opts: any) => {
      opts.success({
        statusCode: 304,
        data: undefined,
        header: { Date: 'Fri, 12 Oct 2026 00:00:00 GMT' },
      })
    })
    const r = await fetchConfigIfVersion('v1')
    expect(r.status).toBe('unmodified')
    expect(r.serverTimeMs).toBe(Date.parse('2026-10-12T00:00:00Z'))
  })

  it('Date 头缺失/不可解析 → serverTimeMs 为 0，由 store 决定怎么兜底', async () => {
    um.mock.request.mockImplementation((opts: any) => {
      opts.success({ statusCode: 304, data: undefined, header: {} })
    })
    const r = await fetchConfigIfVersion('v1')
    expect(r.status).toBe('unmodified')
    expect(r.serverTimeMs).toBe(0)
  })

  it('非 2xx 且非 304 → 抛 ApiError（不能被当成成功）', async () => {
    um.mock.request.mockImplementation((opts: any) => {
      opts.success({ statusCode: 500, data: {}, header: {} })
    })
    await expect(fetchConfigIfVersion('v1')).rejects.toThrow(ApiError)
  })

  it('网络失败 → 抛 ApiError', async () => {
    um.mock.request.mockImplementation((opts: any) => {
      opts.fail({ errMsg: 'request:fail' })
    })
    await expect(fetchConfigIfVersion()).rejects.toThrow('无法连接服务器')
  })
})
