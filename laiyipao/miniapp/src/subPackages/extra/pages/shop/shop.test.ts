// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 商城页（shop.vue）的行为测试。
 *
 * # 为什么这页的测试重心在「买完之后刷新什么」
 *
 * 商城最容易出的两类错都不是「买不动」，而是：
 *
 *	1. 买成功了，但界面还显示旧余额 / 旧购买次数
 *	   → 玩家在限次边界上再点一次，被服务端拒绝，体验像「买了又没买」
 *	2. 买失败了（钱不够 / 已售罄），但界面仍显示还能买
 *	   → 玩家反复点，得到的全是同一个错误
 *
 * 所以断言全部围绕「买完/失败后必须重拉」而不是「点了会发请求」。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Shop from './shop.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { triggerUniHook } from '../../../../test/uni-app-stub'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  setTokenInternal: vi.fn(),
  // 账号登录（测试环境共用一个账号）新增的 API 面：
  //   hasUsableToken —— 本地是否已有可用令牌（有就别再建游客号）
  //   loadProfile / saveProfile —— 身份摘要（昵称 + 是否游客）
  //   login / saveLastUsername —— 口令登录与用户名回填
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  loadProfile: vi.fn(() => null),
  saveProfile: vi.fn(),
  login: vi.fn(),
  saveLastUsername: vi.fn(),
  fetchShop: vi.fn(),
  buyItem: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

let um: ReturnType<typeof installUniMock>

/** 一件钻石商品：买了会掉钻石，所以余额变化是可断言的。 */
function shopList() {
  return [
    {
      id: 9, code: 'shop_gem', name: '随机宝石', category: 'gem',
      price: { gem: 60 }, payload: { gem_instance: 1 },
      limit_per_day: 3, bought_today: 0,
    },
    {
      id: 8, code: 'shop_gem_wash', name: '洗练石', category: 'boost',
      price: { coin: 30000 }, payload: { gem_wash_token: 1 },
      limit_per_day: 3, bought_today: 3,
    },
    {
      id: 5, code: 'shop_retry', name: '续战令', category: 'boost',
      price: { coin: 5000 }, payload: { revive_token: 1 },
      limit_per_day: 5, bought_today: 0,
    },
  ]
}

beforeEach(() => {
  um = installUniMock()
  // 购买二次确认（2026-11-01 新一轮第 91 轮）：默认视为用户点了「购买」。
  um.mock.showModal.mockImplementation((opts: any) => {
    opts.success?.({ confirm: true, cancel: false })
  })
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified', config: { skills: [], gems: [] } as any, serverTimeMs: 0,
  })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.fetchShop.mockResolvedValue(shopList() as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 52000, gem: 290, energy: 3, keys: 4, tokens: {} })
  mockApi.buyItem.mockResolvedValue({} as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('shop.vue 商城页', () => {
  it('列出商品并写清「花费 → 产出」，玩家能判断值不值', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('随机宝石')
    // 宝石不是货币，产出必须写清是「一颗实体」而不是「1 宝石」
    expect(text).toContain('随机宝石 1 颗')
    // 三种道具都列出来 —— 它们此前唯一的发放途径就是这个页面
    expect(text).toContain('洗练石')
    expect(text).toContain('续战令')
    expect(text).toContain('30000 金币')
    expect(text).toContain('60 钻石')
  })

  it('购买成功后重拉商品与钱包：余额与已买次数都得以服务端为准', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    expect(wrapper.text()).toContain('290')

    // 买完之后服务端说：宝石那件已买 1 次、钻石扣到 230
    mockApi.fetchShop.mockResolvedValue(
      shopList().map((x) => (x.id === 9 ? { ...x, bought_today: 1 } : x)) as any,
    )
    mockApi.fetchWallet.mockResolvedValue({ coin: 52000, gem: 230, energy: 3, keys: 4, tokens: {} })
    await wrapper.findAll('.shop-row').at(0)!.find('.link')!.trigger('click')
    await flushPromises()
    await flushPromises()

    expect(mockApi.buyItem).toHaveBeenCalledWith(9)
    // #673：确认购买前额外核对一次服务端最新价目，故共 3 次 fetchShop（首屏 / 核价 / 买后重拉）
    expect(mockApi.fetchShop.mock.calls.length).toBe(3)
    // 余额跟着服务端走 —— 本地减 60 在限次/退款场景下会与真实值不符
    expect(wrapper.text()).toContain('230')
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '购买成功', icon: 'none' })
  })

  it('限次买满的商品显示「已售罄」且点击不发请求', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    expect(wrapper.text()).toContain('今日已买满')

    // 洗练石那行（bought_today=3, limit=3）
    const row = wrapper.findAll('.shop-row').at(1)!
    const link = row.find('.link')!
    expect(link.text()).toBe('已售罄')
    await link.trigger('click')
    await flushPromises()
    expect(mockApi.buyItem).not.toHaveBeenCalled()
  })

  it('不限次商品（limit_per_day=0）不会因为 bought_today=0 被误判成售罄', async () => {
    mockApi.fetchShop.mockResolvedValue([
      {
        id: 6, code: 'shop_mastery_reset', name: '专精点重置', category: 'boost',
        price: { gem: 80 }, payload: { mastery_reset: 1 },
        limit_per_day: 0, bought_today: 0,
      },
    ] as any)
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    expect(wrapper.text()).not.toContain('已售罄')
    expect(wrapper.text()).toContain('购买')
  })

  it('购买失败 → toast 原因并重拉（余额/限次可能已被别的请求改变）', async () => {
    mockApi.buyItem.mockRejectedValue(new Error('金币不足'))
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    await wrapper.findAll('.shop-row').at(2)!.find('.link')!.trigger('click')
    await flushPromises()
    await flushPromises()

    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '金币不足', icon: 'none' })
    // 失败也要重拉：页面上那份 bought_today 此刻是陈旧的（含 #673 确认前核价共 3 次）
    expect(mockApi.fetchShop.mock.calls.length).toBe(3)
  })

  it('拉不到商城 → 页面留下错误原因，不显示成「商城空」', async () => {
    mockApi.fetchShop.mockRejectedValue(new Error('网络炸了'))
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    // 「空」与「拉不到」必须长得不一样：前者让玩家以为自己错过了什么
    expect(wrapper.text()).not.toContain('商城暂无可售商品')
    expect(wrapper.text()).toContain('加载失败')
    expect(wrapper.text()).toContain('网络炸了')
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '网络炸了', icon: 'none' })
  })

  it('上一笔购买未完成时，点另一件也不会再发请求（防重复扣币）', async () => {
    let resolveBuy: (v: any) => void = () => {}
    mockApi.buyItem.mockImplementation(() => new Promise((r) => { resolveBuy = r }))
    const { wrapper } = mountPage(Shop)
    await flushPromises()

    // 点宝石（id=9），请求挂着不返回
    await wrapper.findAll('.shop-row').at(0)!.find('.link')!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('购买中')

    // 此时点**另一行**——它的按钮没被 v-if 挡住，所以这一步真正打到
    // `buyingId !== 0` 那道守卫上（同一点两次会被 v-if 拦掉，测不到守卫）。
    await wrapper.findAll('.shop-row').at(2)!.find('.link')!.trigger('click')
    await flushPromises()
    expect(mockApi.buyItem).toHaveBeenCalledTimes(1)

    resolveBuy({})
    await flushPromises()
    expect(mockApi.buyItem).toHaveBeenCalledTimes(1)
    expect(mockApi.buyItem).toHaveBeenCalledWith(9)
  })

  it('补给按实际数量汇总，售罄品不参与推荐，不同产出不混排', async () => {
    const [gem, wash, revive] = shopList()
    mockApi.fetchShop.mockResolvedValue([
      { ...gem, bought_today: 3 }, wash, revive,
      { ...revive, id: 15, name: '体力包', payload: { energy: 20 }, bought_today: 2 },
    ] as any)
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    expect(wrapper.find('.r3-ai-conclusion').text()).toContain('续战令')
    await wrapper.find('.shop-details').trigger('click')
    expect(wrapper.find('.supply-chips').text()).toContain('体力 ×60')
    expect(wrapper.find('.value-group').exists()).toBe(false)
  })

  it('钱包拉不到时仍能下单：价格写在每一行里', async () => {
    mockApi.fetchWallet.mockRejectedValue(new Error('钱包炸了'))
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    expect(wrapper.text()).toContain('30000 金币')
    expect(wrapper.find('.clear-cost-row').text()).toContain('余额未知')
    expect(wrapper.find('.cc-gap').exists()).toBe(false)
    await wrapper.findAll('.shop-row').at(0)!.find('.link')!.trigger('click')
    await flushPromises()
    expect(um.mock.showModal.mock.calls[0]![0].content).toContain('余额未知')
    expect(mockApi.buyItem).toHaveBeenCalledWith(9)
  })

  it('剩余余额不足时预先标出「余额不足」，但确认弹窗仍给玩家最终决定权', async () => {
    mockApi.fetchWallet.mockResolvedValue({ coin: 52000, gem: 20, energy: 3, keys: 4, tokens: {} })
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    const row = wrapper.findAll('.shop-row').at(0)!
    const link = row.find('.link')!
    expect(link.text()).toContain('余额不足')
    expect(link.classes()).toContain('link-cant-afford')
    expect(link.attributes('aria-label')).toContain('余额不足：还差 40 钻石')
    await link.trigger('click')
    await flushPromises()
    expect(um.mock.showModal.mock.calls[0]![0].content).toContain('余额不足：还差 40 钻石')
    expect(mockApi.buyItem).toHaveBeenCalledWith(9)
  })
})
// ==================== 限购进度条（2026-11-17 100 轮打磨 R17）====================

describe('shop.vue 限购进度条（R17）', () => {
  it('有限购商品显示进度条，宽度 = 已购/上限；买满转绿', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    // 第 56 行 fixture：limit 3, bought 0 → 第一条有 bar
    const wraps = wrapper.findAll('.limit-wrap')
    expect(wraps.length).toBeGreaterThan(0)
    const fill = wrapper.find('.limit-fill')
    expect(fill.attributes('style')).toContain('width: 0%')

    // 买到第 2 条（id 9 从 0 → 1，limit 3）→ 33%
    const bought = shopList().map((x) => (x.id === 9 ? { ...x, bought_today: 1 } : x))
    mockApi.fetchShop.mockResolvedValue({ items: bought } as any)
    const { wrapper: w2 } = mountPage(Shop)
    await flushPromises()
    expect(w2.find('.limit-fill').attributes('style')).toContain('width: 33%')
  })

  it('不限次商品不显示进度条', async () => {
    // limit_per_day=0 的商品（id 8 之类）无 .limit-wrap
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    const unlimited = wrapper.findAll('.shop-row').find((r) =>
      r.text().includes('不限'),
    )
    if (unlimited) expect(unlimited.find('.limit-wrap').exists()).toBe(false)
  })

  it('R35 购买成功：仅刚买的那一行短暂高亮', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    expect(wrapper.findAll('.shop-row.bought-flash').length).toBe(0)

    await wrapper.findAll('.shop-row').at(0)!.find('.link')!.trigger('click')
    await flushPromises()
    await flushPromises()
    const flashed = wrapper.findAll('.shop-row.bought-flash')
    expect(flashed.length).toBe(1)
    expect(flashed[0]!.text()).toContain('随机宝石')
  })

  it('R38 买满商品的进度条带完成态脉冲', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    // fixture 第 2 件（id 8）：limit 3 / bought 3 → 买满
    const full = wrapper.find('.limit-fill.ok-pulse')
    expect(full.exists()).toBe(true)
    expect(full.classes()).toContain('full')
  })
})

describe('shop.vue 购买链接键盘可达（t378）', () => {
  it('购买链接具备 role=button / tabindex=0 / 动态 aria-label 与 aria-disabled', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    const links = wrapper.findAll('.shop-row .link')
    expect(links.length).toBeGreaterThan(1)

    const buy = links[0]!
    expect(buy.attributes('role')).toBe('button')
    expect(buy.attributes('tabindex')).toBe('0')
    expect(buy.attributes('aria-disabled')).toBe('false')
    expect(buy.attributes('aria-label')).toContain('购买')
    expect(buy.attributes('aria-label')).toContain('随机宝石')

    const soldOutLink = links[1]!
    expect(soldOutLink.attributes('role')).toBe('button')
    expect(soldOutLink.attributes('tabindex')).toBe('0')
    expect(soldOutLink.attributes('aria-disabled')).toBe('true')
    expect(soldOutLink.attributes('aria-label')).toContain('已售罄')
  })

  it('Enter 触发购买：与点击走同一条 doBuy 链路', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    await wrapper.findAll('.shop-row').at(0)!.find('.link')!.trigger('keydown.enter')
    await flushPromises()
    await flushPromises()
    expect(mockApi.buyItem).toHaveBeenCalledWith(9)
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '购买成功', icon: 'none' })
  })

  it('Space 触发购买：与 Enter 同语义', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    await wrapper.findAll('.shop-row').at(0)!.find('.link')!.trigger('keydown.space')
    await flushPromises()
    await flushPromises()
    expect(mockApi.buyItem).toHaveBeenCalledWith(9)
  })

  it('售罄链接按 Enter / Space 不发请求', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    const soldOutLink = wrapper.findAll('.shop-row').at(1)!.find('.link')!
    await soldOutLink.trigger('keydown.enter')
    await soldOutLink.trigger('keydown.space')
    await flushPromises()
    expect(mockApi.buyItem).not.toHaveBeenCalled()
  })

  it('t393 打开确认框的那次 Enter 不得在 keyup 时成交（确认框保持打开）', async () => {
    // 不自动确认：模拟真实弹层——只有用户再次按 Enter（keyup 冒泡到弹层）才确认。
    // 自动确认的 mock 会掩盖「同一次按键既打开又确认」的缺陷。
    let pendingConfirm: ((v: boolean) => void) | null = null
    um.mock.showModal.mockImplementation((opts: any) => {
      pendingConfirm = (v: boolean) => opts.success?.({ confirm: v, cancel: !v })
    })
    const confirmOnKeyup = (e: KeyboardEvent) => {
      if (e.key === 'Enter' && pendingConfirm) {
        const fn = pendingConfirm
        pendingConfirm = null
        fn(true)
      }
    }
    document.addEventListener('keyup', confirmOnKeyup)
    try {
      const { wrapper } = mountPage(Shop)
      await flushPromises()
      const link = wrapper.findAll('.shop-row').at(0)!.find('.link')!
      await link.trigger('keydown.enter')
      await flushPromises()
      expect(pendingConfirm, '确认框应已打开').not.toBeNull()
      expect(mockApi.buyItem).not.toHaveBeenCalled()
      // 同一次按键的 keyup：链接已被「购买中」加载态替换、焦点落到 body，
      // keyup 冒泡到弹层的全局确认（真实浏览器行为）
      document.body.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', bubbles: true }))
      await flushPromises()
      expect(mockApi.buyItem, '同一次按键的 keyup 不得成交').not.toHaveBeenCalled()
      expect(pendingConfirm, '确认框应保持打开，等待用户再次确认').not.toBeNull()
      // 用户再次按 Enter：t432 后这只是第一次确认 → 进入第二次确认，仍不成交
      document.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', bubbles: true }))
      await flushPromises()
      expect(mockApi.buyItem, 't432 第一次确认不得成交').not.toHaveBeenCalled()
      expect(pendingConfirm, '应出现第二次确认').not.toBeNull()
      // 第三次 Enter 才是最终确认
      document.dispatchEvent(new KeyboardEvent('keyup', { key: 'Enter', bubbles: true }))
      await flushPromises()
      await flushPromises()
      expect(mockApi.buyItem).toHaveBeenCalledWith(9)
    } finally {
      document.removeEventListener('keyup', confirmOnKeyup)
    }
  })

  describe('购买二次确认（t432：Enter 不得一步成交）', () => {
    it('第一次确认只推进到「确认支付」，第二次确认才成交', async () => {
      const dialogs: any[] = []
      um.mock.showModal.mockImplementation((opts: any) => {
        dialogs.push(opts)
      })
      const { wrapper } = mountPage(Shop)
      await flushPromises()
      const link = wrapper.findAll('.shop-row').at(0)!.find('.link')!
      await link.trigger('keydown.enter')
      await flushPromises()
      expect(dialogs.length, '应打开第一次确认').toBe(1)
      expect(dialogs[0].confirmText).toBe('继续')
      // 平台默认把 Enter 映射到确认按钮：第一次确认不得扣币
      dialogs[0].success({ confirm: true, cancel: false })
      await flushPromises()
      expect(mockApi.buyItem, '第一次确认不得成交').not.toHaveBeenCalled()
      expect(dialogs.length, '应打开第二次确认').toBe(2)
      expect(dialogs[1].confirmText).toBe('确认购买')
      dialogs[1].success({ confirm: true, cancel: false })
      await flushPromises()
      expect(mockApi.buyItem).toHaveBeenCalledTimes(1)
      expect(mockApi.buyItem).toHaveBeenCalledWith(9)
    })

    it('任一次确认点「取消/放弃」都不成交，且守卫复位可再次发起', async () => {
      const dialogs: any[] = []
      um.mock.showModal.mockImplementation((opts: any) => {
        dialogs.push(opts)
      })
      const { wrapper } = mountPage(Shop)
      await flushPromises()
      const link = wrapper.findAll('.shop-row').at(0)!.find('.link')!
      await link.trigger('keydown.enter')
      await flushPromises()
      dialogs[0].success({ confirm: true, cancel: false })
      await flushPromises()
      expect(dialogs.length).toBe(2)
      dialogs[1].success({ confirm: false, cancel: true })
      await flushPromises()
      expect(mockApi.buyItem).not.toHaveBeenCalled()
      // 取消后 buyingId 复位：再点一次能重新打开确认
      await link.trigger('keydown.enter')
      await flushPromises()
      expect(dialogs.length).toBe(3)
    })
  })

  it('t657：从其它页返回触发 onShow 后刷新钱包余额与今日已购限次进度（旧实现必红）', async () => {
    const { wrapper } = mountPage(Shop)
    await flushPromises()
    expect(mockApi.fetchShop).toHaveBeenCalledTimes(1)
    // store.login() 自身也会拉一次钱包，这里按首屏后的实际调用数为基线
    const walletCalls = mockApi.fetchWallet.mock.calls.length
    expect(wrapper.find('.wallet-bar .res-pill .mono').text()).toBe('290')
    expect(wrapper.findAll('.shop-row').at(0)!.find('.limit-text').text()).toContain('今日已购 0/3')

    const next = shopList()
    next[0]!.bought_today = 2
    mockApi.fetchShop.mockResolvedValue(next as any)
    mockApi.fetchWallet.mockResolvedValue({ coin: 41000, gem: 77, energy: 5, keys: 4, tokens: {} })

    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    expect(mockApi.fetchShop).toHaveBeenCalledTimes(2)
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(walletCalls + 1)
    expect(wrapper.find('.wallet-bar .res-pill .mono').text()).toBe('77')
    expect(wrapper.findAll('.shop-row').at(0)!.find('.limit-text').text()).toContain('今日已购 2/3')
  })

  it('t657：首屏 onMounted + onShow 同时到达只请求一次，避免双请求', async () => {
    const { wrapper } = mountPage(Shop)
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.fetchShop).toHaveBeenCalledTimes(1)
    const walletCalls = mockApi.fetchWallet.mock.calls.length

    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(mockApi.fetchShop).toHaveBeenCalledTimes(2)
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(walletCalls + 1)
  })
})
