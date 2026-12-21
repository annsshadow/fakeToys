// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * EconomyView.vue 测试。
 *
 * 经济页核心是通胀监控（净流入聚合）与商城项编辑的价格/文本分支。
 * netFlow 的累加（首现 ?? 0 与续加）、flowTone 三档、
 * patchShop 对 price/limit/stock 转 Number 而 name 保留字符串的分支逐一锁定。
 *
 * ───────────────────────────────────────────────────────────────────────────
 * 2026-10-21：fixture 换成了**服务端真实形状**（`service.AdminEconomyResp` /
 * `service.AdminShopItemView`），并且补了「上架/下架」这条新入口的用例。
 *
 * 此前 `num()` 这个「什么都往里塞」的兜底被测得很细（数字字符串、NaN、null），
 * 而它服务的其实是**服务端根本不会发的形状**。现在类型是真的，
 * 兜底可以删了 —— 判据也随之换成「真实字段算对了没有」。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'
import { ApiError } from '@/api/client'

const fetchEconomy = vi.hoisted(() => vi.fn())
const fetchAdminOrders = vi.hoisted(() => vi.fn())
const exportOrdersCsv = vi.hoisted(() => vi.fn())
const updateShopItem = vi.hoisted(() => vi.fn())
const reorderShopItems = vi.hoisted(() => vi.fn())
const currentShopCategories = new Map<number, string>()
let currentShopRows: Row[] = []
const box = vi.hoisted(() => ({ prompt: vi.fn(), confirm: vi.fn() }))

vi.mock('@/api', () => ({
  fetchEconomy,
  fetchAdminOrders,
  exportOrdersCsv,
  updateShopItem,
  reorderShopItems,
}))
vi.mock('element-plus', async (importOriginal) => {
  const mod = await importOriginal<typeof import('element-plus')>()
  return { ...mod, ElMessageBox: box }
})

import EconomyView from '@/views/EconomyView.vue'

type Row = Record<string, unknown>

/** 与 service.AdminShopItemView 一致。 */
function shopFixture(overrides: Row = {}): Row {
  return {
    id: 1,
    code: 'energy_bottle',
    name: '体力瓶',
    category: 'consumable',
    price: { coin: 100 },
    payload: { energy: 5 },
    limit_per_day: 0,
    sort_order: 1,
    enabled: true,
    ...overrides,
  }
}

async function mountEconomy(flows: Row[] = [], shop: Row[] = [], orders: Row[] = []) {
  currentShopCategories.clear()
  currentShopRows = shop
  for (const row of shop) currentShopCategories.set(Number(row.id), String(row.category ?? 'unknown'))
  fetchEconomy.mockImplementation(async () => ({ flows, shop: currentShopRows }))
  fetchAdminOrders.mockResolvedValue({ items: orders, total: orders.length })
  // 玩家列是 el-link（第 48 轮），点击跳转用户页 —— 必须注入真实 router
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/economy', component: { template: '<div />' } },
      { path: '/admin/users', component: { template: '<div />' } },
    ],
  })
  await router.push('/economy')
  await router.isReady()
  lastRouter = router
  const wrapper = mount(EconomyView, { global: { plugins: [ElementPlus, router] } })
  await flushPromises()
  return wrapper
}

let lastRouter: ReturnType<typeof createRouter> | null = null

beforeEach(() => {
  // reset 而不是 clear：clear 只清调用记录，不清 mockResolvedValueOnce 队列；
  // 前序用例若提前断言失败，未消费的 once 会串到后续用例（实测踩过）。
  vi.resetAllMocks()
  // t84：mock 像 server t68 一样拒绝跨分类 ids，避免「发了整组 ids」的假绿。
  reorderShopItems.mockImplementation((ids: number[]) => {
    const cats = new Set(ids.map((id) => currentShopCategories.get(id) ?? 'unknown'))
    if (cats.size !== 1 || cats.has('unknown')) {
      return Promise.reject(new ApiError(400, 'bad_input', 'ids must be one category'))
    }
    const category = [...cats][0]!
    return Promise.resolve({ category, ids, sort_orders: ids.map((_, i) => (i + 1) * 10) })
  })
})

describe('EconomyView 通胀监控', () => {
  it('净流入聚合：同币种累加、四种货币卡齐全', async () => {
    // netFlow 读服务端 AdminEconomy 流水行的 `delta`（SUM）与 `currency`。
    // ⚠️ 第 112 轮前读的是 `amount`（不存在的字段）→ 恒 0，通胀监控形同虚设。
    const wrapper = await mountEconomy(
      [
        { currency: 'coin', delta: 150, count: 3, reason: 'battle_loot' },
        { currency: 'coin', delta: -200, count: 0, reason: 'mystery_reason' },
        { currency: 'gem', delta: 500, count: 2, reason: 'shop' },
        { currency: 'energy', delta: 0, count: 0, reason: 'signin' },
      ],
      [],
    )
    const text = wrapper.text()
    // coin: 150 - 200 = -50；gem: +500；energy: 0；keys: 无数据 → 0
    expect(text).toContain('-50')
    expect(text).toContain('+500')
    // 四张卡都渲染（keys 兜底 0）
    for (const label of ['金币净流入', '钻石净流入', '体力净流入', '钥匙净流入']) {
      expect(text).toContain(label)
    }
    // gem > 0 提示贬值；coin < 0 / energy 0 / keys 无 → 健康
    expect(text).toContain('在贬值，考虑回收')
    expect(text).toContain('健康')
    wrapper.unmount()
  })

  // 第 112 轮守卫：净流入 KPI 必须真的等于 Σ delta。
  // 若有人把字段读回 `amount`（修前 bug），delta=500 的 gem 卡会显示 0/健康，
  // 这条断言直接红。
  it('净流入 KPI = Σ delta（而非恒 0）', async () => {
    const wrapper = await mountEconomy(
      [{ currency: 'coin', delta: 300, count: 1, reason: 'battle_loot' }],
      [],
    )
    const coinCard = wrapper.text()
    expect(coinCard).toContain('+300')
    expect(coinCard).toContain('在贬值，考虑回收') // 300 > 0
    wrapper.unmount()
  })

  it('flowTone 三档直测：正→warning，零→info，负→success', async () => {
    const wrapper = await mountEconomy()
    const vm = wrapper.vm as unknown as { flowTone: (n: number) => string }
    expect(vm.flowTone(1)).toBe('warning')
    expect(vm.flowTone(0)).toBe('info')
    expect(vm.flowTone(-1)).toBe('success')
    wrapper.unmount()
  })

  it('操作列按钮（改价/限购/改名/上下架）逐个点击：按服务端形状解析提交（第 113 轮）', async () => {
    const row = shopFixture()
    updateShopItem.mockResolvedValue({ item: {} })
    box.prompt
      .mockResolvedValueOnce({ value: 'coin:120' }) // 改价 → 对象
      .mockResolvedValueOnce({ value: '3' }) // 限购 → 非负整数
      .mockResolvedValueOnce({ value: '超级体力瓶' }) // 改名 → 字符串
    const wrapper = await mountEconomy([], [row])
    const buttons = wrapper.findAll('.el-table__row')[0].findAll('button')
    expect(buttons.map((b) => b.text())).toEqual(['复制', '改价', '限购', '改名', '下架', '上移', '下移'])

    await buttons.find((b) => b.text() === '改价')!.trigger('click')
    await flushPromises()
    expect(updateShopItem).toHaveBeenLastCalledWith(1, { price: { coin: 120 } })

    await buttons.find((b) => b.text() === '限购')!.trigger('click')
    await flushPromises()
    expect(updateShopItem).toHaveBeenLastCalledWith(1, { limit_per_day: 3 })

    await buttons.find((b) => b.text() === '改名')!.trigger('click')
    await flushPromises()
    expect(updateShopItem).toHaveBeenLastCalledWith(1, { name: '超级体力瓶' })
    wrapper.unmount()
  })

  it('流水表：来源中文映射与未知回退、人均分母为零显示 —（第 112 轮：读 delta/count）', async () => {
    const wrapper = await mountEconomy(
      [
        { currency: 'coin', delta: 150, count: 3, reason: 'battle_loot' },
        { currency: 'gem', delta: 500, count: 2, reason: 'mystery_reason' },
        { currency: 'energy', delta: 0, count: 0, reason: 'signin' },
      ],
      [],
    )
    const rows = wrapper.findAll('.el-table__row')
    expect(rows[0].text()).toContain('战斗掉落')
    expect(rows[0].text()).toContain('50.0') // 150/3 人均单笔
    expect(rows[0].text()).toContain('150') // 总量列 = delta
    expect(rows[0].text()).toContain('3') // 笔数 = count
    expect(rows[1].text()).toContain('mystery_reason') // 未知来源回退原文
    expect(rows[1].text()).toContain('250.0') // 500/2
    expect(rows[2].text()).toContain('—') // 0 笔 → 无人均
    wrapper.unmount()
  })
})

describe('EconomyView 商城编辑', () => {
  it('改价：「coin:120, gem:5」解析成 map 提交（第 113 轮：不再发裸数字）', async () => {
    const row = shopFixture()
    updateShopItem.mockResolvedValueOnce({ item: { id: 1, updated: ['price'] } })
    box.prompt.mockResolvedValueOnce({ value: 'coin:120, gem:5' })
    const wrapper = await mountEconomy([], [row])
    const vm = wrapper.vm as unknown as {
      patchShop: (r: Row, field: string, label: string) => Promise<void>
    }
    await vm.patchShop(row, 'price', '价格')
    await flushPromises()

    // 关键：price 必须提交成对象（服务端 JSONB 是 map[string]int，
    // 玩家 Buy 按 map 读；裸数字落库会让该商品购买链路永久 500）
    expect(updateShopItem).toHaveBeenCalledWith(1, { price: { coin: 120, gem: 5 } })
    // 保存后整页重拉（响应只有 {id,updated}，旧数据 assign 没意义）
    expect(fetchEconomy).toHaveBeenCalledTimes(2)
    expect(document.body.textContent).toContain('已保存')
    wrapper.unmount()
  })

  it('改价：裸数字/未知货币/负数全部拒绝提交', async () => {
    const row = shopFixture()
    const wrapper = await mountEconomy([], [row])
    const vm = wrapper.vm as unknown as {
      patchShop: (r: Row, field: string, label: string) => Promise<void>
    }
    for (const bad of ['120', 'cino:5', 'coin:-3']) {
      box.prompt.mockResolvedValueOnce({ value: bad })
      await vm.patchShop(row, 'price', '价格')
      await flushPromises()
      expect(document.body.textContent).toContain('价格格式应为')
    }
    expect(updateShopItem).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('限购走 limit_per_day 键（服务端白名单），非法值拒绝；改名保留字符串', async () => {
    const row = shopFixture({ id: 2, name: '改名前' })
    updateShopItem.mockResolvedValue({ item: {} })
    box.prompt
      .mockResolvedValueOnce({ value: '3' }) // limit_per_day
      .mockResolvedValueOnce({ value: 'abc' }) // 非法
      .mockResolvedValueOnce({ value: '新名字' }) // name
    const wrapper = await mountEconomy([], [row])
    const vm = wrapper.vm as unknown as {
      patchShop: (r: Row, field: string, label: string) => Promise<void>
    }
    await vm.patchShop(row, 'limit_per_day', '限购次数')
    await flushPromises()
    expect(updateShopItem).toHaveBeenLastCalledWith(2, { limit_per_day: 3 })

    await vm.patchShop(row, 'limit_per_day', '限购次数')
    await flushPromises()
    expect(document.body.textContent).toContain('限购须为非负整数')
    expect(updateShopItem).toHaveBeenCalledTimes(1) // 非法值没提交

    await vm.patchShop(row, 'name', '名称')
    await flushPromises()
    expect(updateShopItem).toHaveBeenLastCalledWith(2, { name: '新名字' })
    wrapper.unmount()
  })

  it('弹窗取消：不提交', async () => {
    box.prompt.mockRejectedValueOnce('cancel')
    const wrapper = await mountEconomy([], [shopFixture()])
    const vm = wrapper.vm as unknown as {
      patchShop: (r: Row, field: string, label: string) => Promise<void>
    }
    await vm.patchShop(shopFixture(), 'price', '价格')
    await flushPromises()
    expect(updateShopItem).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('商城表渲染：价格 map / 限购 limit_per_day / 上架 enabled（第 112 轮服务端真实形状）', async () => {
    const wrapper = await mountEconomy(
      [],
      [
        shopFixture(),
        shopFixture({ id: 2, name: '', price: { gem: 20, coin: 5 }, limit_per_day: 5, enabled: false }),
      ],
    )
    const text = wrapper.text()
    // 价格 map 渲染成「金币:100」「钻石:20、金币:5」，不再是 num(object)=0
    expect(text).toContain('金币:100')
    expect(text).toContain('钻石:20')
    expect(text).toContain('金币:5')
    // 限购：0 → 不限；5 → 5
    expect(text).toContain('不限')
    expect(text).toContain('5')
    expect(text).not.toContain('null')
    const rows = wrapper.findAll('.el-table__row')
    expect(rows[0].find('.el-tag--success').exists()).toBe(true) // enabled=true 上架
    expect(rows[1].find('.el-tag--info').exists()).toBe(true) // enabled=false 未上架
    wrapper.unmount()
  })

  /**
   * 2026-10-21（P5-5）：上架/下架是**新增**的入口 ——
   * 服务端 `PUT /admin/shop/:id` 早就支持 `enabled`，后台一直没有入口，
   * 于是「临时下架一个出问题的商品」运营根本做不到。
   *
   * 下架是破坏性动作（玩家立刻买不到），所以必须二次确认：
   * 取消 → 不提交；确认 → 提交 `enabled: false`。
   */
  it('下架商品：先二次确认，确认后提交 enabled=false', async () => {
    const row = shopFixture({ enabled: true })
    updateShopItem.mockResolvedValue({ item: { id: 1, updated: ['enabled'] } })
    box.confirm.mockResolvedValue('ok')
    const wrapper = await mountEconomy([], [row])
    const btn = wrapper.findAll('.el-table__row')[0].findAll('button').find((b) => b.text() === '下架')
    expect(btn, '找不到「下架」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()
    expect(box.confirm).toHaveBeenCalled()
    expect(updateShopItem).toHaveBeenCalledWith(1, { enabled: false })
    wrapper.unmount()
  })

  it('下架商品：确认框取消则不提交', async () => {
    const row = shopFixture({ enabled: true })
    box.confirm.mockRejectedValue('cancel')
    const wrapper = await mountEconomy([], [row])
    const btn = wrapper.findAll('.el-table__row')[0].findAll('button').find((b) => b.text() === '下架')
    await btn!.trigger('click')
    await flushPromises()
    expect(updateShopItem).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('未上架商品显示「上架」按钮，提交 enabled=true', async () => {
    const row = shopFixture({ enabled: false })
    updateShopItem.mockResolvedValue({ item: { id: 1, updated: ['enabled'] } })
    box.confirm.mockResolvedValue('ok')
    const wrapper = await mountEconomy([], [row])
    const btn = wrapper.findAll('.el-table__row')[0].findAll('button').find((b) => b.text() === '上架')
    expect(btn, '找不到「上架」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()
    expect(updateShopItem).toHaveBeenCalledWith(1, { enabled: true })
    wrapper.unmount()
  })

  it('加载失败：弹出错误消息', async () => {
    fetchEconomy.mockRejectedValueOnce(new Error('经济服务不可用'))
    const wrapper = mount(EconomyView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    expect(document.body.textContent).toContain('经济数据加载失败：经济服务不可用')
    wrapper.unmount()
  })
})

describe('EconomyView 订单 CSV 导出（新一轮第 40 轮）', () => {
  it('点击导出 CSV：按当前筛选参数调用接口并触发下载', async () => {
    const wrapper = await mountEconomy()
    exportOrdersCsv.mockResolvedValue(new Blob(['\uFEFFid,status\n1,paid\n']))

    // 设置筛选条件（状态 + 日期范围），再点导出
    const selects = wrapper.findAllComponents({ name: 'ElSelect' })
    await selects[0].vm.$emit('update:modelValue', 'paid')
    const pickers = wrapper.findAllComponents({ name: 'ElDatePicker' })
    await pickers[0].vm.$emit('update:modelValue', ['2026-10-01', '2026-10-31'])
    await flushPromises()

    const btn = wrapper.findAll('button').find((b) => b.text() === '导出 CSV')
    expect(btn, '找不到「导出 CSV」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(exportOrdersCsv).toHaveBeenCalledWith({
      status: 'paid',
      date_from: '2026-10-01',
      // 服务端 date_to=YYYY-MM-DD 已由 queryTimeEnd +1 天含当天整天，前端不再重复 +1
      date_to: '2026-10-31',
    })
    expect(document.body.textContent).toContain('已导出')
    wrapper.unmount()
  })

  it('无筛选条件时导出参数为 undefined', async () => {
    const wrapper = await mountEconomy()
    exportOrdersCsv.mockResolvedValue(new Blob(['\uFEFFid,status\n1,paid\n']))

    const btn = wrapper.findAll('button').find((b) => b.text() === '导出 CSV')
    await btn!.trigger('click')
    await flushPromises()

    expect(exportOrdersCsv).toHaveBeenCalledWith({
      status: undefined,
      date_from: undefined,
      date_to: undefined,
    })
    wrapper.unmount()
  })

  it('导出提示条数来自 CSV 全量数据行，而非当前页列表长度（第54轮）', async () => {
    // 当前页只有 1 条订单，但导出接口是全量筛选（CSV 含 3 行数据）；
    // 提示必须报真实导出的 3 条，旧实现用 orders.value.length 会误报 1 条。
    const wrapper = await mountEconomy([], [], [{ id: 1 }])
    exportOrdersCsv.mockResolvedValue(
      new Blob(['\uFEFFid,status\n1,paid\n2,paid\n3,refunded\n']),
    )

    const btn = wrapper.findAll('button').find((b) => b.text() === '导出 CSV')
    await btn!.trigger('click')
    await flushPromises()

    expect(document.body.textContent).toContain('已导出 3 条订单')
    wrapper.unmount()
  })

  it('导出失败：弹出错误消息', async () => {
    const wrapper = await mountEconomy()
    exportOrdersCsv.mockRejectedValueOnce(new Error('导出服务不可用'))

    const btn = wrapper.findAll('button').find((b) => b.text() === '导出 CSV')
    await btn!.trigger('click')
    await flushPromises()

    expect(document.body.textContent).toContain('导出失败：导出服务不可用')
    wrapper.unmount()
  })
})

describe('EconomyView 订单玩家跳转用户详情（第 48 轮）', () => {
  function orderFixture(userId: number, nickname: string): Row {
    return {
      id: 1,
      user_id: userId,
      nickname,
      order_no: 'NO1',
      sku: 'gem_pack',
      amount: 600,
      status: 'paid',
      provider: 'mock',
      created_at: '2026-01-01T00:00:00Z',
      delivered_at: null,
    }
  }

  it('点击玩家昵称：跳转 /admin/users 并携带 user_id', async () => {
    const wrapper = await mountEconomy([], [], [orderFixture(9, '订单玩家')])
    const link = wrapper.find('.el-table \.el-button.is-link')
    expect(link.exists(), '找不到玩家列链接').toBe(true)
    expect(link.text()).toBe('订单玩家')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('9')
    wrapper.unmount()
  })

  it('无昵称的订单显示占位符「—」，不渲染可点击链接', async () => {
    const wrapper = await mountEconomy([], [], [orderFixture(3, '')])
    expect(wrapper.find('.el-table \.el-button.is-link').exists()).toBe(false)
    expect(wrapper.text()).toContain('—')
    wrapper.unmount()
  })
})

describe('EconomyView 商城商品排序（第 62 轮）', () => {
  function shopRow(id: number, sortOrder: number): Row {
    return shopFixture({ id, sort_order: sortOrder })
  }

  it('点击「上移」：与前一商品交换 sort_order 并重新加载', async () => {
    const wrapper = await mountEconomy([], [
      shopRow(1, 1),
      shopRow(2, 2),
      shopRow(3, 3),
    ])
    reorderShopItems.mockResolvedValue({ category: 'consumable', ids: [2, 1, 3], sort_orders: [10, 20, 30] })

    // 第二行点「上移」
    const rows = wrapper.findAll('.el-table__row')
    const btns = rows[1].findAll('button')
    await btns.find((b) => b.text() === '上移')!.trigger('click')
    await flushPromises()

    // t80：一次原子重排，body 是新顺序的整组 id。
    expect(reorderShopItems).toHaveBeenCalledTimes(1)
    expect(reorderShopItems).toHaveBeenCalledWith([2, 1, 3])
    expect(updateShopItem).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('排序已更新')
    wrapper.unmount()
  })

  it('第一行「上移」禁用，最后一行「下移」禁用', async () => {
    const wrapper = await mountEconomy([], [
      shopRow(1, 1),
      shopRow(2, 2),
    ])
    const rows = wrapper.findAll('.el-table__row')
    const firstBtns = rows[0].findAll('button')
    expect(firstBtns.find((b) => b.text() === '上移')!.attributes('disabled')).toBeDefined()
    const lastBtns = rows[1].findAll('button')
    expect(lastBtns.find((b) => b.text() === '下移')!.attributes('disabled')).toBeDefined()
    wrapper.unmount()
  })

  it('多分类商城：只在本分类内重排，首尾按分类判定（t84）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const row = (id: number, sortOrder: number, category: string) =>
      shopFixture({ id, sort_order: sortOrder, category })
    // 交错展示：currency/boost 各两项，表格不是按分类聚在一起的。
    const wrapper = await mountEconomy([], [
      row(1, 1, 'currency'),
      row(2, 2, 'boost'),
      row(3, 3, 'currency'),
      row(4, 4, 'boost'),
    ])
    const rows = wrapper.findAll('.el-table__row')
    const rowIds = () => wrapper.findAll('.el-table__row').map((r) => Number(r.findAll('td')[0]!.text().match(/\d+/)?.[0]))
    const setReloadOrder = (ids: number[]) => {
      const byId = new Map(currentShopRows.map((r) => [Number(r.id), r]))
      currentShopRows = ids.map((id) => byId.get(id)!)
    }
    const upOf = (i: number) => rows[i].findAll('button').find((b) => b.text() === '上移')!
    const downOf = (i: number) => rows[i].findAll('button').find((b) => b.text() === '下移')!
    expect(upOf(0).attributes('disabled'), 'currency 首项上移禁用').toBeDefined()
    expect(downOf(0).attributes('disabled'), 'currency 首项下移可用').toBeUndefined()
    expect(upOf(1).attributes('disabled'), 'boost 首项上移禁用').toBeDefined()
    expect(downOf(1).attributes('disabled'), 'boost 首项下移可用').toBeUndefined()
    expect(upOf(2).attributes('disabled'), 'currency 末项上移可用').toBeUndefined()
    expect(downOf(2).attributes('disabled'), 'currency 末项下移禁用').toBeDefined()
    expect(upOf(3).attributes('disabled'), 'boost 末项上移可用').toBeUndefined()
    expect(downOf(3).attributes('disabled'), 'boost 末项下移禁用').toBeDefined()

    reorderShopItems.mockImplementationOnce(async (ids: number[]) => {
      setReloadOrder([3, 2, 1, 4])
      return { category: 'currency', ids, sort_orders: ids.map((_, i) => (i + 1) * 10) }
    })
    await upOf(2).trigger('click')
    await flushPromises()
    expect(reorderShopItems, 'currency 重排只含本分类 id').toHaveBeenLastCalledWith([3, 1])
    expect(rowIds(), '重拉后表格应展示 currency 新顺序').toEqual([3, 2, 1, 4])
    expect(document.body.textContent).toContain('排序已更新')
    expect(document.body.textContent).not.toContain('排序参数无效')

    reorderShopItems.mockImplementationOnce(async (ids: number[]) => {
      setReloadOrder([3, 4, 1, 2])
      return { category: 'boost', ids, sort_orders: ids.map((_, i) => (i + 1) * 10) }
    })
    const rows2 = wrapper.findAll('.el-table__row')
    await rows2[3].findAll('button').find((b) => b.text() === '上移')!.trigger('click')
    await flushPromises()
    expect(reorderShopItems, 'boost 重排只含本分类 id').toHaveBeenLastCalledWith([4, 2])
    expect(reorderShopItems).toHaveBeenCalledTimes(2)
    expect(document.body.textContent).not.toContain('排序参数无效')
    wrapper.unmount()
  })
})

describe('EconomyView 订单渠道筛选（第 67 轮）', () => {
  it('选择渠道后 fetchAdminOrders 携带 provider，清空后不带', async () => {
    const wrapper = await mountEconomy()
    const vm = wrapper.vm as unknown as { orderProvider: string }
    vm.orderProvider = 'apple'

    await wrapper.findAll('button').find((b) => b.text() === '查询')!.trigger('click')
    await flushPromises()
    expect(fetchAdminOrders).toHaveBeenLastCalledWith(
      50,
      0,
      expect.objectContaining({ provider: 'apple' }),
    )

    vm.orderProvider = ''
    await wrapper.findAll('button').find((b) => b.text() === '查询')!.trigger('click')
    await flushPromises()
    expect(fetchAdminOrders).toHaveBeenLastCalledWith(
      50,
      0,
      expect.objectContaining({ provider: undefined }),
    )
    wrapper.unmount()
  })
})

describe('EconomyView 复制订单号（第 89 轮）', () => {
  function orderFixture(userId: number, nickname: string): Row {
    return {
      id: 1,
      user_id: userId,
      nickname,
      order_no: 'NO1',
      sku: 'gem_pack',
      amount: 600,
      status: 'paid',
      provider: 'mock',
      created_at: '2026-01-01T00:00:00Z',
      delivered_at: null,
    }
  }

  it('点击订单行「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountEconomy([], [], [orderFixture(9, '订单玩家')])
    const copyBtn = wrapper.findAll('.el-table__row')[0].findAll('button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到订单号复制按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('NO1')
    expect(document.body.textContent).toContain('订单号已复制')
    wrapper.unmount()
  })
})

describe('EconomyView 复制商城商品 ID（第 97 轮）', () => {
  it('点击商城商品行「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountEconomy([], [shopFixture({ id: 55 })])
    const copyBtn = wrapper.findAll('.el-table__row')[0].findAll('button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到商品 ID 复制按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('55')
    expect(document.body.textContent).toContain('已复制商品 ID 55')
    wrapper.unmount()
  })
})
describe('EconomyView 订单筛选竞态（第 67 轮）', () => {
  it('旧筛选慢响应后到不得覆盖新筛选结果', async () => {
    function deferred() {
      let resolve!: (value: unknown) => void
      const promise = new Promise<unknown>((r) => { resolve = r })
      return { promise, resolve }
    }
    const wrapper = await mountEconomy()
    const vm = wrapper.vm as unknown as { orderProvider: string; applyOrderFilter: () => void }
    const base = { id: 1, user_id: 1, nickname: '', sku: 'x', amount: 1, status: 'paid', provider: 'mock', created_at: '2026-01-01T00:00:00Z', delivered_at: null }
    const oldOrder = { ...base, id: 1, nickname: '旧筛选玩家', order_no: 'OLD1' }
    const newOrder = { ...base, id: 2, nickname: '新筛选玩家', order_no: 'NEW2' }
    const dOld = deferred()
    const dNew = deferred()
    fetchAdminOrders.mockReset()
      .mockReturnValueOnce(dOld.promise)
      .mockReturnValueOnce(dNew.promise)
    vm.orderProvider = 'apple'
    vm.applyOrderFilter()
    vm.orderProvider = 'google'
    vm.applyOrderFilter()
    dNew.resolve({ items: [newOrder], total: 1 })
    await flushPromises()
    dOld.resolve({ items: [oldOrder], total: 1 })
    await flushPromises()
    const text = wrapper.text()
    expect(text, '页面应展示新筛选结果').toContain('NEW2')
    expect(text, '旧筛选慢响应不得覆盖新结果').not.toContain('OLD1')
    wrapper.unmount()
  })
})

describe('EconomyView 经济数据加载竞态（第 91 轮）', () => {
  it('写后重拉与返回刷新重叠：迟到旧快照不得覆盖新数据', async () => {
    function deferred() {
      let resolve!: (value: unknown) => void
      const promise = new Promise<unknown>((r) => { resolve = r })
      return { promise, resolve }
    }
    const wrapper = await mountEconomy([], [shopFixture({ id: 1, name: '初始商品' })])
    const vm = wrapper.vm as unknown as { load: () => Promise<void> }
    const dOld = deferred()
    const dNew = deferred()
    fetchEconomy.mockReset()
      .mockReturnValueOnce(dOld.promise)
      .mockReturnValueOnce(dNew.promise)
    // 第一次 load 在途（商城写后整页重拉），切走再切回触发第二次
    void vm.load()
    void vm.load()
    dNew.resolve({ flows: [], shop: [shopFixture({ id: 2, name: '新快照商品' })] })
    await flushPromises()
    dOld.resolve({ flows: [], shop: [shopFixture({ id: 1, name: '旧快照商品' })] })
    await flushPromises()
    const text = wrapper.text()
    expect(text, '页面应展示最新快照').toContain('新快照商品')
    expect(text, '迟到的旧快照不得覆盖新数据').not.toContain('旧快照商品')
    wrapper.unmount()
  })
})

describe('EconomyView 加载失败不得伪装成空态（t242）', () => {
  it('经济数据拉取失败：DOM 里保留错误原文与重试入口，重试请求次数 +1', async () => {
    fetchEconomy.mockRejectedValueOnce(new Error('经济服务不可用'))
    const wrapper = await mountEconomy()

    expect(wrapper.text(), '失败时必须留下可读错误，而不是只剩空态').toContain('商城与流水加载失败')
    expect(wrapper.text()).toContain('经济服务不可用')
    const retry = wrapper.findAll('button').find((b) => b.text() === '重试')
    expect(retry, '失败态必须提供重试入口').toBeTruthy()

    await retry!.trigger('click')
    await flushPromises()
    expect(fetchEconomy).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })
})

describe('EconomyView 只读账号的函数级写守卫（t250）', () => {
  it('模板隐藏之外：直接调用改价/排序/上下架都不发请求', async () => {
    box.prompt.mockResolvedValueOnce({ value: '5' })
    box.confirm.mockResolvedValue(undefined)
    fetchEconomy.mockResolvedValue({
      flows: [],
      shop: [shopFixture({ id: 1, sort_order: 1 }), shopFixture({ id: 2, sort_order: 2 })],
    })
    fetchAdminOrders.mockResolvedValue({ items: [], total: 0 })
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: '/economy', component: { template: '<div />' } }],
    })
    await router.push('/economy')
    await router.isReady()
    const wrapper = mount(EconomyView, {
      global: {
        plugins: [ElementPlus, router],
        provide: {
          [ADMIN_ROLE_KEY]: {
            role: ref('readonly'),
            name: ref('只读账号'),
            isReadonly: computed(() => true),
          },
        },
      },
    })
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      shop: Row[]
      patchShop: (r: Row, field: string, label: string) => Promise<void>
      moveShopItem: (r: Row, dir: -1 | 1) => Promise<void>
      toggleOnSale: (r: Row) => Promise<void>
    }

    await vm.patchShop(vm.shop[0], 'limit_per_day', '限购次数')
    await vm.moveShopItem(vm.shop[0], 1)
    await vm.toggleOnSale(vm.shop[0])
    await flushPromises()

    expect(updateShopItem, '只读账号不得改商城数据').not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('EconomyView 商城排序写失败恢复（t47/t80）', () => {
  function shopRow(id: number, sortOrder: number): Row {
    return shopFixture({ id, sort_order: sortOrder })
  }

  it('原子重排写失败：重拉列表对齐真库，且不报成功（t47/t80）', async () => {
    const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2)])
    reorderShopItems.mockRejectedValueOnce(new Error('sort_order 冲突'))

    const rows = wrapper.findAll('.el-table__row')
    const successBefore = (document.body.textContent?.match(/排序已更新/g) ?? []).length
    await rows[1].findAll('button').find((b) => b.text() === '上移')!.trigger('click')
    await flushPromises()

    expect(reorderShopItems, 't80：一次原子重排取代两次 PUT').toHaveBeenCalledTimes(1)
    expect(reorderShopItems).toHaveBeenCalledWith([2, 1])
    expect(updateShopItem, '原子重排不得再走单条 PUT').not.toHaveBeenCalled()
    expect(fetchEconomy, '写失败后必须重拉，表格不能停在乐观旧值').toHaveBeenCalledTimes(2)
    expect(document.body.textContent).toContain('排序失败：sort_order 冲突')
    expect((document.body.textContent?.match(/排序已更新/g) ?? []).length, '写失败不得报成功').toBe(successBefore)
    wrapper.unmount()
  })
})
describe('EconomyView 商城排序在途守卫与提示时序（t64/t80）', () => {
  function shopRow(id: number, sortOrder: number): Row {
    return shopFixture({ id, sort_order: sortOrder })
  }

  it('排序请求在途时再次触发被忽略，只发一次原子重排（t64/t80）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2), shopRow(3, 3)])
    let resolveFirst: ((value: unknown) => void) | undefined
    reorderShopItems.mockImplementation(() => new Promise((resolve) => { resolveFirst = resolve }))
    const rows = wrapper.findAll('.el-table__row')
    const upBtn = rows[1].findAll('button').find((b) => b.text() === '上移')!
    await upBtn.trigger('click')
    await flushPromises()
    expect(upBtn.attributes('disabled'), '在途时排序按钮应禁用').toBeDefined()
    expect(reorderShopItems).toHaveBeenCalledTimes(1)
    expect(reorderShopItems).toHaveBeenCalledWith([2, 1, 3])

    // 绕过 disabled 直接调用写路径，函数级守卫也必须挡住。
    const vm = wrapper.vm as unknown as { moveShopItem: (row: Row, dir: -1 | 1) => Promise<void> }
    await vm.moveShopItem(shopRow(3, 3), -1)
    await flushPromises()
    expect(reorderShopItems, '在途时不得发起第二次重排').toHaveBeenCalledTimes(1)

    resolveFirst?.({ category: 'consumable', ids: [2, 1, 3], sort_orders: [10, 20, 30] })
    await flushPromises()
    expect(reorderShopItems, '守卫解除后仍只保留首次请求').toHaveBeenCalledTimes(1)
    expect(upBtn.attributes('disabled'), '完成后按钮恢复').toBeUndefined()
    wrapper.unmount()
  })

  it('成功提示在重拉完成后才出现（t64/t80）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2)])
    reorderShopItems.mockResolvedValue({ category: 'consumable', ids: [2, 1], sort_orders: [10, 20] })
    let resolveReload: ((value: unknown) => void) | undefined
    fetchEconomy.mockReturnValueOnce(new Promise((resolve) => { resolveReload = resolve }))
    const upBtn = wrapper.findAll('.el-table__row')[1].findAll('button').find((b) => b.text() === '上移')!
    await upBtn.trigger('click')
    await flushPromises()
    expect(reorderShopItems).toHaveBeenCalledTimes(1)
    expect(document.body.textContent, '重拉未完成时不能先报成功').not.toContain('排序已更新')

    resolveReload?.({ flows: [], shop: [shopRow(2, 1), shopRow(1, 2)] })
    await flushPromises()
    expect(document.body.textContent).toContain('排序已更新')
    wrapper.unmount()
  })

  it('写成功但重拉失败时给出明确的部分失败信息（t64/t80）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2)])
    reorderShopItems.mockResolvedValue({ category: 'consumable', ids: [2, 1], sort_orders: [10, 20] })
    fetchEconomy.mockRejectedValueOnce(new Error('网络断了'))
    const upBtn = wrapper.findAll('.el-table__row')[1].findAll('button').find((b) => b.text() === '上移')!
    await upBtn.trigger('click')
    await flushPromises()
    expect(document.body.textContent).not.toContain('排序已更新')
    expect(document.body.textContent).toContain('排序请求已成功，但刷新最新列表失败')
    expect(document.body.textContent).toContain('网络断了')
    wrapper.unmount()
  })
})

describe('EconomyView 原子重排契约与错误分因（t80）', () => {
  function shopRow(id: number, sortOrder: number): Row {
    return shopFixture({ id, sort_order: sortOrder })
  }

  async function clickUp(wrapper: Awaited<ReturnType<typeof mountEconomy>>) {
    const rows = wrapper.findAll('.el-table__row')
    await rows[1].findAll('button').find((b) => b.text() === '上移')!.trigger('click')
    await flushPromises()
  }

  it('成功：一次 PUT，body 为新顺序 ids，响应字段来自 server 契约', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2), shopRow(3, 3)])
    const resp = { category: 'consumable', ids: [2, 1, 3], sort_orders: [10, 20, 30] }
    reorderShopItems.mockResolvedValue(resp)
    await clickUp(wrapper)
    expect(reorderShopItems).toHaveBeenCalledTimes(1)
    expect(reorderShopItems).toHaveBeenCalledWith([2, 1, 3])
    expect(updateShopItem).not.toHaveBeenCalled()
    expect(fetchEconomy).toHaveBeenCalledTimes(2)
    expect(document.body.textContent).toContain('排序已更新')
    wrapper.unmount()
  })

  const errorCases: Array<{ name: string; error: Error; message: string }> = [
    { name: '404 not_found', error: new ApiError(404, 'not_found', 'shop item not found'), message: '目标商品已不存在，请刷新列表后重试' },
    { name: '400 bad_input', error: new ApiError(400, 'bad_input', 'ids must be unique'), message: '排序参数无效，请刷新列表后重试' },
    { name: '400 bad_json', error: new ApiError(400, 'bad_json', 'invalid json'), message: '排序请求格式有误，请刷新列表后重试' },
    { name: '网络失败', error: new ApiError(0, 'network_error', '无法连接后端服务：断网'), message: '无法连接后端服务' },
  ]
  for (const c of errorCases) {
    it(c.name + '：给出可读原因并保留重拉（t80）', async () => {
      document.querySelectorAll('.el-message').forEach((el) => el.remove())
      const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2)])
      reorderShopItems.mockRejectedValueOnce(c.error)
      await clickUp(wrapper)
      expect(document.body.textContent).toContain('排序失败：')
      expect(document.body.textContent).toContain(c.message)
      expect(fetchEconomy, '失败后仍要重拉确认真库顺序').toHaveBeenCalledTimes(2)
      wrapper.unmount()
    })
  }

  it('排序失败且重拉也失败：两条信息都说清，不误报成功（t65 观察①）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2)])
    reorderShopItems.mockRejectedValueOnce(new Error('排序冲突'))
    fetchEconomy.mockRejectedValueOnce(new Error('刷新断网'))
    await clickUp(wrapper)
    expect(document.body.textContent).not.toContain('排序已更新')
    expect(document.body.textContent).toContain('排序失败')
    expect(document.body.textContent).toContain('排序失败，且刷新最新列表失败')
    expect(document.body.textContent).toContain('排序冲突')
    expect(document.body.textContent).toContain('刷新断网')
    wrapper.unmount()
  })

  it('loadSeq 抢先返回时不把取消误报成「未知错误」（t65 观察③）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountEconomy([], [shopRow(1, 1), shopRow(2, 2)])
    reorderShopItems.mockResolvedValue({ category: 'consumable', ids: [2, 1], sort_orders: [10, 20] })
    let resolveReload: ((value: unknown) => void) | undefined
    fetchEconomy.mockReturnValueOnce(new Promise((resolve) => { resolveReload = resolve }))
    const vm = wrapper.vm as unknown as {
      moveShopItem: (row: Row, dir: -1 | 1) => Promise<void>
      load: (silent?: boolean) => Promise<boolean>
      shop: Row[]
    }
    const move = vm.moveShopItem(vm.shop[1], -1)
    await flushPromises()
    const preempted = vm.load(true)
    await flushPromises()
    expect(await preempted, '新 load 应正常完成').toBe(true)
    resolveReload?.({ flows: [], shop: [shopRow(2, 1), shopRow(1, 2)] })
    await move
    await flushPromises()
    expect(document.body.textContent).toContain('并发刷新已取消')
    expect(document.body.textContent, '抢占不是错误，不得显示占位文案').not.toContain('未知错误')
    wrapper.unmount()
  })
})
