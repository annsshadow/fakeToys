// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * RecomputesView 测试（R1 重算审计页）。
 *
 * ## 判读顺序上的先后
 *
 * 这个页面唯一不可替代的作用是回答「**现在还在拦吗**」。
 * 熔断触发后系统仍在重算、仍在记录、但**不再拒发**，
 * 而台账数字可能完全正常 —— 不单独指出来，值班的人会以为防护开着。
 *
 * 所以前两条用例守的就是这个，且**必须成对**：
 * 降级时要出现、没降级时不能出现。
 * 只写前一条的话，一个「永远显示告警」的实现也能全绿 ——
 * 而反复误报的告警等于没有告警。
 */
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { computed, ref } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { mountEl, settle, bodyText } from './helpers'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'

const fetchRecomputes = vi.fn()
const fetchRecomputeStats = vi.fn()
const fetchRecomputeMode = vi.fn()
const setRecomputeMode = vi.fn()
const exportRecomputesCsv = vi.fn()
const box = vi.hoisted(() => ({ confirm: vi.fn() }))

vi.mock('element-plus', async (importOriginal) => {
  const mod = await importOriginal<typeof import('element-plus')>()
  return { ...mod, ElMessageBox: box }
})

vi.mock('@/api', () => ({
  fetchRecomputes: (...a: unknown[]) => fetchRecomputes(...a),
  fetchRecomputeStats: (...a: unknown[]) => fetchRecomputeStats(...a),
  fetchRecomputeMode: (...a: unknown[]) => fetchRecomputeMode(...a),
  setRecomputeMode: (...a: unknown[]) => setRecomputeMode(...a),
  exportRecomputesCsv: (...a: unknown[]) => exportRecomputesCsv(...a),
}))

import RecomputesView from '@/views/RecomputesView.vue'

/** 一条台账行。字段名与后端 `service.RecomputeView` 的 json tag 一致。 */
function row(over: Record<string, unknown> = {}) {
  return {
    id: 1,
    battle_id: 900,
    user_id: 7,
    nickname: 'rc',
    level_id: 3,
    reported: { score: 100, kills: 10, duration_ms: 60000, hash: 'aa' },
    recomputed: { score: 100, kills: 10, duration_ms: 60000, hash: 'aa' },
    mismatched_fields: ['score'],
    mode: 'enforce',
    rejected: true,
    engine_version: 'skills-only/v1',
    created_at: '2026-10-14T00:00:00Z',
    ...over,
  }
}

function summary(over: Record<string, unknown> = {}) {
  return {
    mode: 'enforce',
    // 2026-10-21（二轮审计 P1）：两个 scope 分开报。
    //   mode / skills_mode —— S 段（真正拒发奖励的那一段），永不降级；
    //   engine_mode        —— 引擎侧，可被熔断降级。
    engine_mode: 'enforce',
    skills_mode: 'enforce',
    enforcing: true,
    configured_mode: 'enforce',
    demoted: false,
    demoted_reason: '',
    since: '2026-10-13T00:00:00Z',
    breaker_rate_permille: 20,
    breaker_min_samples: 200,
    totals: { total: 5000, mismatched: 1, rejected: 1, rate_permille: 0 },
    levels: [{ level_id: 3, total: 100, mismatched: 1, rate_permille: 10, max_user_mismatches: 1 }],
    ...over,
  }
}

beforeEach(() => {
  fetchRecomputes.mockReset()
  fetchRecomputeStats.mockReset()
  fetchRecomputeMode.mockReset()
  setRecomputeMode.mockReset()
  exportRecomputesCsv.mockReset()
  box.confirm.mockReset()
  box.confirm.mockResolvedValue(true)
  fetchRecomputes.mockResolvedValue({ items: [row()], total: 1 })
  fetchRecomputeStats.mockResolvedValue(summary())
  fetchRecomputeMode.mockResolvedValue({
    mode: 'enforce',
    engine_mode: 'enforce',
    skills_mode: 'enforce',
    enforcing: true,
    configured_mode: 'enforce',
    demoted: false,
    demoted_reason: '',
  })
})

async function mountView() {
  const wrapper = mountEl(RecomputesView)
  await settle(wrapper)
  return wrapper
}

describe('闸门状态：熔断告警（这个页面的核心）', () => {
  it('demoted=true 时顶部出现告警，且写明「不再拒发」与降级后的档位', async () => {
    fetchRecomputeStats.mockResolvedValue(
      summary({
        demoted: true,
        // 引擎侧被降级；S 段**没有**被降级。
        mode: 'enforce',
        engine_mode: 'shadow',
        skills_mode: 'enforce',
        enforcing: true,
        configured_mode: 'enforce',
        demoted_reason: '近 1000 次重算中 300 次不符（30%，上限 20‰）',
      }),
    )
    const wrapper = await mountView()
    const alert = wrapper.find('.el-alert')
    expect(alert.exists(), '熔断了却没有告警 —— 值班的人会以为防护还开着').toBe(true)
    const text = alert.text()
    expect(text).toContain('不再拒发奖励')
    // 必须同时出现「配置值」与「生效值」，否则分不清是配成 shadow 还是被降级的
    expect(text).toContain('enforce')
    expect(text).toContain('shadow')
    expect(text).toContain('30%')
    // 「人工升档」这个动作必须写在告警里，否则修完没人知道要改回去
    expect(text).toContain('人工')
    // ⚠️ 2026-10-21（二轮审计 P1）：熔断**只影响引擎侧**。
    // S 段（replay_skills）才是真正拒发奖励的那一段，且它永不降级。
    // 告警里若不说清这一点，运营会以为整个防护都关了 ——
    // 于是去查错的方向、甚至把不需要改的 S 段也改掉。
    expect(text).toContain('只影响引擎侧')
    expect(text).toContain('S 段')
  })

  it('demoted=false 时不出现告警（反复误报的告警等于没有告警）', async () => {
    fetchRecomputeStats.mockResolvedValue(
      summary({ demoted: false, mode: 'enforce', engine_mode: 'enforce', skills_mode: 'enforce' }),
    )
    const wrapper = await mountView()
    expect(wrapper.find('.el-alert').exists()).toBe(false)
  })

  it('配置值与生效值不同才显示「已被降级」注脚；配置成 shadow 则不算降级', async () => {
    // ⚠️ 两种情形数据上都是 `mode !== configured_mode`，
    //   但只有「本来配 enforce、被熔断降下来」才是要立刻处理的事故。
    //   「本来就配成 shadow」是运营自己的选择，不该被标成事故。
    //
    // 各自**独立挂载**：改 mock 之后必须重新 mount，
    // 因为 onMounted 只在挂载时拉一次，settle 不会重跑它。
    fetchRecomputeStats.mockResolvedValue(
      summary({
        demoted: true,
        mode: 'enforce',
        engine_mode: 'shadow',
        skills_mode: 'enforce',
        configured_mode: 'enforce',
      }),
    )
    const demoted = await mountView()
    expect(demoted.text()).toContain('已被降级')

    fetchRecomputeStats.mockResolvedValue(
      summary({
        demoted: false,
        mode: 'shadow',
        engine_mode: 'shadow',
        skills_mode: 'shadow',
        configured_mode: 'shadow',
      }),
    )
    const shadowByConfig = await mountView()
    expect(shadowByConfig.text()).not.toContain('已被降级')
    // 且确实显示了 shadow 档 —— 证明上面那条不是「什么都没渲染」
    expect(shadowByConfig.text()).toContain('shadow')
  })
})

describe('台账行的两处「不是 0」', () => {
  /**
   * 取**最后一张表**的行单元格。
   *
   * ⚠️ 页面里有两张表（按关卡分布 + 台账列表），
   *   直接 `findAll('.el-table__body td')` 会按文档顺序把两张表连起来数，
   *   于是「第 3 列是战报 id」这种断言会落到关卡表上 ——
   *   而且它**不会报错**，只会安静地比错对象（实测踩过：取到 '100'）。
   */
  function ledgerCells(wrapper: Awaited<ReturnType<typeof mountView>>) {
    const tables = wrapper.findAll('.el-table')
    expect(tables.length, '应当正好两张表（关卡分布 + 台账列表）').toBeGreaterThanOrEqual(2)
    return tables[tables.length - 1].findAll('.el-table__body td')
  }

  it('battle_id=0 显示「—」而不是 0（0 表示没有战报，不是战报 #0）', async () => {
    fetchRecomputes.mockResolvedValue({ items: [row({ battle_id: 0 })], total: 1 })
    const wrapper = await mountView()
    const cells = ledgerCells(wrapper)
    // 战报列是第 3 列（ID / 战报 / 用户…）
    expect(cells[1].text().trim()).toBe('—')
  })

  it('battle_id 有值时照常显示（否则上一条会被「全都不显示」满足）', async () => {
    fetchRecomputes.mockResolvedValue({ items: [row({ battle_id: 900 })], total: 1 })
    const wrapper = await mountView()
    expect(ledgerCells(wrapper)[1].text().trim()).toBe('900')
  })

  it('recomputed=null 显示「—」而不是 0 分（引擎未接入 ≠ 算出来是 0）', async () => {
    // 合法战斗里分数不可能算成 0，所以「没算」与「算出 0」必须能区分。
    fetchRecomputes.mockResolvedValue({ items: [row({ recomputed: null })], total: 1 })
    const wrapper = await mountView()
    const text = wrapper.text()
    expect(text).toContain('100 / 10 / 60000ms') // 上报侧
    expect(text).not.toContain('0 / 0 / 0ms') // 重算侧不能出现全 0
  })
})

describe('mode 与 rejected 分开显示', () => {
  it('rejected=true 显示「已拒发」', async () => {
    fetchRecomputes.mockResolvedValue({ items: [row({ mode: 'enforce', rejected: true })], total: 1 })
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('已拒发')
  })

  it('mode=enforce 但 rejected=false 显示「enforce（本次降级）」，而不是只显示 enforce', async () => {
    // 熔断可以把 enforce 下的单次处置降级 —— 两列不等正是这个信号。
    // 只显示 mode 的话，运营问「为什么这批没被拒」时页面上没有答案。
    fetchRecomputes.mockResolvedValue({ items: [row({ mode: 'enforce', rejected: false })], total: 1 })
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('enforce（本次降级）')
  })

  it('mode=shadow 时如实显示 shadow（与上一条区分开）', async () => {
    fetchRecomputes.mockResolvedValue({ items: [row({ mode: 'shadow', rejected: false })], total: 1 })
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('shadow')
    expect(wrapper.text()).not.toContain('本次降级')
  })
})

describe('漂移与作弊的形态提示', () => {
  it('不符集中在单一关卡且分属不同玩家 → 提示像引擎漂移', async () => {
    // max_user_mismatches 远小于 mismatched：不是某一个号在刷
    fetchRecomputeStats.mockResolvedValue(
      summary({
        levels: [{ level_id: 3, total: 100, mismatched: 60, rate_permille: 600, max_user_mismatches: 2 }],
      }),
    )
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('像引擎漂移')
  })

  it('不符几乎全来自同一个号 → 提示像作弊', async () => {
    fetchRecomputeStats.mockResolvedValue(
      summary({
        levels: [{ level_id: 3, total: 100, mismatched: 60, rate_permille: 600, max_user_mismatches: 60 }],
      }),
    )
    const wrapper = await mountView()
    expect(wrapper.text()).toContain('像作弊')
  })

  it('干净的关卡不给任何提示（不制造噪音，否则真出问题时没人看）', async () => {
    fetchRecomputeStats.mockResolvedValue(
      summary({
        levels: [{ level_id: 3, total: 100, mismatched: 0, rate_permille: 0, max_user_mismatches: 0 }],
      }),
    )
    const wrapper = await mountView()
    expect(wrapper.text()).not.toContain('像引擎漂移')
    expect(wrapper.text()).not.toContain('像作弊')
  })
})

describe('阈值来自服务端，不在前端另设一个', () => {
  /**
   * 按**文本**定位那个比率标签。
   *
   * ⚠️ 第一版写的是 `findAll('.el-tag--danger').length > 0`，
   *   变异验证时它**存活了** —— 因为页面上「不符字段」那一列也是 danger 色，
   *   那个断言每次都被无关元素满足。
   *   换句话说它是个装饰品：把 `rateType` 里的下发值换成硬编码 20，它照样绿。
   *
   *   所以必须按文本锁定到比率标签本身。
   */
  function rateTag(wrapper: Awaited<ReturnType<typeof mountView>>, text: string) {
    return wrapper.findAll('.el-tag').find((t) => t.text().trim() === text)
  }

  it('低于阈值 → 不是危险色', async () => {
    // 19‰ = 1.9%，服务端阈值 20‰ → 不到一半阈值 → success
    fetchRecomputeStats.mockResolvedValue(
      summary({ breaker_rate_permille: 20, totals: { total: 1000, mismatched: 19, rejected: 19, rate_permille: 19 } }),
    )
    const wrapper = await mountView()
    const tag = rateTag(wrapper, '1.9%')
    expect(tag, '页面上找不到不符率标签').toBeTruthy()
    expect(tag!.classes()).not.toContain('el-tag--danger')
  })

  it('阈值改了以后严重度跟着变（证明它读的是下发值而不是硬编码）', async () => {
    // 同一个 19‰：服务端把阈值设成 10‰ 时就该变红。
    // 变异验证把 `rateType` 里的下发值换成硬编码 20 后，
    // 第一版断言**没红**（被「不符字段」列的 danger 标签满足）。
    fetchRecomputeStats.mockResolvedValue(
      summary({ breaker_rate_permille: 10, totals: { total: 1000, mismatched: 19, rejected: 19, rate_permille: 19 } }),
    )
    const wrapper = await mountView()
    const tag = rateTag(wrapper, '1.9%')
    expect(tag, '页面上找不到不符率标签').toBeTruthy()
    expect(tag!.classes(), '阈值 10‰ 时 19‰ 应该已经算危险 —— 若这里不红，说明前端硬编码了阈值').toContain(
      'el-tag--danger',
    )
  })
})

describe('部分失败时的降级行为', () => {
  it('总账接口挂了仍要显示台账列表（概览失败不该连证据一起丢）', async () => {
    fetchRecomputeStats.mockRejectedValue(new Error('boom'))
    const wrapper = await mountView()
    // 列表仍在
    expect(wrapper.text()).toContain('已拒发')
    // 且给了明确提示，而不是静默
    expect(bodyText()).toContain('总账加载失败')
  })

  it('列表接口挂了要提示，且不假装有数据', async () => {
    fetchRecomputes.mockRejectedValue(new Error('boom'))
    await mountView()
    expect(bodyText()).toContain('重算台账加载失败')
  })
})

describe('筛选参数', () => {
  it('默认只看不符，且带上窗口/分页以外的筛选键', async () => {
    await mountView()
    const params = fetchRecomputes.mock.calls[0][0]
    expect(params.only_mismatch).toBe(true)
    expect(params.limit).toBe(50)
  })

  it('总账按所选时间窗请求（熔断看 10 分钟、漂移看 24 小时，两个尺度）', async () => {
    await mountView()
    expect(fetchRecomputeStats.mock.calls[0][0]).toBe(24)
  })
})

describe('重算台账 CSV 导出（新一轮第 45 轮）', () => {
  it('点击导出 CSV：按当前筛选参数调用接口并触发下载', async () => {
    const wrapper = await mountView()
    exportRecomputesCsv.mockResolvedValue(new Blob(['\uFEFFid,user_id\n1,9\n']))

    // 设置用户/关卡筛选
    const vm = wrapper.vm as unknown as { userId: number; levelId: number }
    vm.userId = 7
    vm.levelId = 3
    await wrapper.findAll('button').find((b) => b.text() === '筛选')!.trigger('click')
    await flushPromises()

    const btn = wrapper.findAll('button').find((b) => b.text() === '导出 CSV')
    expect(btn, '找不到「导出 CSV」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(exportRecomputesCsv).toHaveBeenCalledWith({
      user_id: 7,
      level_id: 3,
      only_mismatch: true,
    })
    expect(bodyText()).toContain('已导出')
    wrapper.unmount()
  })

  it('导出失败：弹出错误消息', async () => {
    const wrapper = await mountView()
    exportRecomputesCsv.mockRejectedValueOnce(new Error('导出服务不可用'))

    const btn = wrapper.findAll('button').find((b) => b.text() === '导出 CSV')
    await btn!.trigger('click')
    await flushPromises()

    expect(bodyText()).toContain('导出失败：导出服务不可用')
    wrapper.unmount()
  })
})

describe('RecomputesView 复制 battle_id（第 88 轮）', () => {
  it('点击「复制 battle_id」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountView()
    const btn = wrapper.findAll('button').find((b) => b.text() === '复制 battle_id')
    expect(btn, '找不到「复制 battle_id」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('900')
    expect(bodyText()).toContain('已复制 battle_id 900')
    wrapper.unmount()
  })

  it('battle_id=0 的行不渲染复制按钮', async () => {
    fetchRecomputes.mockResolvedValue({ items: [row({ battle_id: 0 })], total: 1 })
    const wrapper = await mountView()
    expect(wrapper.findAll('button').find((b) => b.text() === '复制 battle_id')).toBeUndefined()
    wrapper.unmount()
  })
})

describe('RecomputesView 用户跳转用户详情（第 96 轮）', () => {
  it('点击用户昵称：跳转 /admin/users 并携带 user_id', async () => {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/recomputes', component: { template: '<div />' } },
        { path: '/admin/users', component: { template: '<div />' } },
      ],
    })
    await router.push('/recomputes')
    await router.isReady()

    const wrapper = mountEl(RecomputesView, { global: { plugins: [router] } })
    await settle(wrapper)
    await flushPromises()

    const link = wrapper.find('.el-table \.el-button.is-link')
    expect(link.exists(), '找不到重算用户链接').toBe(true)

    await link.trigger('click')
    await flushPromises()

    expect(router.currentRoute.value.path).toBe('/admin/users')
    expect(router.currentRoute.value.query.user_id).toBe('7')
    wrapper.unmount()
  })
})

describe('筛选应重置台账分页（第 57 轮）', () => {
  it('在第 3 页改筛选后点「筛选」：offset 回到 0，避免新筛选的小结果集被误判为空', async () => {
    // 分页器 v-if=total>50，给足总数让翻页状态真实存在。
    fetchRecomputes.mockResolvedValue({ items: [row()], total: 500 })
    const wrapper = await mountView()
    const vm = wrapper.vm as unknown as { ledgerPage: number; userId: number | undefined }

    // 运营已经翻到第 3 页（offset=100）。
    vm.ledgerPage = 3
    await flushPromises()

    // 改筛选条件后点「筛选」。
    vm.userId = 42
    const btn = wrapper.findAll('button').find((b) => b.text() === '筛选')
    expect(btn, '找不到「筛选」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    const last = fetchRecomputes.mock.calls[fetchRecomputes.mock.calls.length - 1][0]
    expect(last.user_id, '筛选条件未生效，测试没有触发到正确请求').toBe(42)
    expect(
      last.offset,
      '改筛选后仍停在旧页：offset 不为 0，新筛选只有几条时会被误判为「无不符记录」',
    ).toBe(0)
    wrapper.unmount()
  })
})
describe('RecomputesView 台账筛选竞态（第 75 轮）', () => {
  it('旧筛选慢响应后到不得覆盖新筛选的台账（第 75 轮）', async () => {
    type Deferred = { promise: Promise<unknown>; resolve: (v: unknown) => void }
    const deferred = (): Deferred => {
      let resolve!: (v: unknown) => void
      const promise = new Promise<unknown>((r) => { resolve = r })
      return { promise, resolve }
    }
    // 挂载并完成初次加载，再替换 mock 为两个可控 deferred。
    const wrapper = await mountView()
    const vm = wrapper.vm as unknown as {
      userId: number | undefined
      rows: Array<{ id: number; nickname: string }>
      load: () => Promise<void>
    }
    const dOld = deferred()
    const dNew = deferred()
    fetchRecomputes.mockReset()
      .mockReturnValueOnce(dOld.promise)
      .mockReturnValueOnce(dNew.promise)
    // 先发旧筛选（user_id=1），再发新筛选（user_id=2）。
    vm.userId = 1
    const pOld = vm.load()
    vm.userId = 2
    const pNew = vm.load()
    // 新筛选响应先到，旧筛选慢响应后到。
    dNew.resolve({ items: [row({ id: 99, nickname: '新筛选玩家' })], total: 1 })
    await flushPromises()
    dOld.resolve({ items: [row({ id: 1, nickname: '旧筛选玩家' })], total: 1 })
    await Promise.all([pOld, pNew])
    await flushPromises()
    expect(vm.rows.length, '台账应显示一条记录').toBe(1)
    expect(vm.rows[0].nickname, '旧筛选慢响应覆盖了新筛选结果').toBe('新筛选玩家')
    wrapper.unmount()
  })
})

describe('RecomputesView 总账统计窗口竞态（第 91 轮）', () => {
  it('旧窗口慢响应后到不得覆盖新窗口的 summary', async () => {
    type Deferred = { promise: Promise<unknown>; resolve: (v: unknown) => void }
    const deferred = (): Deferred => {
      let resolve!: (v: unknown) => void
      const promise = new Promise<unknown>((r) => { resolve = r })
      return { promise, resolve }
    }
    const wrapper = await mountView()
    const vm = wrapper.vm as unknown as {
      hours: number
      summary: { totals: { total: number } } | null
      loadStats: () => Promise<void>
    }
    const dOld = deferred()
    const dNew = deferred()
    fetchRecomputeStats.mockReset()
      .mockReturnValueOnce(dOld.promise)
      .mockReturnValueOnce(dNew.promise)
    // 先切到旧窗口（1 小时），再切到新窗口（24 小时），两次 loadStats 真实并发
    vm.hours = 1
    const pOld = vm.loadStats()
    vm.hours = 24
    const pNew = vm.loadStats()
    // 新窗口响应先到，旧窗口慢响应后到
    dNew.resolve(summary({ totals: { total: 2424, mismatched: 0, rejected: 0, rate_permille: 0 } }))
    await flushPromises()
    dOld.resolve(summary({ totals: { total: 1001, mismatched: 0, rejected: 0, rate_permille: 0 } }))
    await Promise.all([pOld, pNew])
    await flushPromises()
    expect(vm.summary?.totals.total, '旧窗口慢响应覆盖了新窗口 summary').toBe(2424)
    wrapper.unmount()
  })
})

describe('RecomputesView 加载失败不得伪装成空态（t242）', () => {
  it('台账拉取失败：DOM 里保留错误原文与重试入口，重试请求次数 +1', async () => {
    fetchRecomputes.mockRejectedValueOnce(new Error('台账服务不可用'))
    const wrapper = await mountView()

    expect(wrapper.text(), '失败时必须留下可读错误，而不是只剩空态').toContain('重算台账加载失败')
    expect(wrapper.text()).toContain('台账服务不可用')
    const retry = wrapper.findAll('button').find((b) => b.text() === '重试')
    expect(retry, '失败态必须提供重试入口').toBeTruthy()

    await retry!.trigger('click')
    await settle(wrapper)
    expect(fetchRecomputes).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })

  // t964：深分页 offset 封顶后，视图必须解释「为什么翻不下去」，而不是静默截断。
  // 与前端 R97 口径一致：offset > 25,000 会被后端 400，页码排在最后一页合法起点，
  // 但用户看不到原因 —— 这里要求出现一行中文提示，引导用筛选缩小范围。
  it('total 超过 offset 上界：出现 role=status 的封顶提示并引导筛选', async () => {
    fetchRecomputes.mockResolvedValue({ items: [row()], total: 1_000_000 })
    const wrapper = await mountView()
    const hint = wrapper.findAll('[role="status"]').find((n) => n.text().includes('仅能浏览前'))
    expect(hint, '封顶后必须给出可见提示，不能让运营以为没有更早的数据').toBeTruthy()
    expect(hint!.text()).toContain('筛选')
    wrapper.unmount()
  })

  it('total 未超上界：不出现封顶提示（不误报）', async () => {
    fetchRecomputes.mockResolvedValue({ items: [row()], total: 120 })
    const wrapper = await mountView()
    expect(wrapper.text(), '数据未触顶时不该出现误导性的封顶提示').not.toContain('仅能浏览前')
    wrapper.unmount()
  })
})

describe('RecomputesView 档位切换的只读守卫（t13）', () => {
  it('readonly 账号直接调用 switchMode：不弹确认、不发写请求', async () => {
    const wrapper = mount(RecomputesView, {
      global: {
        plugins: [ElementPlus],
        provide: {
          [ADMIN_ROLE_KEY]: {
            role: ref('readonly'),
            name: ref('只读账号'),
            isReadonly: computed(() => true),
          },
        },
      },
    })
    await settle(wrapper)
    const vm = wrapper.vm as unknown as { switchMode: (next: string) => Promise<void> }

    await vm.switchMode('off')
    await flushPromises()

    expect(box.confirm, '只读账号连切档确认都不该出现').not.toHaveBeenCalled()
    expect(setRecomputeMode, '只读账号不得发出切档写请求，守卫必须在函数级 fail-closed')
      .not.toHaveBeenCalled()
    wrapper.unmount()
  })

  // t24：t20 复核发现可写路径没有常驻用例（临时用例验证后已删）。这里补一条，
  // 钉住「守卫只拦只读」：可写账号仍必须先确认、再以期望档位发一次写请求。
  it('可写账号调用 switchMode：先弹确认，再以目标档位发一次写请求', async () => {
    setRecomputeMode.mockResolvedValue({
      mode: 'off',
      engine_mode: 'off',
      skills_mode: 'off',
      enforcing: false,
      configured_mode: 'off',
      demoted: false,
      demoted_reason: '',
    })
    const wrapper = mount(RecomputesView, {
      global: {
        plugins: [ElementPlus],
        provide: {
          [ADMIN_ROLE_KEY]: {
            role: ref('admin'),
            name: ref('管理员'),
            isReadonly: computed(() => false),
          },
        },
      },
    })
    await settle(wrapper)
    const vm = wrapper.vm as unknown as { switchMode: (next: string) => Promise<void> }

    await vm.switchMode('off')
    await flushPromises()

    expect(box.confirm, '可写账号切档前必须有一次显式确认').toHaveBeenCalledTimes(1)
    expect(setRecomputeMode, '可写账号应恰好发出一次切档写请求').toHaveBeenCalledTimes(1)
    expect(setRecomputeMode).toHaveBeenCalledWith('off')
    wrapper.unmount()
  })
})
