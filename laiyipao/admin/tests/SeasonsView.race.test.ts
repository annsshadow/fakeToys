// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * #668/#669：赛季管理刷新竞态与改期草稿基线。
 * - #668 刷新后未编辑的草稿必须跟随最新服务端日期；保存只提交变动字段；
 * - #669 旧列表响应（成功/失败）晚到不得覆盖保存后的最新启停状态或加载态。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus, { ElMessage } from 'element-plus'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { SeasonView } from '@/api'

const fetchSeasons = vi.hoisted(() => vi.fn())
const updateSeason = vi.hoisted(() => vi.fn())

vi.mock('@/api', () => ({ fetchSeasons, updateSeason }))

import SeasonsView from '@/views/SeasonsView.vue'

function season(over: Partial<SeasonView> = {}): SeasonView {
  return {
    id: 1,
    code: 'S1',
    name: '第一赛季',
    starts_on: '2026-05-01T00:00:00Z',
    ends_on: '2026-05-31T00:00:00Z',
    enabled: true,
    ...over,
  }
}
function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => { resolve = res; reject = rej })
  return { promise, resolve, reject }
}
function buttonByText(wrapper: ReturnType<typeof mount>, text: string) {
  const btn = wrapper.findAll('button').find((b) => b.text() === text)
  expect(btn, '找不到按钮 ' + text).toBeTruthy()
  return btn!
}
async function mountSeasons() {
  const wrapper = mount(SeasonsView, { global: { plugins: [ElementPlus] } })
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  vi.clearAllMocks()
  updateSeason.mockResolvedValue({ item: season() })
})
afterEach(() => {
  vi.restoreAllMocks()
})

describe('#668 改期草稿跟随刷新后的服务端基线', () => {
  it('刷新后无本地编辑的草稿同步最新日期；只改结束日不会把开始日改回旧值', async () => {
    fetchSeasons
      .mockResolvedValueOnce({ items: [season()] })
      .mockResolvedValue({ items: [season({ starts_on: '2026-05-04T00:00:00Z', ends_on: '2026-06-15T00:00:00Z' })] })
    const wrapper = await mountSeasons()
    const vm = wrapper.vm as unknown as {
      rows: SeasonView[]
      draftFor: (r: SeasonView) => { starts_on: string; ends_on: string }
      saveDates: (r: SeasonView) => Promise<void>
    }
    expect(vm.draftFor(vm.rows[0])).toEqual({ starts_on: '2026-05-01', ends_on: '2026-05-31' })

    await buttonByText(wrapper, '刷新').trigger('click')
    await flushPromises()
    expect(vm.rows[0].starts_on.slice(0, 10)).toBe('2026-05-04')
    const d = vm.draftFor(vm.rows[0])
    expect(d.starts_on).toBe('2026-05-04')
    expect(d.ends_on).toBe('2026-06-15')

    d.ends_on = '2026-06-30'
    await vm.saveDates(vm.rows[0])
    await flushPromises()
    expect(updateSeason).toHaveBeenCalledTimes(1)
    expect(updateSeason).toHaveBeenCalledWith(1, { starts_on: '2026-05-04', ends_on: '2026-06-30' })
    wrapper.unmount()
  })

  it('本地有未保存修改且服务端基线未变：刷新保留本地输入', async () => {
    fetchSeasons.mockResolvedValue({ items: [season()] })
    const wrapper = await mountSeasons()
    const vm = wrapper.vm as unknown as {
      rows: SeasonView[]
      draftFor: (r: SeasonView) => { starts_on: string; ends_on: string }
      saveDates: (r: SeasonView) => Promise<void>
    }
    vm.draftFor(vm.rows[0]).ends_on = '2026-06-20'
    await buttonByText(wrapper, '刷新').trigger('click')
    await flushPromises()
    const d = vm.draftFor(vm.rows[0])
    expect(d.starts_on).toBe('2026-05-01')
    expect(d.ends_on).toBe('2026-06-20')
    await vm.saveDates(vm.rows[0])
    await flushPromises()
    expect(updateSeason).toHaveBeenCalledWith(1, { starts_on: '2026-05-01', ends_on: '2026-06-20' })
    wrapper.unmount()
  })

  it('本地有未保存修改且服务端基线已变：提示冲突、采用最新开始日并保留本地结束日', async () => {
    const warn = vi.spyOn(ElMessage, 'warning').mockImplementation((() => undefined) as unknown as typeof ElMessage.warning)
    fetchSeasons
      .mockResolvedValueOnce({ items: [season()] })
      .mockResolvedValue({ items: [season({ starts_on: '2026-05-04T00:00:00Z', ends_on: '2026-06-15T00:00:00Z' })] })
    const wrapper = await mountSeasons()
    const vm = wrapper.vm as unknown as {
      rows: SeasonView[]
      draftFor: (r: SeasonView) => { starts_on: string; ends_on: string }
      saveDates: (r: SeasonView) => Promise<void>
    }
    vm.draftFor(vm.rows[0]).ends_on = '2026-06-20'
    await buttonByText(wrapper, '刷新').trigger('click')
    await flushPromises()
    expect(warn).toHaveBeenCalledTimes(1)
    const d = vm.draftFor(vm.rows[0])
    expect(d.starts_on).toBe('2026-05-04')
    expect(d.ends_on).toBe('2026-06-20')
    await vm.saveDates(vm.rows[0])
    await flushPromises()
    expect(updateSeason).toHaveBeenCalledWith(1, { starts_on: '2026-05-04', ends_on: '2026-06-20' })
    wrapper.unmount()
  })

  it('日期未改动时保存仍按最新基线提交两端日期', async () => {
    fetchSeasons.mockResolvedValue({ items: [season()] })
    const wrapper = await mountSeasons()
    const vm = wrapper.vm as unknown as { rows: SeasonView[]; saveDates: (r: SeasonView) => Promise<void> }
    await vm.saveDates(vm.rows[0])
    await flushPromises()
    expect(updateSeason).toHaveBeenCalledWith(1, { starts_on: '2026-05-01', ends_on: '2026-05-31' })
    wrapper.unmount()
  })
})

describe('#669 列表加载只认最新一轮', () => {
  it('B（保存后重载）先返回停用状态，旧请求 A 晚成功不得把状态改回启用', async () => {
    const dA = deferred<{ items: SeasonView[] }>()
    const dB = deferred<{ items: SeasonView[] }>()
    fetchSeasons
      .mockResolvedValueOnce({ items: [season({ enabled: true })] })
      .mockReturnValueOnce(dA.promise)
      .mockReturnValueOnce(dB.promise)
    updateSeason.mockResolvedValue({ item: season({ enabled: false }) })
    const wrapper = await mountSeasons()
    const vm = wrapper.vm as unknown as {
      rows: SeasonView[]
      loading: boolean
      loadError: string
      toggleEnabled: (r: SeasonView) => Promise<void>
    }
    await buttonByText(wrapper, '刷新').trigger('click')
    await flushPromises()
    expect(fetchSeasons).toHaveBeenCalledTimes(2)

    const toggling = vm.toggleEnabled(vm.rows[0])
    await flushPromises()
    expect(updateSeason).toHaveBeenCalledWith(1, { enabled: false })
    expect(fetchSeasons).toHaveBeenCalledTimes(3)

    dB.resolve({ items: [season({ enabled: false, ends_on: '2026-06-10T00:00:00Z' })] })
    await flushPromises()
    await toggling
    expect(vm.rows[0].enabled).toBe(false)
    expect(vm.rows[0].ends_on.slice(0, 10)).toBe('2026-06-10')
    expect(vm.loading).toBe(false)

    dA.resolve({ items: [season({ enabled: true, ends_on: '2026-05-31T00:00:00Z' })] })
    await flushPromises()
    expect(vm.rows[0].enabled).toBe(false)
    expect(vm.rows[0].ends_on.slice(0, 10)).toBe('2026-06-10')
    expect(vm.loading).toBe(false)
    expect(vm.loadError).toBe('')
    wrapper.unmount()
  })

  it('B 成功后旧请求 A 晚失败：不写旧错误、不弹错误提示、不覆盖数据', async () => {
    const dA = deferred<{ items: SeasonView[] }>()
    const dB = deferred<{ items: SeasonView[] }>()
    fetchSeasons
      .mockResolvedValueOnce({ items: [season({ enabled: true })] })
      .mockReturnValueOnce(dA.promise)
      .mockReturnValueOnce(dB.promise)
    const errSpy = vi.spyOn(ElMessage, 'error').mockImplementation((() => undefined) as unknown as typeof ElMessage.error)
    const wrapper = await mountSeasons()
    const vm = wrapper.vm as unknown as {
      rows: SeasonView[]
      loading: boolean
      loadError: string
      toggleEnabled: (r: SeasonView) => Promise<void>
    }
    await buttonByText(wrapper, '刷新').trigger('click')
    await flushPromises()
    const toggling = vm.toggleEnabled(vm.rows[0])
    await flushPromises()
    dB.resolve({ items: [season({ enabled: false })] })
    await flushPromises()
    await toggling
    expect(vm.rows[0].enabled).toBe(false)

    dA.reject(new Error('旧请求失败'))
    await flushPromises()
    expect(vm.rows[0].enabled).toBe(false)
    expect(vm.loadError).toBe('')
    expect(errSpy).not.toHaveBeenCalled()
    expect(vm.loading).toBe(false)
    wrapper.unmount()
  })

  it('A 先完成但 B 仍在进行：A 的结果被丢弃且不得提前解除 loading', async () => {
    const dA = deferred<{ items: SeasonView[] }>()
    const dB = deferred<{ items: SeasonView[] }>()
    fetchSeasons
      .mockResolvedValueOnce({ items: [season({ name: '初始', enabled: true })] })
      .mockReturnValueOnce(dA.promise)
      .mockReturnValueOnce(dB.promise)
    const wrapper = await mountSeasons()
    const vm = wrapper.vm as unknown as {
      rows: SeasonView[]
      loading: boolean
      toggleEnabled: (r: SeasonView) => Promise<void>
    }
    await buttonByText(wrapper, '刷新').trigger('click')
    await flushPromises()
    const toggling = vm.toggleEnabled(vm.rows[0])
    await flushPromises()

    dA.resolve({ items: [season({ name: '旧A快照', enabled: true })] })
    await flushPromises()
    expect(vm.rows[0].name).toBe('初始')
    expect(vm.loading).toBe(true)

    dB.resolve({ items: [season({ name: '最新B', enabled: false })] })
    await flushPromises()
    await toggling
    expect(vm.rows[0].name).toBe('最新B')
    expect(vm.rows[0].enabled).toBe(false)
    expect(vm.loading).toBe(false)
    wrapper.unmount()
  })
})
