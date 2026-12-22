// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * SeasonsView.vue 测试（t376）。
 *
 * 钉住四件可证伪的事：
 *  1. 请求体一致 —— 启停提交 `{enabled}`，改期提交截断到业务日的 `{starts_on, ends_on}`；
 *  2. 400 冲突不误标成功 —— 服务端拒绝启用第二个赛季时只弹可读错误；
 *  3. readonly 隐藏写操作 —— 操作列不渲染，且即便直接调方法也不提交；
 *  4. 日期按 RFC3339 前 10 位截断显示，不被本地时区挪动。
 *
 * 文件路径有意放在 tests/src/views/ 下：verify 命令用
 * `npx vitest run src/views/SeasonsView` 按路径子串过滤，只有让测试文件路径
 * 同时含 `src/views/SeasonsView` 才会被收集（include 仍是 tests 下的 test 文件）。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'

const fetchSeasons = vi.hoisted(() => vi.fn())
const updateSeason = vi.hoisted(() => vi.fn())
const messageSuccess = vi.hoisted(() => vi.fn())
const messageError = vi.hoisted(() => vi.fn())

vi.mock('@/api', () => ({ fetchSeasons, updateSeason }))
vi.mock('element-plus', async (importOriginal) => {
  const mod = await importOriginal<typeof import('element-plus')>()
  return { ...mod, ElMessage: { success: messageSuccess, error: messageError } }
})

import SeasonsView from '@/views/SeasonsView.vue'

type Row = Record<string, unknown>

/** 与 service.Season 一致：time.Time 序列化成 RFC3339 串。 */
function seasonFixture(overrides: Row = {}): Row {
  return {
    id: 1,
    code: 's2026q1',
    name: '春季赛季',
    starts_on: '2026-01-01T00:00:00Z',
    ends_on: '2026-01-31T00:00:00Z',
    enabled: false,
    ...overrides,
  }
}

async function mountView(seasons: Row[] = [], readonly = false) {
  fetchSeasons.mockResolvedValue({ items: seasons })
  const wrapper = mount(SeasonsView, {
    global: {
      plugins: [ElementPlus],
      provide: readonly
        ? {
            [ADMIN_ROLE_KEY]: {
              role: ref('readonly'),
              name: ref('只读账号'),
              isReadonly: computed(() => true),
            },
          }
        : {},
    },
  })
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  // reset 而不是 clear：清掉 mockResolvedValueOnce 队列，避免前序用例串味。
  vi.resetAllMocks()
})

describe('SeasonsView 请求体一致', () => {
  it('启停：Popconfirm 确认后提交 enabled 布尔值并成功重拉', async () => {
    updateSeason.mockResolvedValue({ item: seasonFixture({ enabled: true }) })
    const wrapper = await mountView([seasonFixture({ enabled: false })])
    const pop = wrapper.findComponent({ name: 'ElPopconfirm' })
    expect(pop.exists(), '找不到启停的 Popconfirm').toBe(true)
    // emit confirm 等价于用户在浮层点「确定」，绕过 jsdom 里 teleport 的浮层渲染。
    pop.vm.$emit('confirm')
    await flushPromises()
    expect(updateSeason).toHaveBeenCalledWith(1, { enabled: true })
    expect(messageSuccess).toHaveBeenCalled()
    // 成功路径必须重拉整页（而非 Object.assign 本地行）。
    expect(fetchSeasons).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })

  it('改期：提交截断到业务日的 starts_on/ends_on，不带多余字段', async () => {
    updateSeason.mockResolvedValue({ item: seasonFixture() })
    const wrapper = await mountView([seasonFixture()])
    const vm = wrapper.vm as unknown as {
      saveDates: (r: Row) => Promise<void>
      rows: Row[]
    }
    await vm.saveDates(vm.rows[0]!)
    await flushPromises()
    // 草稿由 dayText(RFC3339) 初始化 → 只有 YYYY-MM-DD，无时间部分。
    expect(updateSeason).toHaveBeenCalledWith(1, {
      starts_on: '2026-01-01',
      ends_on: '2026-01-31',
    })
    wrapper.unmount()
  })

  it('日期按 RFC3339 前 10 位显示，不被本地时区挪动', async () => {
    const wrapper = await mountView([seasonFixture()])
    expect(wrapper.text()).toContain('2026-01-01')
    expect(wrapper.text()).toContain('2026-01-31')
    expect(wrapper.text()).not.toContain('T00:00:00Z')
    wrapper.unmount()
  })
})

describe('SeasonsView 错误与只读守卫', () => {
  it('400 启用冲突：只弹可读错误，绝不误标成功', async () => {
    // 服务端把「已存在另一个启用赛季」翻成 400；这里模拟 api 层 reject。
    updateSeason.mockRejectedValue(new Error('已存在另一个启用赛季，请先停用它'))
    const wrapper = await mountView([seasonFixture({ enabled: false })])
    const pop = wrapper.findComponent({ name: 'ElPopconfirm' })
    pop.vm.$emit('confirm')
    await flushPromises()
    expect(messageSuccess, '400 冲突不得弹成功提示').not.toHaveBeenCalled()
    expect(messageError).toHaveBeenCalled()
    expect(messageError.mock.calls[0]![0]).toContain('已存在另一个启用赛季')
    wrapper.unmount()
  })

  it('readonly：操作列不渲染，且直接调写方法也不提交', async () => {
    updateSeason.mockResolvedValue({ item: seasonFixture() })
    const wrapper = await mountView([seasonFixture()], true)
    expect(wrapper.findAll('button').some((b) => b.text() === '保存日期')).toBe(false)
    expect(wrapper.findAll('button').some((b) => b.text() === '启用')).toBe(false)
    expect(wrapper.findComponent({ name: 'ElPopconfirm' }).exists()).toBe(false)
    const vm = wrapper.vm as unknown as {
      toggleEnabled: (r: Row) => Promise<void>
      saveDates: (r: Row) => Promise<void>
      rows: Row[]
    }
    await vm.toggleEnabled(vm.rows[0]!)
    await vm.saveDates(vm.rows[0]!)
    await flushPromises()
    expect(updateSeason, '只读账号不得写赛季').not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('加载失败：错误条常驻可重试，空数据给可读空态', async () => {
    fetchSeasons.mockRejectedValueOnce(new Error('boom'))
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('赛季数据加载失败：boom')
    expect(messageError).toHaveBeenCalled()
    const retry = wrapper.findAll('button').find((b) => b.text().includes('重试'))
    expect(retry).toBeTruthy()
    fetchSeasons.mockResolvedValueOnce({ items: [] })
    await retry!.trigger('click')
    await flushPromises()
    expect(fetchSeasons).toHaveBeenCalledTimes(2)
    expect(wrapper.text()).not.toContain('赛季数据加载失败')
    expect(wrapper.text()).toContain('还没有赛季')
    wrapper.unmount()
  })
})

describe('SeasonsView 改期日期先后即时校验（t54）', () => {
  it('结束日早于开始日：即时提示含当前起止值，且不发 PUT', async () => {
    updateSeason.mockResolvedValue({ item: seasonFixture() })
    const wrapper = await mountView([seasonFixture()])
    const vm = wrapper.vm as unknown as {
      drafts: Record<number, { starts_on: string; ends_on: string }>
      rows: Row[]
      saveDates: (r: Row) => Promise<void>
    }
    const draft = vm.drafts[1]!
    draft.starts_on = '2026-03-31'
    draft.ends_on = '2026-03-01'
    await flushPromises()
    expect(wrapper.find('.date-order-error').text(), '日期改错时应立刻在行内提示')
      .toContain('结束日 2026-03-01 不能早于开始日 2026-03-31')
    await vm.saveDates(vm.rows[0]!)
    await flushPromises()
    expect(updateSeason, '先后颠倒不得发送到服务端').not.toHaveBeenCalled()
    expect(
      messageError.mock.calls.some(([m]) =>
        String(m).includes('结束日 2026-03-01 不能早于开始日 2026-03-31'),
      ),
      '错误提示必须带上当前起止值，运营不用猜哪一行填错',
    ).toBe(true)
    wrapper.unmount()
  })
})

describe('SeasonsView 合法改期边界常驻用例（t55 观察）', () => {
  it('同日 / 跨月 / 跨年均不误报，且提交原值（t55）', async () => {
    updateSeason.mockResolvedValue({ item: seasonFixture() })
    const cases: Array<[string, string]> = [
      ['2026-03-01', '2026-03-01'],
      ['2026-01-31', '2026-02-01'],
      ['2026-12-31', '2027-01-01'],
    ]
    for (const [startsOn, endsOn] of cases) {
      const wrapper = await mountView([seasonFixture()])
      const vm = wrapper.vm as unknown as {
        drafts: Record<number, { starts_on: string; ends_on: string }>
        rows: Row[]
        saveDates: (r: Row) => Promise<void>
      }
      vm.drafts[1]!.starts_on = startsOn
      vm.drafts[1]!.ends_on = endsOn
      await flushPromises()
      expect(wrapper.find('.date-order-error').exists(), `${startsOn}~${endsOn} 不应误报先后颠倒`).toBe(false)
      await vm.saveDates(vm.rows[0]!)
      await flushPromises()
      expect(updateSeason).toHaveBeenLastCalledWith(1, { starts_on: startsOn, ends_on: endsOn })
      wrapper.unmount()
    }
    expect(updateSeason).toHaveBeenCalledTimes(3)
    expect(messageError, '合法日期不应触发错误提示').not.toHaveBeenCalled()
  })
})
