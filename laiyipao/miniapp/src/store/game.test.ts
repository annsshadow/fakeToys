// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
﻿/**
 * 全局 store（Pinia）单元测试。
 *
 * mock 掉 @/api/client 这个边界（网络不可达也不影响逻辑验证），
 * 覆盖：登录全流程与单飞、配置加载缓存、钱包/档案刷新的容错、
 * 槽位归一化（服务端权威）、attacker 的服务端优先策略、各 computed 分支。
 *
 * ⚠️ attacker 必须来自服务端 build.attacker —— 本地推算会让回放哈希
 * 与服务端不一致（I-6 验真误判），所以这里的断言就是给这个约束上锁。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useGameStore } from './game'
import * as api from '@/api/client'
import { defaultAttacker } from '@/game/damage'
import { makeConfig } from '../test/fixtures'
import { installUniMock } from '../test/uni-mock'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  login: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  setTokenInternal: vi.fn(),
  hasUsableToken: vi.fn(() => false),
  loadProfile: vi.fn(() => null),
  saveProfile: vi.fn(),
  saveLastUsername: vi.fn(),
  onAuthFailure: vi.fn(() => () => {}),
}))

const mockApi = vi.mocked(api, true)

let store: ReturnType<typeof useGameStore>
let warnSpy: ReturnType<typeof vi.spyOn>
let um: ReturnType<typeof installUniMock>

beforeEach(() => {
  um = installUniMock()
  setActivePinia(createPinia())
  store = useGameStore()
  warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {})

  mockApi.guestLogin.mockResolvedValue({
    access_token: 'acc-1',
    refresh_token: 'ref-1',
    expires_at: '2099-01-01T00:00:00Z',
    user: { id: 7, nickname: '游客7', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: makeConfig(), serverTimeMs: 0 })
  mockApi.fetchWallet.mockResolvedValue({ coin: 10, gem: 20, energy: 30, keys: 40, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 123 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2] })
  mockApi.saveLoadout.mockResolvedValue({ skill_ids: [1, 2] })
  // T601：个别用例会把这两个 mock 改成常驻实现（账号登录闸门用例），
  // 不显式复位就会按执行顺序泄漏到 login 单飞用例，导致顺序相关。
  mockApi.hasUsableToken.mockReturnValue(false)
  mockApi.loadProfile.mockReturnValue(null)
})

afterEach(() => {
  warnSpy.mockRestore()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('login（单飞 + 全流程）', () => {
  it('成功：写令牌、账号态置位、拉配置与档案', async () => {
    const ok = await store.login()
    expect(ok).toBe(true)
    // 第 150 轮：第三个参数是 TokenPair.expires_at。store 必须把它透传给 api 层 ——
    // 不透传的话客户端拿不到过期时刻，只能等服务端回 401 才发现令牌到期。
    expect(mockApi.setTokenInternal).toHaveBeenCalledWith(
      'acc-1',
      'ref-1',
      '2099-01-01T00:00:00Z',
    )
    expect(store.userId).toBe(7)
    expect(store.nickname).toBe('游客7')
    expect(store.isGuest).toBe(true)
    expect(store.loggedIn).toBe(true)
    expect(store.loginError).toBe('')
    expect(mockApi.fetchConfigIfVersion).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchMe).toHaveBeenCalledTimes(1)
    expect(store.config).not.toBeNull()
    expect(store.power).toBe(123)
  })

  it('失败：loginError 记录信息、loggedIn false、不再拉配置', async () => {
    mockApi.guestLogin.mockRejectedValue(new Error('无法连接服务器'))
    const ok = await store.login()
    expect(ok).toBe(false)
    expect(store.loggedIn).toBe(false)
    expect(store.loginError).toBe('无法连接服务器')
    expect(mockApi.fetchConfigIfVersion).not.toHaveBeenCalled()
  })

  it('并发调用单飞：onLoad 与 onMounted 同时触发也只登录一次', async () => {
    let resolve!: (v: any) => void
    mockApi.guestLogin.mockImplementation(
      () => new Promise((res) => { resolve = res }),
    )
    const p1 = store.login()
    const p2 = store.login()
    resolve({
      access_token: 'a',
      refresh_token: 'r',
      user: { id: 1, nickname: 'n', avatar_url: '', is_guest: true, status: 1 },
    })
    const [r1, r2] = await Promise.all([p1, p2])
    expect(r1).toBe(true)
    expect(r2).toBe(true)
    // 两个游客账号 / 两份 token 互相覆盖是本分支要防的实际事故
    expect(mockApi.guestLogin).toHaveBeenCalledTimes(1)
  })

  it('失败后可重新登录（in-flight 已清理，loginError 先重置）', async () => {
    mockApi.guestLogin.mockRejectedValueOnce(new Error('网络抖动'))
    expect(await store.login()).toBe(false)
    expect(await store.login()).toBe(true)
    expect(store.loginError).toBe('')
    expect(mockApi.guestLogin).toHaveBeenCalledTimes(2)
  })
})

// 账号登录（测试环境「全体共用一个账号」）相关的分支。
//
// # 为什么这些用例重要
//
// 游客通道给**每个浏览器/设备**一个独立账号，测试数据因此散在各处。
// 开了账号登录之后，冷启动**绝不能**再去打 /auth/guest ——
// 那会建出一个新的游客号，「我刚打的关卡呢」就回来了。
describe('账号登录闸门', () => {
  it('本地有可用令牌 → 直接用，不建游客号', async () => {
    mockApi.hasUsableToken.mockReturnValue(true)
    mockApi.loadProfile.mockReturnValue({ nickname: '测试账号', isGuest: false })

    const ok = await store.login()
    expect(ok).toBe(true)
    // ⚠️ 核心断言：**没有**建游客号。
    expect(mockApi.guestLogin).not.toHaveBeenCalled()
    expect(store.nickname).toBe('测试账号')
    expect(store.isGuest).toBe(false)
    expect(store.loggedIn).toBe(true)
  })

  it('服务端拒绝游客建号（login_required）→ 跳登录页，不显示错误文案', async () => {
    mockApi.hasUsableToken.mockReturnValue(false)
    mockApi.guestLogin.mockRejectedValue(
      Object.assign(new Error('本环境要求账号登录，请使用账号密码登录'), {
        code: 'login_required',
      }),
    )

    const ok = await store.login()
    expect(ok).toBe(false)
    expect(store.needLogin).toBe(true)
    // 登录失败不该显示成「游客登录失败」——那会把人引向网络问题的错误方向。
    expect(store.loginError).toBe('')
    expect(uni.reLaunch).toHaveBeenCalledWith({ url: '/pages/login/login' })
  })

  it('loginWithPassword：成功 → 写令牌、置账号态、不建游客号', async () => {
    mockApi.login.mockResolvedValue({
      access_token: 'acc-pw',
      refresh_token: 'ref-pw',
      expires_at: '2099-01-01T00:00:00Z',
      user: { id: 42, nickname: 'admin', avatar_url: '', is_guest: false, status: 1 },
    })
    // /me 是 user_id 的权威（见 refreshProfile 的注释），所以这里也要给 42，
    // 否则断言到的是旧 mock 的 7 —— 那测的是另一个东西。
    mockApi.fetchMe.mockResolvedValue({ user_id: 42, build: null, build_rating: null, power: 5 } as any)

    const ok = await store.loginWithPassword('admin', 'whatever-password')
    expect(ok).toBe(true)
    expect(mockApi.setTokenInternal).toHaveBeenCalledWith('acc-pw', 'ref-pw', '2099-01-01T00:00:00Z')
    expect(mockApi.saveProfile).toHaveBeenCalledWith({ nickname: 'admin', isGuest: false })
    expect(store.userId).toBe(42)
    expect(store.nickname).toBe('admin')
    expect(store.isGuest).toBe(false)
    expect(store.needLogin).toBe(false)
    // 账号登录之后**绝不能**再建一个游客号。
    expect(mockApi.guestLogin).not.toHaveBeenCalled()
  })

  it('loginWithPassword：口令错 → 记错误、登录态为 false', async () => {
    mockApi.login.mockRejectedValue(new Error('用户名或密码错误'))

    const ok = await store.loginWithPassword('admin', 'wrong')
    expect(ok).toBe(false)
    expect(store.loggedIn).toBe(false)
    expect(store.loginError).toBe('用户名或密码错误')
  })
})

describe('鉴权失败兜底（api.onAuthFailure → 跳登录页）', () => {
  /** 拿出 store 注册给 api 层的那个 handler（factory 里 onAuthFailure 是 vi.fn）。 */
  function registeredHandler(): () => void {
    const call = mockApi.onAuthFailure.mock.calls.at(-1)
    expect(call, 'store 初始化时应订阅 onAuthFailure').toBeTruthy()
    return call![0] as () => void
  }

  it('已登录时收到鉴权失败 → needLogin、清登录态、跳登录页', () => {
    const handler = registeredHandler()
    // 制造「本地以为已登录」的状态（低频用直接置位，避免依赖登录网络流程）
    ;(store as any).loggedIn = true
    expect(store.loggedIn).toBe(true)

    handler()

    expect(store.needLogin).toBe(true)
    expect(store.loggedIn).toBe(false)
    expect(uni.reLaunch).toHaveBeenCalledWith({ url: '/pages/login/login' })
  })

  it('并发 N 次信号只跳一次（第一次即清 loggedIn → 后续 handler 直接 return）', () => {
    const handler = registeredHandler()
    ;(store as any).loggedIn = true

    handler()
    handler()
    handler()

    expect(uni.reLaunch).toHaveBeenCalledTimes(1)
  })

  it('未登录时收到信号 → 不跳登录页（挡住杂散 401 误跳）', () => {
    const handler = registeredHandler()
    expect(store.loggedIn).toBe(false)

    handler()

    expect(uni.reLaunch).not.toHaveBeenCalled()
    expect(store.needLogin).toBe(false)
  })
})

describe('loadConfig（缓存 + loading 态）', () => {
  it('已加载后直接返回，不重复请求（if (config.value) 分支）', async () => {
    await store.login()
    await store.loadConfig()
    expect(mockApi.fetchConfigIfVersion).toHaveBeenCalledTimes(1)
  })

  it('请求期间 configLoading 为 true，结束后（无论成败）复位', async () => {
    let resolve!: (v: any) => void
    mockApi.fetchConfigIfVersion.mockImplementation(() => new Promise((res) => { resolve = res }))
    const p = store.loadConfig()
    expect(store.configLoading).toBe(true)
    resolve({ status: 'modified', config: makeConfig(), serverTimeMs: 0 })
    await p
    expect(store.configLoading).toBe(false)
  })

  it('加载失败：异常向上抛（调用方决定怎么提示），configLoading 仍复位', async () => {
    mockApi.fetchConfigIfVersion.mockRejectedValue(new Error('config failed'))
    await expect(store.loadConfig()).rejects.toThrow('config failed')
    expect(store.configLoading).toBe(false)
  })
})

describe('服务端时钟基准 estimateServerNowMs（第 140 轮）', () => {
  it('按 config 里的 server_time 抵消本地时钟偏移（本地 2026-09 对服务端 2026-05）', async () => {
    vi.useFakeTimers()
    try {
      vi.setSystemTime(Date.parse('2026-09-01T00:00:00Z')) // 本地时钟
      mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {
        ...makeConfig(),
        server_time: '2026-05-01T00:00:00Z', // 服务端时钟比本地早 4 个月
      }, serverTimeMs: 0 })
      await store.loadConfig()
      const est = store.estimateServerNowMs()
      // 估算值跟住服务端时钟（收到响应至今的漂移在秒级）
      expect(Math.abs(est - Date.parse('2026-05-01T00:00:00Z'))).toBeLessThan(5000)
      // 而不是本地时钟（4 个月偏移必须被抵消）
      expect(Math.abs(est - Date.now())).toBeGreaterThan(24 * 3600_000)
    } finally {
      vi.useRealTimers()
    }
  })

  it('server_time 不可解析 → 诚实回退本地时钟', async () => {
    mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: { ...makeConfig(), server_time: 'not-a-date' }, serverTimeMs: 0 })
    await store.loadConfig()
    expect(Math.abs(store.estimateServerNowMs() - Date.now())).toBeLessThan(5000)
  })

  it('config 未加载 → 回退本地时钟', () => {
    expect(Math.abs(store.estimateServerNowMs() - Date.now())).toBeLessThan(5000)
  })
})

// 第 150 轮：`version` 的消费闭环。
//
// 这几条守的是「缓存真的被用上了」，而不是「代码里有持久化」——
// 后者是本轮之前的状态：`fetchConfig` 存在、storage 根本没接、
// `config.version` 全仓库零引用，于是每次冷启动都实打实拉 168KB。
describe('loadConfig 的 version 消费闭环（第 150 轮）', () => {
  const CACHE_KEY = 'lyp_config_cache_v1'

  /** 装一份持久化缓存，模拟上一次冷启动落盘的内容。 */
  function seedCache(version: string, serverTime = '2026-05-01T00:00:00Z'): void {
    uni.setStorageSync(
      CACHE_KEY,
      JSON.stringify({ version, config: { ...makeConfig(), version, server_time: serverTime } }),
    )
  }

  it('本地有缓存 → 第一次 loadConfig 就带着持久化 version 去问服务端', async () => {
    seedCache('cached-abc')
    await store.loadConfig()
    expect(mockApi.fetchConfigIfVersion).toHaveBeenCalledWith('cached-abc')
    // 缓存键钉死：改名会让所有老客户端一次性失效（那本身可接受），
    // 但「旧键残留 + 新键写入」会多占一倍存储，且没有任何测试会发现。
    expect([...um.storage.keys()]).toEqual([CACHE_KEY])
  })

  it('本地没有缓存 → 不带 version 请求（首次冷启动拉全量）', async () => {
    await store.loadConfig()
    expect(mockApi.fetchConfigIfVersion).toHaveBeenCalledWith('')
  })

  it('冷启动先用本地副本点亮界面，不等 168KB 响应回来', async () => {
    seedCache('cached-abc')
    let release!: () => void
    mockApi.fetchConfigIfVersion.mockImplementation(
      () =>
        new Promise((res) => {
          release = () => res({ status: 'modified', config: makeConfig(), serverTimeMs: 0 })
        }),
    )
    const p = store.loadConfig()
    await Promise.resolve() // 让 loadConfig 跑到 await 之前
    // 响应还没回来，但界面已经有内容可渲染
    expect(store.config).not.toBeNull()
    release()
    await p
  })

  it('服务端 304（内容没变）→ 不替换 config、不重新落盘', async () => {
    seedCache('cached-abc')
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'unmodified',
      version: 'cached-abc',
      serverTimeMs: 0,
    })
    await store.loadConfig()
    await store.loadConfig() // 第二次：内存缓存已在，直接返回
    expect(mockApi.fetchConfigIfVersion).toHaveBeenCalledTimes(1)
    // 内容没有被 304 覆盖成一个空对象
    expect(store.config!.levels.length).toBeGreaterThan(0)
    // 落盘内容仍是旧缓存（没有被写成空/半份）
    const persisted = JSON.parse(uni.getStorageSync(CACHE_KEY) as string)
    expect(persisted.version).toBe('cached-abc')
  })

  it('服务端 200 且 version 变了 → 替换 config 并把新版本落盘', async () => {
    seedCache('cached-abc')
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: { ...makeConfig(), version: 'fresh-def' },
      serverTimeMs: 0,
    })
    await store.loadConfig()
    expect(store.config!.version).toBe('fresh-def')
    const persisted = JSON.parse(uni.getStorageSync(CACHE_KEY) as string)
    expect(persisted.version).toBe('fresh-def')
    expect(persisted.config.version).toBe('fresh-def')
  })

  it('落盘内容能被下一次冷启动读回来（round-trip）', async () => {
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: { ...makeConfig(), version: 'rt-123' },
      serverTimeMs: 0,
    })
    await store.loadConfig()
    // 模拟冷启动：同一份 storage 上重建 store
    setActivePinia(createPinia())
    const fresh = useGameStore()
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'unmodified',
      version: 'rt-123',
      serverTimeMs: 0,
    })
    await fresh.loadConfig()
    expect(mockApi.fetchConfigIfVersion).toHaveBeenLastCalledWith('rt-123')
    expect(fresh.config!.version).toBe('rt-123')
  })

  it('坏缓存（缺 version / 不是合法 JSON）→ 当不存在，重拉全量', async () => {
    uni.setStorageSync(CACHE_KEY, '{"config":{"levels":[]}}') // 缺 version
    await store.loadConfig()
    expect(mockApi.fetchConfigIfVersion).toHaveBeenCalledWith('')

    setActivePinia(createPinia())
    const fresh = useGameStore()
    uni.setStorageSync(CACHE_KEY, 'not json at all')
    await fresh.loadConfig()
    expect(mockApi.fetchConfigIfVersion).toHaveBeenLastCalledWith('')
  })

  it('304 路径仍用 Date 头校准时钟（缓存存在数小时也不会让护盾判断漂移）', async () => {
    seedCache('cached-abc')
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'unmodified',
      version: 'cached-abc',
      serverTimeMs: Date.parse('2026-05-01T00:00:00Z'),
    })
    await store.loadConfig()
    expect(
      Math.abs(store.estimateServerNowMs() - Date.parse('2026-05-01T00:00:00Z')),
    ).toBeLessThan(5000)
  })
})

describe('档案与钱包刷新', () => {
  it('refreshProfile 成功：wallet / power / buildRating / build 全部落位', async () => {
    const build = { attacker: { attack: 100 } }
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build,
      build_rating: { total: 42 },
      power: 555,
    } as any)
    await store.refreshProfile()
    expect(store.wallet).toEqual({ coin: 10, gem: 20, energy: 30, keys: 40, tokens: {} })
    expect(store.power).toBe(555)
    expect(store.buildRating).toEqual({ total: 42 })
    // ref 会把对象包成响应式代理，这里比较的是内容而非同一引用
    expect(store.build).toEqual(build)
  })

  it('refreshProfile 失败：静默（告警但不抛），已有数据保留', async () => {
    mockApi.fetchMe.mockRejectedValue(new Error('boom'))
    await expect(store.refreshProfile()).resolves.toBeUndefined()
    expect(warnSpy).toHaveBeenCalled()
    expect(store.power).toBe(0)
  })

  it('refreshProfile：以 /me.account 为准刷新账号身份（游客转正后立即切换账号视图）', async () => {
    // 服务端 UpgradeGuestAccount 把 users.is_guest 写成 FALSE，/me 的
    // account 字段下发的就是登录态权威快照。此前 refreshProfile 只读了
    // created_at / last_login_at，忽略 is_guest —— 游客转正后 me 页还显示
    // 「游客账号」且「修改密码」入口不出现，直到重新登录才恢复。
    store.isGuest = true
    store.nickname = '游客7'
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7, build: null, build_rating: null, power: 9,
      account: { created_at: '2026-01-01T00:00:00Z', last_login_at: '2026-01-02T00:00:00Z', is_guest: false, nickname: '转正玩家' },
    } as any)
    await store.refreshProfile()
    expect(store.isGuest).toBe(false)
    expect(store.nickname).toBe('转正玩家')
    expect(mockApi.saveProfile).toHaveBeenCalledWith({ nickname: '转正玩家', isGuest: false })
  })

  it('refreshProfile：/me.account 缺少 is_guest 时保留本地身份（老服务端兜底）', async () => {
    store.isGuest = true
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7, build: null, build_rating: null, power: 9,
      account: { created_at: '2026-01-01T00:00:00Z', last_login_at: '2026-01-02T00:00:00Z' },
    } as any)
    await store.refreshProfile()
    expect(store.isGuest).toBe(true)
  })

  it('refreshWallet 成功 / 失败都不抛', async () => {
    mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 1, energy: 1, keys: 1, tokens: {} })
    await store.refreshWallet()
    expect(store.wallet).toEqual({ coin: 1, gem: 1, energy: 1, keys: 1, tokens: {} })

    mockApi.fetchWallet.mockRejectedValue(new Error('net'))
    await expect(store.refreshWallet()).resolves.toBeUndefined()
    expect(store.wallet).toEqual({ coin: 1, gem: 1, energy: 1, keys: 1, tokens: {} })
  })
})

describe('进度恢复 max_stage（第 142 轮）', () => {
  it('refreshProfile：服务端 max_stage 恢复进度（重进 App 不从 0 开始）', async () => {
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7, build: null, build_rating: null, power: 9, max_stage: 57,
    } as any)
    await store.refreshProfile()
    expect(store.maxStage).toBe(57)
    expect(store.unlockedLevel).toBe(58)
  })

  it('refreshProfile：max_stage 缺失（老服务端/缺字段）→ 不碰本地值', async () => {
    store.setMaxStage(12)
    mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
    await store.refreshProfile()
    expect(store.maxStage).toBe(12)
  })

  it('refreshProfile：服务端值低于本会话刚结算的本地值 → 不覆盖（只增不减）', async () => {
    store.setMaxStage(60)
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7, build: null, build_rating: null, power: 9, max_stage: 57,
    } as any)
    await store.refreshProfile()
    expect(store.maxStage).toBe(60)
  })

  it('refreshProfile：换号后重置上一账号进度（新账号不继承旧解锁关卡）', async () => {
    // 账号 A（id=7）先把本地进度抬到 57（模拟已打到第 57 关）。
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7, build: null, build_rating: null, power: 9, max_stage: 57,
    } as any)
    await store.refreshProfile()
    expect(store.maxStage).toBe(57)

    // 换成账号 B（id=8），服务端进度是 0。只增不减的 setMaxStage 会忽略 0，
    // 若不按身份重置，B 会继承 A 的 57 关解锁（unlockedLevel=58）。
    mockApi.fetchMe.mockResolvedValue({
      user_id: 8, build: null, build_rating: null, power: 3, max_stage: 0,
    } as any)
    await store.refreshProfile()
    expect(store.userId).toBe(8)
    expect(store.maxStage).toBe(0)
    expect(store.unlockedLevel).toBe(1)
  })
})


describe('档案刷新并发守卫（第 129 轮）', () => {
  // 用可控 Promise 让「旧请求先发、新请求后发但先返回、旧请求后到」，
  // 验证序号守卫丢弃陈旧响应，避免旧账号/旧钱包覆盖最新态。
  it('refreshProfile：并发时旧响应后到不覆盖新响应的 userId 与 wallet', async () => {
    let resolveOldWallet!: (v: any) => void
    let resolveOldMe!: (v: any) => void
    const oldWallet = new Promise<any>((r) => { resolveOldWallet = r })
    const oldMe = new Promise<any>((r) => { resolveOldMe = r })
    mockApi.fetchWallet.mockImplementationOnce(() => oldWallet)
    mockApi.fetchMe.mockImplementationOnce(() => oldMe)
    const stale = store.refreshProfile()

    mockApi.fetchWallet.mockResolvedValueOnce({ coin: 99, gem: 99, energy: 99, keys: 99, tokens: {} })
    mockApi.fetchMe.mockResolvedValueOnce({ user_id: 88, build: null, build_rating: null, power: 321 } as any)
    const fresh = store.refreshProfile()

    // 新请求先返回并落地。
    await fresh
    expect(store.userId).toBe(88)
    expect((store.wallet as any).coin).toBe(99)
    expect(store.power).toBe(321)

    // 旧请求后到：必须被序号守卫丢弃，不许把 user_id=7 / coin=1 写回来。
    resolveOldWallet({ coin: 1, gem: 1, energy: 1, keys: 1, tokens: {} })
    resolveOldMe({ user_id: 7, build: null, build_rating: null, power: 123 } as any)
    await stale
    expect(store.userId).toBe(88)
    expect((store.wallet as any).coin).toBe(99)
    expect(store.power).toBe(321)
  })

  it('refreshWallet：并发时旧钱包后到不覆盖新钱包', async () => {
    let resolveOld!: (v: any) => void
    const oldWallet = new Promise<any>((r) => { resolveOld = r })
    mockApi.fetchWallet.mockImplementationOnce(() => oldWallet)
    const stale = store.refreshWallet()

    mockApi.fetchWallet.mockResolvedValueOnce({ coin: 50, gem: 50, energy: 50, keys: 50, tokens: {} })
    const fresh = store.refreshWallet()

    await fresh
    expect((store.wallet as any).coin).toBe(50)

    resolveOld({ coin: 1, gem: 1, energy: 1, keys: 1, tokens: {} })
    await stale
    expect((store.wallet as any).coin).toBe(50)
  })
})

describe('出战槽位（服务端权威 + 归一化）', () => {
  it('第 131 轮：equippedSkillIds 初值为空，不再捏造 [1,2,3]', () => {
    // 服务端对一个未保存过槽位的玩家返回 [0,0,0,0]（全空）。
    // 本地若预填 [1,2,3]，消费方（me 页防线）会把这些「玩家没装过的技能」
    // 当成出战技能上报。初值必须是诚实的空。
    expect(store.equippedSkillIds).toEqual([])
    expect(store.loadout).toEqual([0, 0, 0, 0])
  })

  it('setEquippedSkills：超过 4 个截断', () => {
    store.setEquippedSkills([1, 2, 3, 4, 5, 6])
    expect(store.equippedSkillIds).toEqual([1, 2, 3, 4])
  })

  it('loadLoadout：短槽位补 0 到 4、超长截断、空槽不进 equippedSkillIds', async () => {
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [7] })
    await store.loadLoadout()
    expect(store.loadout).toEqual([7, 0, 0, 0])
    expect(store.equippedSkillIds).toEqual([7])

    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2, 3, 4, 5] })
    await store.loadLoadout()
    expect(store.loadout).toEqual([1, 2, 3, 4])

    // 服务端没下发 skill_ids：按全空槽处理（?? [] 分支）
    mockApi.fetchLoadout.mockResolvedValue({} as any)
    await store.loadLoadout()
    expect(store.loadout).toEqual([0, 0, 0, 0])
    expect(store.equippedSkillIds).toEqual([])
  })

  it('loadLoadout 失败：告警并保留本地值（回退分支）', async () => {
    store.setEquippedSkills([1])
    mockApi.fetchLoadout.mockRejectedValue(new Error('loadout failed'))
    await store.loadLoadout()
    expect(warnSpy).toHaveBeenCalled()
    expect(store.loadout).toEqual([0, 0, 0, 0])
    expect(store.equippedSkillIds).toEqual([1])
  })

  it('persistLoadout 成功：以服务端返回为准（有则用响应，无则用归一化结果）', async () => {
    mockApi.saveLoadout.mockResolvedValue({ skill_ids: [9, 0, 0, 0] })
    expect(await store.persistLoadout([9])).toBe(true)
    expect(store.loadout).toEqual([9, 0, 0, 0])
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([9, 0, 0, 0])

    // 响应缺 skill_ids：回退到归一化的请求值（?? normalized 分支）
    mockApi.saveLoadout.mockResolvedValue({} as any)
    expect(await store.persistLoadout([5, 6, 7, 8, 9])).toBe(true)
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([5, 6, 7, 8])
    expect(store.loadout).toEqual([5, 6, 7, 8])
  })

  it('persistLoadout 失败：返回 false 供 UI 提示，槽位不变', async () => {
    mockApi.saveLoadout.mockRejectedValue(new Error('save failed'))
    expect(await store.persistLoadout([1])).toBe(false)
    expect(warnSpy).toHaveBeenCalled()
    expect(store.loadout).toEqual([0, 0, 0, 0])
  })
})

describe('本地状态写入', () => {
  it('setBuild：对象写入，非对象（null）忽略', () => {
    const b = { attacker: {} }
    store.setBuild(b)
    // ref 深层响应式：内容一致即证明写入成功
    expect(store.build).toEqual(b)
    store.setBuild(null)
    expect(store.build).toEqual(b)
  })

  it('setMaxStage：只增不减（保护最高关卡进度）', () => {
    store.setMaxStage(5)
    expect(store.maxStage).toBe(5)
    store.setMaxStage(3)
    expect(store.maxStage).toBe(5)
  })
})

describe('computed', () => {
  it('enemyMap / skillMap（含合成技能）/ levelMap', async () => {
    await store.loadConfig()
    expect(store.enemyMap.get(1)?.name).toBe('游荡者')
    expect(store.skillMap.get(1)?.name).toBe('燃烧弹')
    expect(store.skillMap.get(101)?.name).toBe('蒸汽弹')
    expect(store.levelMap.get(3)?.chapter).toBe(2)
  })

  it('config 为 null 时三个 Map 都是空（?? [] 分支）', () => {
    expect(store.enemyMap.size).toBe(0)
    expect(store.skillMap.size).toBe(0)
    expect(store.levelMap.size).toBe(0)
  })

  it('unlockedLevel：夹在 [1, 100] 区间', () => {
    store.setMaxStage(0)
    expect(store.unlockedLevel).toBe(1)
    store.setMaxStage(42)
    expect(store.unlockedLevel).toBe(43)
    store.setMaxStage(99)
    expect(store.unlockedLevel).toBe(100)
    store.setMaxStage(150)
    expect(store.unlockedLevel).toBe(100)
  })

  it('equippedElements：跳过空槽与未知技能，按 loadout 顺序映射', async () => {
    await store.loadConfig()
    store.loadout = [1, 0, 2, 999]
    expect(store.equippedElements).toEqual(['fire', 'ice'])
  })

  it('attacker：服务端 build.attacker 全字段映射为 BigInt', async () => {
    store.setBuild({
      attacker: {
        attack: 1000,
        crit_permille: 50,
        crit_multiplier_permille: 1500,
        reaction_mult_permille: 1200,
        element_cap: 3,
        reaction_tier: 2,
        element_coef_permille: 400,
        heat_cap_permille: 200,
        armor_permille: 100,
        mechanic_permille: 300,
      },
    } as any)
    const a = store.attacker
    expect(a.attack).toBe(1000n)
    expect(a.critPermille).toBe(50n)
    expect(a.critMultiplierPermille).toBe(1500n)
    expect(a.reactionMultPermille).toBe(1200n)
    expect(a.elementCap).toBe(3n)
    expect(a.reactionTier).toBe(2n)
    expect(a.elementCoefPermille).toBe(400n)
    expect(a.heatCapPermille).toBe(200n)
    expect(a.armorPermille).toBe(100n)
    expect(a.mechanicPermille).toBe(300n)
  })

  it('attacker：老版本快照缺三个新字段 → 缺省为 0（?? 0 分支，BigInt(undefined) 会抛 TypeError）', async () => {
    store.setBuild({
      attacker: {
        attack: 800,
        crit_permille: 0,
        crit_multiplier_permille: 1500,
        reaction_mult_permille: 1000,
        element_cap: 3,
        reaction_tier: 2,
        element_coef_permille: 0,
      },
    } as any)
    const a = store.attacker
    expect(a.heatCapPermille).toBe(0n)
    expect(a.armorPermille).toBe(0n)
    expect(a.mechanicPermille).toBe(0n)
  })

  it('attacker：服务端未下发 → 本地占位 + 控制台告警（I-6 会误判，必须能看见）', () => {
    const fallback = defaultAttacker()
    expect(store.attacker).toEqual(fallback)
    expect(warnSpy).toHaveBeenCalledWith(expect.stringContaining('build.attacker 缺失'))
  })
})
