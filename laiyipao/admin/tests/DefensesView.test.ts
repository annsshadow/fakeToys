// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DefensesView.vue 测试。
 *
 * 防线值守页的价值全在异常识别：极端胜率（>98% 或 <2%）且样本量 ≥3
 * 才值得人工抽查。filter 的早退（样本不足）与 || 的两侧、
 * winRate/rateTone 的零样本保护都必须被数据覆盖到。
 *
 * ───────────────────────────────────────────────────────────────────────────
 * 2026-10-21：fixture 换成了**服务端真实形状**。
 *
 * 此前 fixture 用 `user_id`（服务端给的是 `owner_id` + `owner_name`），
 * 于是「属主」列在测试里是绿的、在线上是空的 —— 测的从来不是线上那个形状。
 * 现在 fixture 与 `service.AdminDefenseView` 一致，字段名拼错**编译期就会红**。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'

const fetchDefenses = vi.hoisted(() => vi.fn())
const fetchAdminDefenseChallenges = vi.hoisted(() => vi.fn())
const deleteDefense = vi.hoisted(() => vi.fn())
const box = vi.hoisted(() => ({ confirm: vi.fn(), alert: vi.fn(), prompt: vi.fn() }))

vi.mock('@/api', () => ({
  fetchDefenses,
  fetchAdminDefenseChallenges,
  deleteDefense,
}))
vi.mock('element-plus', async (importOriginal) => {
  const mod = await importOriginal<typeof import('element-plus')>()
  return { ...mod, ElMessageBox: box }
})

import DefensesView from '@/views/DefensesView.vue'

/** 与 service.AdminDefenseView 一致（2026-10-21）。 */
function defenseFixture(overrides: Record<string, unknown> = {}) {
  return {
    id: 1,
    owner_id: 9,
    owner_name: '铁壁玩家',
    name: '铁壁',
    power: 8000,
    element_coverage: 4,
    mastery_done: 6,
    wins: 50,
    losses: 50,
    shielded_until: '',
    snapshot_hash: 'hash0123456789abcdef',
    updated_at: '2026-01-15T12:00:00Z',
    ...overrides,
  }
}

/** 属主列是 el-link（第 50 轮），点击跳转用户页 —— 必须注入真实 router。 */
let lastRouter: ReturnType<typeof createRouter> | null = null

async function makeRouter() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/defenses', component: { template: '<div />' } },
      { path: '/admin/users', component: { template: '<div />' } },
    ],
  })
  await router.push('/defenses')
  await router.isReady()
  lastRouter = router
  return router
}

async function mountDefenses(
  items: Array<Record<string, unknown>> = [],
  total = items.length,
  opts: { readonly?: boolean } = {},
) {
  fetchDefenses.mockResolvedValue({ items, total })
  const router = await makeRouter()
  const wrapper = mount(DefensesView, {
    global: {
      plugins: [ElementPlus, router],
      ...(opts.readonly
        ? {
            provide: {
              [ADMIN_ROLE_KEY]: {
                role: ref('readonly'),
                name: ref('只读账号'),
                isReadonly: computed(() => true),
              },
            },
          }
        : {}),
    },
  })
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  vi.clearAllMocks()
})

describe('DefensesView 异常胜率识别', () => {
  it('全 100% / 全 0% 且样本 ≥3 的防线被点名；正常与样本不足的不误伤', async () => {
    const wrapper = await mountDefenses([
      defenseFixture({ id: 1, wins: 100, losses: 0 }), // 100% → 异常
      defenseFixture({ id: 2, wins: 0, losses: 50 }), // 0% → 异常
      defenseFixture({ id: 3, wins: 90, losses: 10 }), // 90% → 正常区间（但色阶 warning）
      defenseFixture({ id: 4, wins: 1, losses: 1 }), // 样本 2 < 3 → 过滤早退
      defenseFixture({ id: 5, wins: 0, losses: 0 }), // 零样本 → 早退
    ])
    expect(wrapper.text()).toContain('2 条防线胜率异常（接近 100% 或 0%）')

    const rows = wrapper.findAll('.el-table__row')
    expect(rows[0].find('.el-tag--danger').exists()).toBe(true)
    expect(rows[1].find('.el-tag--danger').exists()).toBe(true)
    expect(rows[2].find('.el-tag--danger').exists()).toBe(false)
    expect(rows[2].find('.el-tag--warning').exists()).toBe(true)
    wrapper.unmount()
  })

  it('无异常防线时不渲染告警条', async () => {
    const wrapper = await mountDefenses([defenseFixture({ wins: 50, losses: 50 })])
    expect(wrapper.text()).not.toContain('条防线胜率异常')
    wrapper.unmount()
  })

  it('winRate / rateTone 的零样本与区间边界', async () => {
    const wrapper = await mountDefenses([
      defenseFixture({ id: 1, wins: 0, losses: 0 }), // 零样本
      defenseFixture({ id: 2, wins: 60, losses: 40 }), // 0.6 → success
      defenseFixture({ id: 3, wins: 76, losses: 24 }), // 0.76 → warning
    ])
    const rows = wrapper.findAll('.el-table__row')
    expect(rows[0].text()).toContain('—')
    expect(rows[0].find('.el-tag--info').exists()).toBe(true)
    expect(rows[1].find('.el-tag--success').exists()).toBe(true)
    expect(rows[2].find('.el-tag--warning').exists()).toBe(true)
    wrapper.unmount()
  })
})

describe('DefensesView 渲染细节', () => {
  /**
   * 2026-10-21（P2-2）：这两列此前**恒空**，而测试是绿的 ——
   * 因为 fixture 用了前端自己编的字段名。
   *
   * 现在断言的是「服务端给的字段真的显示出来了」：
   * 属主读 `owner_id`/`owner_name`，快照哈希读 `snapshot_hash`。
   */
  it('属主与快照哈希两列不再是空的（P2-2）', async () => {
    const wrapper = await mountDefenses([defenseFixture()])
    const text = wrapper.text()
    expect(text).toContain('铁壁玩家') // owner_name
    expect(text).toContain('9') // owner_id
    expect(text).toContain('hash0123456789ab…') // snapshot_hash 截断 16 位
    wrapper.unmount()
  })

  it('防线名 / 战力 / 元素覆盖 / 专精点 都取真实字段', async () => {
    const wrapper = await mountDefenses([defenseFixture()])
    const text = wrapper.text()
    expect(text).toContain('铁壁')
    expect(text).toContain('8000')
    expect(text).toContain('4/5')
    expect(text).toContain('6')
    wrapper.unmount()
  })

  it('空名回退「（未命名）」；空快照哈希显示「—」', async () => {
    const wrapper = await mountDefenses([
      defenseFixture({ id: 1, name: '', snapshot_hash: '' }),
    ])
    const text = wrapper.text()
    expect(text).toContain('（未命名）')
    expect(text).toContain('—')
    wrapper.unmount()
  })

  it('刷新按钮重新拉取（带 limit/offset）', async () => {
    const wrapper = await mountDefenses()
    expect(fetchDefenses).toHaveBeenCalledTimes(1)
    await wrapper.findAll('button').find((b) => b.text() === '刷新')!.trigger('click')
    await flushPromises()
    expect(fetchDefenses).toHaveBeenCalledTimes(2)
    // 2026-10-21（P2-6）：防线列表分页了 —— limit/offset 一起发。
    // 此前固定 limit=100 且**没有** offset，于是第 101 条起不可达。
    // 2026-10-31（新一轮第 19 轮）：第三个参数是筛选对象（无筛选时全 undefined）。
    expect(fetchDefenses).toHaveBeenLastCalledWith(50, 0, { keyword: undefined, owner_id: undefined })
    wrapper.unmount()
  })

  it('加载失败：弹出错误消息', async () => {
    fetchDefenses.mockRejectedValueOnce(new Error('防线服务超时'))
    const router = await makeRouter()
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()
    expect(document.body.textContent).toContain('防线加载失败：防线服务超时')
    wrapper.unmount()
  })
})

describe('DefensesView 属主跳转用户详情（第 50 轮）', () => {
  it('点击属主昵称：跳转 /admin/users 并携带 owner_id', async () => {
    const wrapper = await mountDefenses([defenseFixture({ owner_id: 9, owner_name: '铁壁玩家' })])
    const link = wrapper.find('.el-table \.el-button.is-link')
    expect(link.exists(), '找不到属主列链接').toBe(true)
    expect(link.text()).toBe('铁壁玩家')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('9')
    wrapper.unmount()
  })

  it('无属主昵称时显示「—」，不渲染可点击链接', async () => {
    const wrapper = await mountDefenses([defenseFixture({ owner_name: '' })])
    expect(wrapper.find('.el-table \.el-button.is-link').exists()).toBe(false)
    expect(wrapper.text()).toContain('—')
    wrapper.unmount()
  })
})

describe('DefensesView 挑战记录挑战者跳转用户详情（第 65 轮）', () => {
  function challengeFixture(overrides: Record<string, unknown> = {}): Record<string, unknown> {
    return {
      id: 1,
      defense_id: 1,
      defense_name: '铁壁',
      challenger_id: 7,
      challenger_nickname: '挑战者甲',
      won: false,
      duration_ms: 12000,
      hp_left_pct: 40,
      loot: { coin: 100 },
      created_at: '2026-01-01T00:00:00Z',
      ...overrides,
    }
  }

  async function openChallenges(wrapper: Awaited<ReturnType<typeof mountDefenses>>) {
    const vm = wrapper.vm as unknown as { openChallenges: () => void }
    vm.openChallenges()
    await flushPromises()
    return wrapper
  }

  it('点击挑战者昵称：跳转 /admin/users 并携带 challenger_id', async () => {
    fetchAdminDefenseChallenges.mockResolvedValue({ items: [challengeFixture()], total: 1 })
    const wrapper = await mountDefenses([defenseFixture()])
    await openChallenges(wrapper)

    const link = wrapper.find('.el-dialog \.el-button.is-link')
    expect(link.exists(), '找不到挑战者列链接').toBe(true)
    expect(link.text()).toBe('挑战者甲')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('7')
    wrapper.unmount()
  })

  it('无昵称的挑战者显示「—」，不渲染可点击链接', async () => {
    fetchAdminDefenseChallenges.mockResolvedValue({
      items: [challengeFixture({ challenger_nickname: '' })],
      total: 1,
    })
    const wrapper = await mountDefenses([defenseFixture()])
    await openChallenges(wrapper)

    expect(wrapper.find('.el-dialog \.el-button.is-link').exists()).toBe(false)
    expect(wrapper.text()).toContain('—')
    wrapper.unmount()
  })
})

describe('DefensesView 护盾剩余显示（第 81 轮）', () => {
  it('有护盾显示剩余时长，无护盾显示「无」', async () => {
    const future = new Date(Date.now() + 5 * 3600 * 1000).toISOString()
    const wrapper = await mountDefenses([
      defenseFixture({ id: 1, shielded_until: future }),
      defenseFixture({ id: 2, shielded_until: '' }),
    ])
    const text = wrapper.text()
    expect(text).toContain('5.0 小时')
    expect(text).toContain('无')
    wrapper.unmount()
  })

  it('护盾已过期显示「已过期」', async () => {
    const past = new Date(Date.now() - 3600 * 1000).toISOString()
    const wrapper = await mountDefenses([defenseFixture({ id: 1, shielded_until: past })])
    expect(wrapper.text()).toContain('已过期')
    wrapper.unmount()
  })
})

describe('DefensesView 复制防线 ID（第 93 轮）', () => {
  it('点击防线行「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountDefenses([defenseFixture({ id: 77 })])
    const copyBtn = wrapper.findAll('.el-table__row')[0].findAll('button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到防线 ID 复制按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('77')
    expect(document.body.textContent).toContain('已复制防线 ID 77')
    wrapper.unmount()
  })
})

describe('DefensesView 挑战记录复制 ID（第 99 轮）', () => {
  it('点击挑战记录行「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    fetchAdminDefenseChallenges.mockResolvedValue({
      items: [
        { id: 66, defense_id: 1, defense_name: '铁壁', challenger_id: 7, challenger_nickname: '甲', won: false, duration_ms: 1000, hp_left_pct: 50, loot: {}, created_at: '2026-01-01T00:00:00Z' },
      ],
      total: 1,
    })
    const wrapper = await mountDefenses([defenseFixture()])
    const vm = wrapper.vm as unknown as { openChallenges: () => void }
    vm.openChallenges()
    await flushPromises()

    const copyBtn = wrapper.findAll('.el-dialog .el-table__row')[0].findAll('button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到挑战记录复制按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('66')
    expect(document.body.textContent).toContain('已复制挑战记录 ID 66')
    wrapper.unmount()
  })
})

describe('DefensesView 护盾状态筛选（第 100 轮）', () => {
  it('选择「有护盾」后 fetchDefenses 携带 shielded=true，清空后不带', async () => {
    const wrapper = await mountDefenses([defenseFixture()])
    const select = wrapper.findAllComponents({ name: 'ElSelect' }).find((s) => s.props('placeholder') === '护盾状态')
    expect(select, '找不到护盾状态下拉').toBeTruthy()

    await select!.vm.$emit('update:modelValue', true)
    await select!.vm.$emit('change', true)
    await flushPromises()
    expect(fetchDefenses).toHaveBeenLastCalledWith(50, 0, expect.objectContaining({ shielded: true }))

    await select!.vm.$emit('update:modelValue', undefined)
    await select!.vm.$emit('change', undefined)
    await flushPromises()
    expect(fetchDefenses).toHaveBeenLastCalledWith(50, 0, expect.objectContaining({ shielded: undefined }))
    wrapper.unmount()
  })
})

describe('DefensesView 筛选竞态（第 76 轮）', () => {
  function deferred<T>() {
    let resolve!: (v: T) => void
    const promise = new Promise<T>((r) => { resolve = r })
    return { promise, resolve }
  }

  it('旧筛选响应后到不得覆盖新筛选结果', async () => {
    type Resp = { items: Record<string, unknown>[]; total: number }
    const dInitial = deferred<Resp>()
    const dOld = deferred<Resp>()
    const dNew = deferred<Resp>()
    fetchDefenses.mockReset()
      .mockImplementationOnce(() => dInitial.promise)
      .mockImplementationOnce(() => dOld.promise)
      .mockImplementationOnce(() => dNew.promise)

    const router = await makeRouter()
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus, router] } })
    dInitial.resolve({ items: [], total: 0 })
    await flushPromises()

    const vm = wrapper.vm as unknown as { load: () => Promise<void> }
    const pOld = vm.load()
    const pNew = vm.load()

    dNew.resolve({ items: [defenseFixture({ id: 99, name: '新筛选结果' })], total: 1 })
    await flushPromises()
    dOld.resolve({ items: [defenseFixture({ id: 1, name: '旧筛选结果' })], total: 1 })
    await flushPromises()
    await Promise.all([pOld, pNew])

    expect(wrapper.text()).toContain('新筛选结果')
    expect(wrapper.text()).not.toContain('旧筛选结果')
    wrapper.unmount()
  })
})
describe('DefensesView 挑战记录加载竞态（第 90 轮）', () => {
  function deferred<T>() {
    let resolve!: (v: T) => void
    const promise = new Promise<T>((r) => { resolve = r })
    return { promise, resolve }
  }

  it('旧挑战记录响应后到不得覆盖新筛选结果', async () => {
    type Resp = { items: Record<string, unknown>[]; total: number }
    const dChallenges: Array<{ promise: Promise<Resp>; resolve: (v: Resp) => void }> = []
    fetchAdminDefenseChallenges.mockReset()
    fetchAdminDefenseChallenges.mockImplementation(() => {
      const d = deferred<Resp>()
      dChallenges.push(d)
      return d.promise
    })

    const router = await makeRouter()
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()

    const vm = wrapper.vm as unknown as { openChallenges: () => void; applyChallengeFilter: () => void }
    vm.openChallenges()
    await flushPromises()
    vm.applyChallengeFilter()
    await flushPromises()

    expect(dChallenges.length).toBe(2)

    dChallenges[1].resolve({ items: [{ id: 2, challenger_nickname: '新筛选玩家' }], total: 1 })
    await flushPromises()
    dChallenges[0].resolve({ items: [{ id: 1, challenger_nickname: '旧筛选玩家' }], total: 1 })
    await flushPromises()

    const dialog = wrapper.find('.el-dialog')
    expect(dialog.exists(), '找不到挑战记录对话框').toBe(true)
    expect(dialog.text()).toContain('新筛选玩家')
    expect(dialog.text()).not.toContain('旧筛选玩家')
    wrapper.unmount()
  })
})

describe('DefensesView 删除在途守卫（t88）', () => {
  it('同一防线在途重复删除只发一次 DELETE', async () => {
    const row = defenseFixture()
    const wrapper = await mountDefenses([row])
    const vm = wrapper.vm as unknown as { onDeleteDefense: (r: unknown) => Promise<void> }
    box.confirm.mockResolvedValue(undefined)
    let resolveDelete!: () => void
    deleteDefense.mockImplementationOnce(() => new Promise<void>((resolve) => { resolveDelete = resolve }))

    const p1 = vm.onDeleteDefense(row)
    await flushPromises()
    expect(deleteDefense).toHaveBeenCalledTimes(1)
    expect(
      wrapper.findAll('button').find((b) => b.text() === '删除')!.attributes('disabled'),
      '请求在途时删除按钮应禁用',
    ).toBeDefined()

    const p2 = vm.onDeleteDefense(row)
    await flushPromises()
    expect(deleteDefense, '在途重复调用不得再发一次 DELETE').toHaveBeenCalledTimes(1)

    resolveDelete()
    await Promise.all([p1, p2])
    expect(deleteDefense).toHaveBeenCalledTimes(1)
    expect(
      wrapper.findAll('button').find((b) => b.text() === '删除')!.attributes('disabled'),
      '请求完成后按钮应恢复可用',
    ).toBeUndefined()
    wrapper.unmount()
  })
})

describe('DefensesView 只读账号写守卫（t32）', () => {
  it('只读账号看不到「删除」按钮，直接调用删除也不发请求', async () => {
    const wrapper = await mountDefenses([defenseFixture()], 1, { readonly: true })
    const texts = wrapper.findAll('button').map((b) => b.text())
    expect(texts, '只读账号不得看到删除入口').not.toContain('删除')
    expect(texts, '复制/查询等只读入口应保留').toContain('复制')

    const vm = wrapper.vm as unknown as { onDeleteDefense: (r: unknown) => Promise<void> }
    await vm.onDeleteDefense(defenseFixture())
    await flushPromises()
    expect(deleteDefense).not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('DefensesView 末页删除最后一条后的分页回落', () => {
  it('在第 2 页删除该页唯一防线后：应回到第 1 页重拉，而不是停在没有分页入口的空页', async () => {
    const firstPageRow = defenseFixture({ id: 1, name: '第一页防线' })
    const lastPageRow = defenseFixture({ id: 51, name: '末页唯一防线' })
    const wrapper = await mountDefenses([firstPageRow], 51)

    // 模拟服务端：第 2 页只有一条；删除后总数 51 → 50
    let serverTotal = 51
    fetchDefenses.mockImplementation(async (_limit: number, offset: number) => {
      if (offset === 50) {
        return { items: serverTotal > 50 ? [lastPageRow] : [], total: serverTotal }
      }
      return { items: [firstPageRow], total: serverTotal }
    })
    deleteDefense.mockImplementation(async () => {
      serverTotal = 50
    })
    box.confirm.mockResolvedValueOnce(undefined)

    const next = wrapper.find('.el-pagination .btn-next')
    expect(next.exists(), '总数 51 / 每页 50 时应显示可翻到第 2 页的分页器').toBe(true)
    await next.trigger('click')
    await flushPromises()
    expect(fetchDefenses).toHaveBeenNthCalledWith(2, 50, 50, {
      keyword: undefined,
      owner_id: undefined,
      shielded: undefined,
    })
    expect(wrapper.text()).toContain('末页唯一防线')

    const deleteBtn = wrapper.findAll('button').find((b) => b.text() === '删除')
    expect(deleteBtn, '第 2 页应渲染该防线的删除入口').toBeTruthy()
    await deleteBtn!.trigger('click')
    await flushPromises()

    expect(box.confirm).toHaveBeenCalledTimes(1)
    expect(deleteDefense).toHaveBeenCalledWith(51)
    expect(fetchDefenses).toHaveBeenCalledTimes(3)
    expect(
      fetchDefenses.mock.calls.at(-1)?.slice(1, 2),
      '删除末页最后一条后应改拉第 1 页（offset=0），不得继续请求已不存在的第 2 页',
    ).toEqual([0])
    expect(fetchDefenses).toHaveBeenLastCalledWith(50, 0, {
      keyword: undefined,
      owner_id: undefined,
      shielded: undefined,
    })
    expect(wrapper.text(), '回到第 1 页后应展示仍有数据的防线列表').toContain('第一页防线')
    expect(wrapper.text(), '不应停在无数据空态').not.toContain('当前筛选条件下没有防线')
    const vm = wrapper.vm as unknown as { page: number }
    expect(vm.page).toBe(1)
    wrapper.unmount()
  })
})

describe('DefensesView 加载失败不得伪装成空态', () => {
  it('列表拉取失败：展示持久错误提示条与重试入口，重试会再次请求', async () => {
    fetchDefenses.mockRejectedValueOnce(new Error('防线服务不可用'))
    const router = await makeRouter()
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()

    expect(wrapper.text(), '失败时必须明确说「加载失败」，不能只剩「没有防线」').toContain(
      '防线列表加载失败',
    )
    expect(wrapper.text()).toContain('防线服务不可用')
    const retry = wrapper.findAll('button').find((b) => b.text() === '重试')
    expect(retry, '失败态必须提供重试入口').toBeTruthy()

    fetchDefenses.mockResolvedValueOnce({ items: [], total: 0 })
    await retry!.trigger('click')
    await flushPromises()
    expect(fetchDefenses).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })
})

describe('DefensesView 挑战记录加载失败不得伪装成空态（t242）', () => {
  it('挑战记录拉取失败：DOM 里保留错误原文与重试入口，重试请求次数 +1', async () => {
    fetchAdminDefenseChallenges.mockRejectedValueOnce(new Error('挑战服务不可用'))
    const wrapper = await mountDefenses([defenseFixture()])
    const vm = wrapper.vm as unknown as { openChallenges: () => void }
    vm.openChallenges()
    await flushPromises()

    expect(wrapper.text(), '失败时必须留下可读错误，而不是只剩空态').toContain('挑战记录加载失败')
    expect(wrapper.text()).toContain('挑战服务不可用')
    const retry = wrapper.findAll('button').find((b) => b.text() === '重试')
    expect(retry, '失败态必须提供重试入口').toBeTruthy()

    fetchAdminDefenseChallenges.mockResolvedValueOnce({ items: [], total: 0 })
    await retry!.trigger('click')
    await flushPromises()
    expect(fetchAdminDefenseChallenges).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })
})
