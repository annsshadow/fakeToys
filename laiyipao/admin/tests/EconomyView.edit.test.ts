// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * #670/#671：商城改价/限购弹窗输入口径。
 * - #670 弹窗预填值必须与解析器同格式（coin:100, gem:5），只改金额即可保存；
 * - #671 漏填数量/清空限购不得被 Number('') 转成 0（免费/不限购）。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const fetchEconomy = vi.hoisted(() => vi.fn())
const fetchAdminOrders = vi.hoisted(() => vi.fn())
const exportOrdersCsv = vi.hoisted(() => vi.fn())
const updateShopItem = vi.hoisted(() => vi.fn())
const reorderShopItems = vi.hoisted(() => vi.fn())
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
function shopFixture(overrides: Row = {}): Row {
  return {
    id: 1,
    code: 'item',
    name: '测试商品',
    category: 'consumable',
    price: { coin: 100 },
    payload: {},
    limit_per_day: 1,
    sort_order: 1,
    enabled: true,
    ...overrides,
  }
}
async function mountEconomy(rows: Row[]) {
  fetchEconomy.mockResolvedValue({ flows: [], shop: rows })
  fetchAdminOrders.mockResolvedValue({ items: [], total: 0 })
  updateShopItem.mockResolvedValue({ item: {} })
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/economy', component: { template: '<div />' } }],
  })
  await router.push('/economy')
  await router.isReady()
  const wrapper = mount(EconomyView, { global: { plugins: [ElementPlus, router] } })
  await flushPromises()
  return wrapper
}
type Vm = { patchShop: (r: Row, field: string, label: string) => Promise<void> }

beforeEach(() => {
  vi.resetAllMocks()
})

describe('#670 改价弹窗预填与解析器同格式', () => {
  it('单币种：预填 coin:100，只把 100 改成 120 即提交 {coin:120}', async () => {
    const row = shopFixture({ price: { coin: 100 } })
    let seen: Record<string, unknown> | null = null
    box.prompt.mockImplementationOnce(async (_m: string, _t: string, opts: Record<string, unknown>) => {
      seen = opts
      return { value: String(opts.inputValue).replace('100', '120') }
    })
    const wrapper = await mountEconomy([row])
    await (wrapper.vm as unknown as Vm).patchShop(row, 'price', '价格')
    await flushPromises()
    expect(seen!.inputValue).toBe('coin:100')
    expect(updateShopItem).toHaveBeenCalledWith(1, { price: { coin: 120 } })
    wrapper.unmount()
  })

  it('多币种：预填 coin:100, gem:5，只改金币金额时未编辑币种保持原价；提示文案仍用中文标签', async () => {
    const row = shopFixture({ price: { coin: 100, gem: 5 } })
    let seen: Record<string, unknown> | null = null
    let msg = ''
    box.prompt.mockImplementationOnce(async (m: string, _t: string, opts: Record<string, unknown>) => {
      msg = m
      seen = opts
      return { value: String(opts.inputValue).replace('100', '120') }
    })
    const wrapper = await mountEconomy([row])
    await (wrapper.vm as unknown as Vm).patchShop(row, 'price', '价格')
    await flushPromises()
    expect(seen!.inputValue).toBe('coin:100, gem:5')
    expect(msg).toContain('金币:100、钻石:5')
    expect(updateShopItem).toHaveBeenCalledWith(1, { price: { coin: 120, gem: 5 } })
    wrapper.unmount()
  })

  it('零价与道具计价往返：coin:0 与 mastery_reset:2 可被原样识别并提交', async () => {
    const zero = shopFixture({ id: 1, price: { coin: 0 } })
    const item = shopFixture({ id: 2, price: { mastery_reset: 2 } })
    const seen: unknown[] = []
    box.prompt
      .mockImplementationOnce(async (_m: string, _t: string, opts: Record<string, unknown>) => { seen.push(opts.inputValue); return { value: String(opts.inputValue) } })
      .mockImplementationOnce(async (_m: string, _t: string, opts: Record<string, unknown>) => { seen.push(opts.inputValue); return { value: String(opts.inputValue).replace(':2', ':3') } })
    const wrapper = await mountEconomy([zero, item])
    const vm = wrapper.vm as unknown as Vm
    await vm.patchShop(zero, 'price', '价格')
    await flushPromises()
    await vm.patchShop(item, 'price', '价格')
    await flushPromises()
    expect(seen).toEqual(['coin:0', 'mastery_reset:2'])
    expect(updateShopItem).toHaveBeenNthCalledWith(1, 1, { price: { coin: 0 } })
    expect(updateShopItem).toHaveBeenNthCalledWith(2, 2, { price: { mastery_reset: 3 } })
    wrapper.unmount()
  })
})

describe('#671 漏填数量/清空限购不得保存成 0', () => {
  it('漏填价格数量：coin:、gem:3, coin:、coin:（空格）全部拒绝且零次写请求', async () => {
    const row = shopFixture({ price: { coin: 100 } })
    box.prompt
      .mockResolvedValueOnce({ value: 'coin:' })
      .mockResolvedValueOnce({ value: 'gem:3, coin:' })
      .mockResolvedValueOnce({ value: 'coin:   ' })
    const wrapper = await mountEconomy([row])
    const vm = wrapper.vm as unknown as Vm
    for (let i = 0; i < 3; i++) {
      await vm.patchShop(row, 'price', '价格')
      await flushPromises()
    }
    expect(updateShopItem).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('价格格式应为')
    wrapper.unmount()
  })

  it('显式 coin:0 才允许设置免费', async () => {
    const row = shopFixture({ price: { coin: 100 } })
    box.prompt.mockResolvedValueOnce({ value: 'coin:0' })
    const wrapper = await mountEconomy([row])
    await (wrapper.vm as unknown as Vm).patchShop(row, 'price', '价格')
    await flushPromises()
    expect(updateShopItem).toHaveBeenCalledWith(1, { price: { coin: 0 } })
    wrapper.unmount()
  })

  it('限购清空/纯空格拒绝提交；显式 0 才允许不限购，合法正整数正常保存', async () => {
    const row = shopFixture({ limit_per_day: 1 })
    box.prompt
      .mockResolvedValueOnce({ value: '' })
      .mockResolvedValueOnce({ value: '   ' })
      .mockResolvedValueOnce({ value: '0' })
      .mockResolvedValueOnce({ value: ' 3 ' })
    const wrapper = await mountEconomy([row])
    const vm = wrapper.vm as unknown as Vm
    await vm.patchShop(row, 'limit_per_day', '限购次数')
    await flushPromises()
    await vm.patchShop(row, 'limit_per_day', '限购次数')
    await flushPromises()
    expect(updateShopItem).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('限购须为非负整数')

    await vm.patchShop(row, 'limit_per_day', '限购次数')
    await flushPromises()
    expect(updateShopItem).toHaveBeenLastCalledWith(1, { limit_per_day: 0 })
    await vm.patchShop(row, 'limit_per_day', '限购次数')
    await flushPromises()
    expect(updateShopItem).toHaveBeenLastCalledWith(1, { limit_per_day: 3 })
    expect(updateShopItem).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })
})
