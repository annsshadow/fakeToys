// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * BattlesView.vue 测试。
 *
 * 战报页的守恒检查（kills+leaked）、反应滥用标记（reactions/kills>30）、
 * 以及详情抽屉里 JSON 字符串的容错解析（parseObj 四分支）是数据可信度的关键。
 */
import { flushPromises, mount } from '@vue/test-utils'
import { ElDrawer, ElInputNumber } from 'element-plus'
import ElementPlus from 'element-plus'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'
import type { AdminBattleView } from '@/api'
import { __resetReactionLabelCache } from '@/reactions'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'

const fetchBattles = vi.hoisted(() => vi.fn())
const fetchBattleDetail = vi.hoisted(() => vi.fn())
// `@/reactions` 内部调 `@/api` 的 fetchReactions，所以 mock 必须提供它
const fetchReactions = vi.hoisted(() => vi.fn())
const verifyBattle = vi.hoisted(() => vi.fn())
vi.mock('@/api', () => ({ fetchBattles, fetchBattleDetail, fetchReactions, verifyBattle }))

import BattlesView from '@/views/BattlesView.vue'

function battleFixture(overrides: Partial<AdminBattleView> = {}): AdminBattleView {
  return {
    id: 1,
    user_id: 9,
    // nickname 是**必填**（服务端 AdminBattleView 一直返回它）——
    // 之前夹具里没有，于是类型门禁红了：这正是「夹具与真实类型不同形」
    // 的那类漂移。
    nickname: '测试玩家',
    level_id: 3,
    result: 'win',
    stars: 3,
    score: 88000,
    kills: 10,
    leaked: 2,
    wave_reached: 5,
    duration_ms: 12345,
    reactions: 5,
    heat_max: 90,
    replay_hash: 'abcd1234abcd1234abcd1234abcd1234',
    created_at: '2026-01-02T03:04:05Z',
    total_enemies: 12, // kills(10)+leaked(2) 恰好等于总怪数 → 「守恒」
    verify_checked: 3,
    verify_mismatched: 0,
    ...overrides,
  }
}

/**
 * 2026-10-21（P2-1）：详情端点现在返回**战报详情本身**
 * （`service.AdminBattleDetailView`），不再是复现信息。
 *
 * 此前 fixture 直接复用了列表行的形状 —— 于是「发射/命中」等字段
 * 在测试里是 undefined，而线上那 14 个字段也全是空的：
 * 测试和线上错得一模一样，所以都绿。
 */
const detailBase = {
  id: 88,
  user_id: 9,
  nickname: '铁壁玩家',
  level_id: 3,
  result: 'win',
  stars: 3,
  score: 88000,
  kills: 10,
  leaked: 2,
  hp_left: 420,
  wave_reached: 5,
  duration_ms: 12345,
  shots: 10,
  hits: 8,
  reactions: 5,
  heat_max: 90,
  elements_used: {} as Record<string, number>,
  reactions_used: {} as Record<string, number>,
  terrain_used: [] as string[],
  replay_hash: 'abcd1234abcd1234abcd1234abcd1234',
  seed: '424242',
  power_after: 91000,
  created_at: '2026-01-02T03:04:05Z',
}

/**
 * 构造真实 router：用户列是 el-link，点击后 `router.push` 到用户页。
 * 没有 router 注入时 `useRouter()` 返回 undefined，点击即抛错。
 */
let lastRouter: ReturnType<typeof createRouter> | null = null

async function makeRouter() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/battles', component: { template: '<div />' } },
      { path: '/admin/users', component: { template: '<div />' } },
    ],
  })
  await router.push('/battles')
  await router.isReady()
  lastRouter = router
  return router
}

async function mountBattles(
  items: AdminBattleView[] = [],
  total = items.length,
  opts: { readonly?: boolean } = {},
) {
  fetchBattles.mockResolvedValue({ items, total })
  const router = await makeRouter()
  const wrapper = mount(BattlesView, {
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

/** 构造一份最小反应表，字段与 domain.ReactionSpec 的 json tag 对齐。 */
function reactionSpec(key: string, name: string) {
  return {
    key,
    name,
    base_coef: 60,
    attack_weight_pct: 300,
    status_duration_ms: 0,
    aoe_radius: 0,
    dispel_shield: false,
    amplify_pct: 0,
    descr: '',
  }
}

beforeEach(() => {
  vi.clearAllMocks()
  // ⚠️ 必须清 `@/reactions` 的模块级缓存。
  // `vi.clearAllMocks()` 只清 mock 的调用记录，**清不掉模块里已缓存的 Promise** ——
  // 不清的话第一个用例取到的反应名会泄漏到后面所有用例，
  // 而且症状是「某个用例莫名其妙地看到了中文名」。
  __resetReactionLabelCache()
  fetchReactions.mockResolvedValue([
    reactionSpec('steam_burst', '蒸汽爆发'),
    reactionSpec('overheat', '过热'),
  ])
  verifyBattle.mockResolvedValue({
    battle_id: 1,
    expected_hash: 'stored-hash',
    actual_hash: 'stored-hash',
    matched: true,
    level_id: 3,
    seed: '12345',
    recorded_at: '2026-01-02T03:04:05Z',
  })
})

describe('BattlesView 列表渲染', () => {
  it('胜负/星级/守恒/时长/时间如实渲染；零击杀零漏怪标记「无接触」', async () => {
    const wrapper = await mountBattles([
      battleFixture({ id: 1 }),
      battleFixture({ id: 2, result: 'lose', stars: 0, kills: 0, leaked: 0 }),
    ])
    const rows = wrapper.findAll('.el-table__row')
    expect(rows[0].text()).toContain('胜')
    expect(rows[0].text()).toContain('★★★')
    expect(rows[0].text()).toContain('守恒')
    expect(rows[0].text()).toContain('12.3s')
    // 第 124 轮：时间列渲染成查看者本地时区（服务端下发 UTC 的 2026-01-02T03:04:05Z）
    const d = new Date('2026-01-02T03:04:05Z')
    const p = (n: number) => String(n).padStart(2, '0')
    expect(rows[0].text()).toContain(
      `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`,
    )
    expect(rows[1].text()).toContain('负')
    expect(rows[1].text()).not.toContain('★')
    expect(rows[1].text()).toContain('无接触')
    wrapper.unmount()
  })

  // 第 123 轮：kills+leaked 超出总怪数 → 标「可疑」（伪造信号），不再一律「守恒」
  it('击杀+漏怪超出总怪数标记可疑（第 123 轮：守恒列不再形同虚设）', async () => {
    const wrapper = await mountBattles([
      battleFixture({ id: 1, kills: 50, leaked: 5, total_enemies: 12 }), // 55 > 12
    ])
    const rows = wrapper.findAll('.el-table__row')
    expect(rows[0].text()).toContain('可疑')
    expect(rows[0].text()).toContain('超总怪数')
    expect(rows[0].text()).not.toContain('守恒')
    // 恰好的情况仍是「守恒」
    const ok = await mountBattles([battleFixture({ id: 2 })]) // 10+2=12=total
    expect(ok.findAll('.el-table__row')[0].text()).toContain('守恒')
    ok.unmount()
    wrapper.unmount()
  })

  it('反应滥用标记：reactions/kills > 30 才标红；任一前置为 0 不标记', async () => {
    const wrapper = await mountBattles([
      battleFixture({ id: 1, kills: 1, reactions: 40 }), // 40 > 30 → 滥用
      battleFixture({ id: 2, kills: 1, reactions: 30 }), // 边界：30 不大于 30
      battleFixture({ id: 3, kills: 0, reactions: 40 }), // kills=0 → 不标记
      battleFixture({ id: 4, kills: 5, reactions: 0 }), // reactions=0 → 不标记
    ])
    const rows = wrapper.findAll('.el-table__row')
    expect(rows[0].find('.danger').exists()).toBe(true)
    expect(rows[1].find('.danger').exists()).toBe(false)
    expect(rows[2].find('.danger').exists()).toBe(false)
    expect(rows[3].find('.danger').exists()).toBe(false)
    wrapper.unmount()
  })

  it('筛选按钮：默认参数与设置过滤后的参数（输入框 v-model 双向生效）', async () => {
    const wrapper = await mountBattles()
    await wrapper.findAll('button').find((b) => b.text() === '筛选')!.trigger('click')
    await flushPromises()
    // 2026-10-21（P5-1）：现在带 offset（分页）。
  expect(fetchBattles).toHaveBeenLastCalledWith({
    user_id: undefined,
    level_id: undefined,
    limit: 50,
    offset: 0,
  })

    // 通过组件事件驱动两个 el-input-number 的 v-model（与真实输入等价）
    const nums = wrapper.findAllComponents(ElInputNumber)
    expect(nums).toHaveLength(2)
    await nums[0].vm.$emit('update:modelValue', 5)
    await nums[1].vm.$emit('update:modelValue', 7)
    await flushPromises()
    await wrapper.findAll('button').find((b) => b.text() === '筛选')!.trigger('click')
    await flushPromises()
    expect(fetchBattles).toHaveBeenLastCalledWith({
      user_id: 5,
      level_id: 7,
      limit: 50,
      offset: 0,
    })
    wrapper.unmount()
  })

  it('加载失败：弹出错误消息', async () => {
    fetchBattles.mockRejectedValueOnce(new Error('战报库离线'))
    const router = await makeRouter()
    const wrapper = mount(BattlesView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()
    expect(document.body.textContent).toContain('战报加载失败：战报库离线')
    wrapper.unmount()
  })
})

describe('BattlesView 详情抽屉', () => {

  it('详情正常打开：回放哈希、发射/命中、元素与反应分布中文标签渲染；关闭抽屉走 v-model', async () => {
    fetchBattleDetail.mockResolvedValueOnce({
      battle: {
        ...detailBase,
        elements_used: { fire: 3, kinetic: 1, void: 4 }, // void 不在映射表 → 回退原始 key
        reactions_used: { steam_burst: 2, mega_boom: 1 }, // mega_boom 同上
        terrain_used: ['oil_drum'],
      },
    })
    const wrapper = await mountBattles([battleFixture()])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()

    expect(fetchBattleDetail).toHaveBeenCalledWith(1)
    const text = wrapper.text()
    expect(text).toContain('战报详情')
    expect(text).toContain('battle_id')
    expect(text).toContain('10 / 8')
    // 2026-10-21（P2-1）：这些字段此前**恒空**（服务端给的是复现信息）。
    // 现在断言它们真的显示出来。
    expect(text).toContain('420') // hp_left
    expect(text).toContain('铁壁玩家') // nickname
    expect(text).toContain('91000') // power_after
    expect(text).toContain('abcd1234abcd1234abcd1234abcd1234')
    expect(text).toContain('焰 × 3')
    expect(text).toContain('动能 × 1')
    expect(text).toContain('void × 4')
    expect(text).toContain('蒸汽爆发 × 2')
    expect(text).toContain('mega_boom × 1')

    // 用户关闭抽屉：v-model 的 onUpdate 处理器真实执行
    const drawer = wrapper.findComponent(ElDrawer)
    await drawer.vm.$emit('update:modelValue', false)
    await flushPromises()
    const vm = wrapper.vm as unknown as { detailDrawer: boolean }
    expect(vm.detailDrawer).toBe(false)
    wrapper.unmount()
  })

  /**
   * 2026-10-21（P2-1）：`clamped` / `clamp_note` 这两列**在库里根本不存在**
   * （battle_records 没有这两列）。此前界面按它们渲染了一个
   * 「服务端修正」标签 —— 一个**永远不可能出现**的标签。
   * 现在这个标签被删掉了：展示一个永远不出现的分支 = 谎称有这条能力。
   */
  it('不再渲染「服务端修正」标签（那两列在库里不存在）', async () => {
    fetchBattleDetail.mockResolvedValueOnce({ battle: { ...detailBase } })
    const wrapper = await mountBattles([battleFixture()])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('服务端修正')
    expect(wrapper.text()).not.toContain('上报数据越界')
    wrapper.unmount()
  })

  it('空分布回退成引导文案；空地形显示占位', async () => {
    fetchBattleDetail.mockResolvedValueOnce({
      battle: {
        ...detailBase,
        elements_used: {},
        reactions_used: {},
        terrain_used: [],
      },
    })
    const wrapper = await mountBattles([battleFixture()])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()

    const text = wrapper.text()
    expect(text).toContain('无记录 —— 这一局完全没触发反应')
    expect(text).toContain('—')
    wrapper.unmount()
  })

  it('详情接口失败：弹错误且抽屉不打开', async () => {
    fetchBattleDetail.mockRejectedValueOnce(new Error('战报不存在'))
    const wrapper = await mountBattles([battleFixture()])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('战报不存在')
    // 接口失败时抽屉保持关闭
    const vm = wrapper.vm as unknown as { detailDrawer: boolean }
    expect(vm.detailDrawer).toBe(false)
    wrapper.unmount()
  })

  /**
   * 2026-10-21（P2-1）：`parseObj` 这个「形状不确定就什么都往里塞」的兜底
   * 已经删掉了。服务端现在直接下发**对象**，前端不需要解析；
   * 而旧兜底恰好是「字段名拼错不报错」的帮凶 ——
   * 解析失败返回 `{}`，页面就显示「无记录」，而真相是「字段名不对」。
   */
  it('分布数据是对象而不是 JSON 字符串（不再需要 parseObj）', async () => {
    fetchBattleDetail.mockResolvedValueOnce({
      battle: { ...detailBase, elements_used: { fire: 7 }, reactions_used: {} },
    })
    const wrapper = await mountBattles([battleFixture()])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('焰 × 7')
    expect((wrapper.vm as unknown as { parseObj?: unknown }).parseObj).toBeUndefined()
    wrapper.unmount()
  })
})

describe('BattlesView 验真列与过滤器', () => {
  it('未验真（0/0）显示「未验真」而不是「一致」', async () => {
    // 与 UsersView 同一个语义：**0/0 是未知，不是干净**。
    // 两个页面对同一概念说不同的话，运营会以为是数据矛盾。
    const wrapper = await mountBattles([
      battleFixture({ id: 1, verify_checked: 0, verify_mismatched: 0 }),
    ])
    expect(wrapper.text()).toContain('未验真')
    expect(wrapper.text()).not.toContain('一致 ')
  })

  it('有不匹配时显示「不匹配 m/n」', async () => {
    const wrapper = await mountBattles([
      battleFixture({ id: 1, verify_checked: 6, verify_mismatched: 2 }),
    ])
    expect(wrapper.text()).toContain('不匹配 2/6')
  })

  it('勾选「只看验真不匹配」会把 only_mismatched 传给接口', async () => {
    const wrapper = await mountBattles([battleFixture()])
    // 先确认默认不带这个参数
    expect(fetchBattles).toHaveBeenLastCalledWith(
      expect.objectContaining({ only_mismatched: undefined }),
    )

    // 再勾选并触发筛选
    const cb = wrapper.findAll('.el-checkbox').find((c) => c.text().includes('只看验真不匹配'))
    expect(cb, '找不到「只看验真不匹配」复选框').toBeTruthy()
    await cb!.find("input").setValue(true)
    await flushPromises()
    ;(wrapper.vm as unknown as { load: () => Promise<void> }).load()
    await flushPromises()

    expect(fetchBattles).toHaveBeenLastCalledWith(
      expect.objectContaining({ only_mismatched: true }),
    )
  })

  it('反应名取不到时战报列表仍然出得来（锦上添花 ≠ 必需）', async () => {
    // 反应名只影响详情抽屉里的 chip。取不到时列表必须照常显示，
    // 否则一次网络抖动会让运营**看不到任何战报**。
    fetchReactions.mockRejectedValue(new Error('reactions down'))
    const wrapper = await mountBattles([battleFixture({ id: 7 })])
    expect(wrapper.findAll(".el-table__row").length).toBeGreaterThan(0)
    expect(wrapper.text()).not.toContain('reactions down')
  })
})

describe('BattlesView 运营侧验真入口', () => {
  /**
   * 打开某条战报的详情抽屉。
   *
   * ⚠️ 三处都抄本文件里已经跑通的写法：
   *  - 按钮用 `text() === '详情'`（不是「行内第一个按钮」，那个会匹配到别的东西）；
   *  - 关抽屉用 `ElDrawer` 的 `update:modelValue`（不是点关闭按钮，jsdom 下点不到）；
   *  - 每次自己 mock `fetchBattleDetail`（本文件**没有**它的默认实现）。
   *
   * 早先一版三条都踩了，症状是 6 条用例全红而功能其实写好了 ——
   * 「测试全红」和「功能坏了」看起来一模一样，必须逐条核对前提。
   */
  async function openDetailOf(row: AdminBattleView, opts: { readonly?: boolean } = {}) {
    fetchBattleDetail.mockResolvedValueOnce({
      battle: {
        ...detailBase,
        id: row.id,
        level_id: row.level_id,
        seed: '424242',
      },
    })
    const wrapper = await mountBattles([row], 1, opts)
    const btn = wrapper.findAll('button').find((b) => b.text() === '详情')
    expect(btn, '找不到「详情」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()
    return wrapper
  }

  async function closeDrawer(wrapper: Awaited<ReturnType<typeof openDetailOf>>) {
    await wrapper.findComponent(ElDrawer).vm.$emit('update:modelValue', false)
    await flushPromises()
  }

  function hashInput(wrapper: Awaited<ReturnType<typeof openDetailOf>>) {
    const el = wrapper.find('input[placeholder*="重放算出的 replay_hash"]')
    expect(el.exists(), '找不到粘贴哈希的输入框').toBe(true)
    return el
  }

  function submitBtn(wrapper: Awaited<ReturnType<typeof openDetailOf>>) {
    const b = wrapper.findAll('button').find((x) => x.text().includes('提交比对'))
    expect(b, '找不到「提交比对」按钮').toBeTruthy()
    return b!
  }

  it('抽屉里给出验真入口与种子', async () => {
    // 本后台**不重放**（服务端没有引擎），运营必须在别处用种子重跑才能算哈希。
    // 种子不给出来，这个入口就只是个摆设。
    const wrapper = await openDetailOf(battleFixture({ id: 1 }))
    expect(wrapper.text()).toContain('发起验真')
    expect(wrapper.text()).toContain('424242')
  })

  it('提交时带上 battle_id 与粘贴的哈希（去掉首尾空白）', async () => {
    const wrapper = await openDetailOf(battleFixture({ id: 42 }))
    await hashInput(wrapper).setValue('  recomputed-hash  ')
    await submitBtn(wrapper).trigger('click')
    await flushPromises()
    expect(verifyBattle).toHaveBeenCalledWith(42, 'recomputed-hash')
  })

  it('验真成功后重拉列表：验真列与 KPI 同步服务端写回的核对计数', async () => {
    // 两次列表响应：验真前 3 次核对 / 0 次不匹配；验真写回后 4 次核对 / 1 次不匹配。
    fetchBattles
      .mockResolvedValueOnce({
        items: [battleFixture({ id: 42, verify_checked: 3, verify_mismatched: 0 })],
        total: 1,
      })
      .mockResolvedValueOnce({
        items: [battleFixture({ id: 42, verify_checked: 4, verify_mismatched: 1 })],
        total: 1,
      })
    const wrapper = await openDetailOf(
      battleFixture({ id: 42, verify_checked: 3, verify_mismatched: 0 }),
    )
    expect(wrapper.find('.el-table').text()).toContain('一致 3')

    await hashInput(wrapper).setValue('whatever')
    await submitBtn(wrapper).trigger('click')
    await flushPromises()

    expect(fetchBattles, '验真写回核对计数后必须重拉战报列表').toHaveBeenCalledTimes(2)
    expect(wrapper.find('.el-table').text(), '列表验真列必须显示服务端新计数').toContain('不匹配 1/4')
    wrapper.unmount()
  })

  it('空输入不提交（免得凭空记一条「不匹配」）', async () => {
    const wrapper = await openDetailOf(battleFixture({ id: 7 }))
    await submitBtn(wrapper).trigger('click')
    await flushPromises()
    expect(verifyBattle).not.toHaveBeenCalled()
  })

  it('readonly 账号：验真输入框禁用、无提交按钮，且不发请求', async () => {
    // t32：验真会写回核对计数，是写操作；只读账号不得提交。
    const wrapper = await openDetailOf(battleFixture({ id: 8 }), { readonly: true })
    expect(wrapper.text()).not.toContain('提交比对')
    expect(hashInput(wrapper).attributes('disabled')).toBeDefined()
    const vm = wrapper.vm as unknown as { submitVerify: () => Promise<void>; verifyHashInput: string }
    // 复核 F1：不填哈希时先撞「空输入不提交」分支，删掉 readonly 早退这条断言也不会红。
    // 这里显式给哈希赋值，让唯一的拦路者只能是 readonly 守卫。
    vm.verifyHashInput = 'readonly-should-not-submit'
    await vm.submitVerify()
    await flushPromises()
    expect(verifyBattle).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('一致时显示结论与两个哈希', async () => {
    verifyBattle.mockResolvedValueOnce({
      battle_id: 1,
      expected_hash: 'stored-AAA',
      actual_hash: 'actual-BBB',
      matched: true,
      level_id: 3,
      seed: '424242',
      recorded_at: '2026-01-02T03:04:05Z',
    })
    const wrapper = await openDetailOf(battleFixture({ id: 1 }))
    await hashInput(wrapper).setValue('whatever')
    await submitBtn(wrapper).trigger('click')
    await flushPromises()
    const text = wrapper.text()
    // ⚠️ 判据用**哈希字符串**，不用「一致」二字 ——
    // 表格的验真列本来就写着「一致 3」，用它当判据会恒绿。
    expect(text).toContain('actual-BBB')
    expect(text).toContain('stored-AAA')
  })

  it('不匹配时给出「不匹配」结论', async () => {
    verifyBattle.mockResolvedValueOnce({
      battle_id: 5,
      expected_hash: 'stored-CCC',
      actual_hash: 'actual-DDD',
      matched: false,
      level_id: 3,
      seed: '424242',
      recorded_at: '2026-01-02T03:04:05Z',
    })
    const wrapper = await openDetailOf(battleFixture({ id: 5 }))
    await hashInput(wrapper).setValue('different')
    await submitBtn(wrapper).trigger('click')
    await flushPromises()
    // 表格里不会出现「不匹配」（那三行的验真列都是「一致 3」），所以这里可以安全用它
    expect(wrapper.text()).toContain('不匹配')
    expect(wrapper.text()).toContain('actual-DDD')
  })

  it('换一条战报会清掉上一次的输入与结果', async () => {
    // 不清的话会把 A 的比对结论看成 B 的 —— 而两者都是合法的界面状态。
    verifyBattle.mockResolvedValueOnce({
      battle_id: 1,
      expected_hash: 'stored-EEE',
      actual_hash: 'actual-FFF',
      matched: true,
      level_id: 3,
      seed: '424242',
      recorded_at: '2026-01-02T03:04:05Z',
    })
    fetchBattleDetail
      .mockResolvedValueOnce({ battle: { ...detailBase, id: 1 } })
      .mockResolvedValueOnce({ battle: { ...detailBase, id: 2 } })

    const wrapper = await mountBattles([battleFixture({ id: 1 }), battleFixture({ id: 2 })])
    const detailBtns = () => wrapper.findAll('button').filter((b) => b.text() === '详情')
    await detailBtns()[0].trigger('click')
    await flushPromises()

    await hashInput(wrapper).setValue('hash-of-battle-1')
    await submitBtn(wrapper).trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('actual-FFF')

    await closeDrawer(wrapper)
    // 下标 1 = 第二行。写 0 的话又打开了第一场，断言就成了假阳性：
    // 同一条战报的状态**本来就该保留**。
    await detailBtns()[1].trigger('click')
    await flushPromises()

    const el = wrapper.find('input[placeholder*="重放算出的 replay_hash"]')
    expect((el.element as HTMLInputElement).value).toBe('')
    expect(wrapper.text()).not.toContain('actual-FFF')
  })
})

describe('BattlesView 点击玩家跳转用户详情（第 38 轮）', () => {
  it('点击用户列链接：跳转 /admin/users 并携带 user_id', async () => {
    const wrapper = await mountBattles([battleFixture({ id: 1, user_id: 9, nickname: '测试玩家' })])
    const link = wrapper.find('.el-table__row \.el-button.is-link')
    expect(link.exists(), '找不到用户列链接').toBe(true)
    expect(link.text()).toBe('测试玩家')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('9')
    wrapper.unmount()
  })

  it('无昵称的玩家显示 #id，点击同样携带正确 user_id', async () => {
    const wrapper = await mountBattles([
      battleFixture({ id: 2, user_id: 42, nickname: '' }),
    ])
    const link = wrapper.find('.el-table__row \.el-button.is-link')
    expect(link.text()).toBe('#42')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('42')
    wrapper.unmount()
  })
})

describe('BattlesView 结果筛选（第 44 轮）', () => {
  it('结果下拉选择胜/负：fetchBattles 携带 result，清空后不带', async () => {
    const wrapper = await mountBattles([battleFixture()])
    const select = wrapper.findComponent({ name: 'ElSelect' })
    expect(select.exists(), '找不到结果下拉').toBe(true)

    // 选择「胜」：v-model 更新 + change 触发重新加载
    await select.vm.$emit('update:modelValue', 'win')
    await select.vm.$emit('change', 'win')
    await flushPromises()
    expect(fetchBattles).toHaveBeenLastCalledWith(expect.objectContaining({ result: 'win' }))

    // 清空（clearable）：result 回到 undefined
    await select.vm.$emit('update:modelValue', '')
    await select.vm.$emit('change', '')
    await flushPromises()
    expect(fetchBattles).toHaveBeenLastCalledWith(expect.objectContaining({ result: undefined }))
    wrapper.unmount()
  })

  it('结果筛选与用户/关卡/日期筛选同时生效', async () => {
    const wrapper = await mountBattles([battleFixture()])
    const vm = wrapper.vm as unknown as {
      userId: number | undefined
      levelId: number | undefined
      result: string
    }
    vm.userId = 7
    vm.levelId = 3
    vm.result = 'lose'
    await wrapper.findAll('button').find((b) => b.text() === '筛选')!.trigger('click')
    await flushPromises()

    expect(fetchBattles).toHaveBeenLastCalledWith(
      expect.objectContaining({ user_id: 7, level_id: 3, result: 'lose' }),
    )
    wrapper.unmount()
  })
})

describe('BattlesView 详情抽屉点击玩家跳转用户详情（第 63 轮）', () => {
  it('点击详情里的玩家昵称：跳转 /admin/users 并携带 user_id', async () => {
    fetchBattleDetail.mockResolvedValueOnce({
      battle: { ...detailBase, id: 1, user_id: 9, nickname: '铁壁玩家' },
    })
    const wrapper = await mountBattles([battleFixture({ id: 1, user_id: 9 })])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()

    const link = wrapper.find('.el-drawer .el-descriptions \.el-button.is-link')
    expect(link.exists(), '找不到详情抽屉玩家链接').toBe(true)
    expect(link.text()).toBe('铁壁玩家')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('9')
    wrapper.unmount()
  })

  it('无昵称时显示 #id（不可点击），不渲染链接', async () => {
    fetchBattleDetail.mockResolvedValueOnce({
      battle: { ...detailBase, id: 2, user_id: 42, nickname: '' },
    })
    const wrapper = await mountBattles([battleFixture({ id: 2, user_id: 42, nickname: '' })])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()

    expect(wrapper.find('.el-drawer .el-descriptions \.el-button.is-link').exists()).toBe(false)
    expect(wrapper.text()).toContain('#42')
    wrapper.unmount()
  })
})

describe('BattlesView 详情复制回放哈希（第 85 轮）', () => {
  it('点击「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    fetchBattleDetail.mockResolvedValueOnce({
      battle: { ...detailBase, id: 1, replay_hash: 'abcd1234abcd1234abcd1234abcd1234' },
    })
    const wrapper = await mountBattles([battleFixture({ id: 1 })])
    await wrapper.findAll('button').find((b) => b.text() === '详情')!.trigger('click')
    await flushPromises()

    const copyBtn = wrapper.findAll('.el-drawer button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到「复制」按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('abcd1234abcd1234abcd1234abcd1234')
    expect(document.body.textContent).toContain('回放哈希已复制')
    wrapper.unmount()
  })
})

describe('BattlesView 复制战报 ID（第 92 轮）', () => {
  it('点击列表行「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountBattles([battleFixture({ id: 123 })])
    const copyBtn = wrapper.findAll('.el-table__row')[0].findAll('button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到战报 ID 复制按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('123')
    expect(document.body.textContent).toContain('已复制战报 ID 123')
    wrapper.unmount()
  })

  it('total 远超上界时页码封顶到 501，最后一页「下一页」禁用且不发超界请求（R97）', async () => {
    const wrapper = await mountBattles([battleFixture()], 1_000_000)
    const pager = wrapper.findComponent({ name: 'ElPagination' })
    expect(pager.exists()).toBe(true)
    // limit=50 → 封顶 25,050 → 501 页（第 501 页 offset=25,000 合法）。
    expect(pager.props('total')).toBe(25_050)

    const vm = wrapper.vm as unknown as { page: number }
    vm.page = 501
    await flushPromises()

    const nextBtn = pager.find('.btn-next')
    expect(nextBtn.attributes('disabled')).toBeDefined()

    const before = fetchBattles.mock.calls.length
    await nextBtn.trigger('click')
    await flushPromises()
    // 不是「发了再处理 400」：越界请求根本没有出现。
    expect(fetchBattles.mock.calls.length).toBe(before)
    for (const call of fetchBattles.mock.calls) {
      expect((call[0] as { offset?: number }).offset ?? 0).toBeLessThanOrEqual(25_000)
    }
    wrapper.unmount()
  })
})

/**
 * 第53轮：快速切换筛选时，旧筛选的在飞响应不得覆盖新筛选结果。
 *
 * 服务端 fetchBattles 的 result 是全量过滤参数；运营先点一次「筛选」（默认/旧筛选），
 * 请求在飞时把结果下拉改成「胜利」再点「筛选」，新请求先返回、旧请求后返回时，
 * 老响应把 battles/total 写回，页面显示的仍是旧筛选的战报 —— 与刚选的「胜利」矛盾。
 * 与 miniapp 战报切筛选竞态（34f6d3289）同族，但这里的 load() 没有请求序号守卫。
 */
describe('BattlesView 筛选竞态', () => {
  type D = { promise: Promise<any>; resolve: (v: any) => void }
  function deferred(): D {
    let resolve!: (v: any) => void
    const promise = new Promise<any>((res) => { resolve = res })
    return { promise, resolve }
  }

  it('新筛选先回、旧筛选后回：列表只显示新筛选的结果', async () => {
    const d1 = deferred() // 首次挂载（旧筛选）
    const d2 = deferred() // 旧筛选的「筛选」点击
    const d3 = deferred() // 新筛选的「筛选」点击
    let call = 0
    fetchBattles.mockImplementation(() => {
      call += 1
      if (call === 1) return d1.promise
      if (call === 2) return d2.promise
      return d3.promise
    })

    const router = await makeRouter()
    const wrapper = mount(BattlesView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()
    d1.resolve({ items: [battleFixture({ id: 1, result: 'win' })], total: 1 })
    await flushPromises()

    // 第一次「筛选」（旧筛选）→ 请求在飞
    await wrapper.findAll('button').find((b) => b.text() === '筛选')!.trigger('click')
    await flushPromises()
    expect(call).toBe(2)

    // 把结果下拉改成「胜利」→ 第二次「筛选」触发新请求
    const vm = wrapper.vm as unknown as { result: string }
    vm.result = 'win'
    await flushPromises()
    await wrapper.findAll('button').find((b) => b.text() === '筛选')!.trigger('click')
    await flushPromises()
    expect(call).toBe(3)

    // 新筛选先回：只含 id=99
    d3.resolve({ items: [battleFixture({ id: 99, result: 'win' })], total: 1 })
    await flushPromises()
    // 旧筛选后回：含 id=1，不应覆盖新列表
    d2.resolve({ items: [battleFixture({ id: 1, result: 'lose' })], total: 1 })
    await flushPromises()

    const rows = wrapper.findAll('.el-table__row')
    // 行为断言：页面只显示新筛选的 id=99（胜）；旧响应 id=1（负）不得回灌
    expect(rows).toHaveLength(1)
    expect(rows[0].text()).toContain('99')
    expect(rows[0].text()).toContain('胜')
    expect(rows[0].text()).not.toContain('负')
    expect(vm.result).toBe('win')
    wrapper.unmount()
  })
})

/**
 * 第 60 轮：详情抽屉的请求序号守卫。
 * UsersView.openDetail 早有 detailReqSeq 守卫，BattlesView.openDetail 却没有：
 * 先点战报 A 的详情（慢请求），关闭抽屉再点战报 B（快请求），B 先渲染后
 * A 的迟到响应把 detail 改回 A —— 抽屉标题/上下文是 B，内容却是 A。
 */
describe('BattlesView 详情抽屉竞态（第 60 轮）', () => {
  type D = { promise: Promise<any>; resolve: (v: any) => void }
  function deferred(): D {
    let resolve!: (v: any) => void
    const promise = new Promise<any>((res) => { resolve = res })
    return { promise, resolve }
  }

  it('旧详情响应后到不得覆盖新打开的战报详情', async () => {
    const d1 = deferred() // 第一次点详情（战报 1），慢响应
    const d2 = deferred() // 关闭后打开战报 2，快响应
    let call = 0
    fetchBattleDetail.mockImplementation(() => {
      call += 1
      return call === 1 ? d1.promise : d2.promise
    })

    const wrapper = await mountBattles([
      battleFixture({ id: 1, nickname: '旧战报玩家' }),
      battleFixture({ id: 2, nickname: '新战报玩家' }),
    ])
    const detailBtns = () => wrapper.findAll('button').filter((b) => b.text() === '详情')
    expect(detailBtns().length).toBeGreaterThanOrEqual(2)

    // 打开战报 1：请求在飞
    await detailBtns()[0].trigger('click')
    await flushPromises()
    expect(call).toBe(1)

    // 关闭抽屉，紧接着打开战报 2
    await wrapper.findComponent(ElDrawer).vm.$emit('update:modelValue', false)
    await flushPromises()
    await detailBtns()[1].trigger('click')
    await flushPromises()
    expect(call).toBe(2)

    // 新详情（战报 2）先回
    d2.resolve({ battle: { ...detailBase, id: 2, nickname: '新战报玩家' } })
    await flushPromises()
    // 旧详情（战报 1）后回：不得覆盖新详情
    d1.resolve({ battle: { ...detailBase, id: 1, nickname: '旧战报玩家' } })
    await flushPromises()

    const vm = wrapper.vm as unknown as { detail: { id: number; nickname: string } | null }
    expect(vm.detail?.id).toBe(2)
    expect(vm.detail?.nickname).toBe('新战报玩家')
    wrapper.unmount()
  })
})

describe('BattlesView 星级非文本替代（第 81 轮）', () => {
  it('星级列给读屏提供可读文本，而非仅靠数星形（WCAG 1.1.1）', async () => {
    const wrapper = await mountBattles([
      battleFixture({ id: 1, stars: 3 }),
      battleFixture({ id: 2, result: 'lose', stars: 0 }),
    ])
    const rows = wrapper.findAll('.el-table__row')
    const starCell = rows[0].findAll('.el-table__cell').find((c) => c.text().includes('★'))
    expect(starCell).toBeDefined()
    const img = starCell!.find('[role="img"]')
    expect(img.exists()).toBe(true)
    expect(img.attributes('aria-label')).toBe('3 星')
    wrapper.unmount()
  })
})

describe('BattlesView 日期范围筛选（第 100 轮）', () => {
  it('日期范围查询把结束日原样传给 date_to（服务端含当天，不重复 +1）', async () => {
    const wrapper = await mountBattles([battleFixture()])
    const vm = wrapper.vm as unknown as { dateRange: [string, string] | null }
    vm.dateRange = ['2026-10-01', '2026-10-31']
    await wrapper.findAll('button').find((b) => b.text() === '筛选')!.trigger('click')
    await flushPromises()
    expect(fetchBattles).toHaveBeenLastCalledWith(
      expect.objectContaining({
        date_from: '2026-10-01',
        // 服务端 queryTimeEnd 对 YYYY-MM-DD 已 +1 天含整天；前端再 +1 会多算 11-01
        date_to: '2026-10-31',
      }),
    )
    wrapper.unmount()
  })
})

describe('BattlesView 加载失败不得伪装成空态', () => {
  it('列表拉取失败：展示持久错误提示条与重试入口，重试会再次请求', async () => {
    fetchBattles.mockRejectedValueOnce(new Error('战报服务不可用'))
    const router = await makeRouter()
    const wrapper = mount(BattlesView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()

    expect(wrapper.text(), '失败时必须明确说「加载失败」，不能只剩「没有匹配的战报」').toContain(
      '战报列表加载失败',
    )
    expect(wrapper.text()).toContain('战报服务不可用')
    const retry = wrapper.findAll('button').find((b) => b.text() === '重试')
    expect(retry, '失败态必须提供重试入口').toBeTruthy()

    fetchBattles.mockResolvedValueOnce({ items: [], total: 0 })
    await retry!.trigger('click')
    await flushPromises()
    expect(fetchBattles).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })
})
