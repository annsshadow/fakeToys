// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 选关页（stage.vue）组件测试。
 * 覆盖：章节切换、关卡选择与详情卡、startLabel 四种文案、startBattle 的
 * 守卫分支（未选关 / 未解锁 / 体力不足 / 正常导航）、onLoad query 解析、
 * 卡关诊断的"可用 / unclear / 失败"三分支。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Stage from './stage.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { triggerUniHook } from '../../test/uni-app-stub'
import { mountPage } from '../../test/page'
import { makeConfig, makeEnemy, makeLevel } from '../../test/fixtures'
import { isSfxUnlocked, __resetSfxForTest } from '@/audio/sfx'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchLevel: vi.fn(),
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
  diagnose: vi.fn(),
  fetchMyStars: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

let um: ReturnType<typeof installUniMock>

beforeEach(() => {
  um = installUniMock()
  __resetSfxForTest() // 音效解锁态是模块级单例，用例之间必须复位
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  // 带地形与 BOSS 标记的关卡，驱动关卡格 class 分支
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({
      levels: [
        makeLevel({ id: 1, chapter: 1 }),
        makeLevel({ id: 2, chapter: 1, terrain: [{ kind: 'oil_drum', x: 600, y: 600, param: 50 }] }),
        makeLevel({ id: 3, chapter: 2, is_boss: true }),
        makeLevel({ id: 4, chapter: 2, terrain: [{ kind: 'alien_kind' as any, x: 1, y: 1, param: 1 }] }),
      ],
    }),
    serverTimeMs: 0,
  })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 30, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  // ⚠️ 这里的字段名必须与**服务端真实响应**一致（snake_case），
  // 而不是与 stage.vue 的读取代码「互相迁就」。
  //
  // 2026-10-20 之前，服务端 `domain.Diagnose` 漏了 json tag、实际下发
  // PascalCase，而客户端读小写 —— 诊断卡整张空白。当时这条 mock 用的
  // 是小写（与客户端代码自洽），于是测试全绿，缺陷一路活到文档阶段。
  //
  // 判据：mock 数据的形状是**契约**，不是测试的自便。
  // 服务端有 TestDiagnoseJSONShapeIsSnakeCase 钉住它的序列化输出，
  // 两件事必须同时成立，单端自洽证明不了任何事。
  mockApi.diagnose.mockResolvedValue({
    stage: 'mid_game',
    confidence: 80,
    title: '反应链不足',
    detail: '技能元素单一',
    suggestions: ['补一种元素'],
    // 2026-10-21（P2-7）：连续失败次数由**服务端**算，客户端不再编。
    // `stuck` 才是「要不要显示这张卡」的判据 ——
    // 此前客户端无条件显示，于是每个玩家第一次进关都看到「卡关诊断」。
    failed_times: 3,
    stuck: true,
  })
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

  /**
   * 2026-10-21（P4-4）：地形**机制**。
   *
   * `TERRAIN_DESCR`（5 种地形的机制说明）此前**零 UI 消费** ——
   * 选关页只显示地形**名字**，玩家无从知道油桶/潮汐闸/旋翼/崩塌掩体/蓄能塔
   * 分别做什么，于是「这关有地形」看起来只是个图标。
   */
  it('P4-4：选关详情显示地形机制说明，而不只是地形名', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { level: '2' })
    await flushPromises()
    const text = wrapper.text()
    // 地形名 + 机制说明都在
    expect(text).toContain('油桶')
    // TERRAIN_DESCR.oil_drum 的真实文案：
    // 「受到焰元素命中即引燃，爆炸并生成 8 秒火区」
    expect(text).toMatch(/焰元素|引燃/)
    expect(text).toMatch(/火区/)
    wrapper.unmount()
  })

  /**
   * R8 真浏览器审计：服务端配置里同一关可出现两个同类地形（例如第 59 关
   * 有两个 charge_tower），旧实现把每次出现都当独立关卡，索引显示
   * 「第 59、59 关 等 14 关」。玩家找不到第 59 关在哪，统计也虚高。
   */
  it('R8 地形关索引同一关重复出现的同类地形只计一次', async () => {
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: makeConfig({
        levels: [
          makeLevel({ id: 22, chapter: 1, terrain: [
            { kind: 'collapse_wall', x: 1, y: 1, param: 1 },
            { kind: 'charge_tower', x: 2, y: 2, param: 2 },
            { kind: 'collapse_wall', x: 3, y: 3, param: 3 },
          ] }),
          makeLevel({ id: 59, chapter: 1, terrain: [
            { kind: 'charge_tower', x: 4, y: 4, param: 4 },
            { kind: 'oil_drum', x: 5, y: 5, param: 5 },
            { kind: 'charge_tower', x: 6, y: 6, param: 6 },
          ] }),
        ],
      }),
      serverTimeMs: 0,
    })
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    const rows = wrapper.findAll('.ti-row').map((r) => r.text())
    const collapse = rows.find((t) => t.includes('崩塌掩体')) ?? ''
    const charge = rows.find((t) => t.includes('蓄能塔')) ?? ''
    expect(collapse).toContain('第 22 关')
    expect(collapse).not.toContain('22、22')
    expect(collapse).not.toContain('等 2 关')
    expect(charge).toContain('第 22、59 关')
    expect(charge).not.toContain('59、59')
    expect(charge).not.toContain('等 4 关')
    wrapper.unmount()
  })


  /**
   * R8 真浏览器审计：第 98 关敌人组成只写「浮空囊 ×6」「铁罐炮 ×3」，
   * 玩家看不出要带对空/远程应对手段。关卡配置本就有 fly_height / burrow /
   * attack_range / is_boss，预览应直接标注威胁类型。
   */
  it('R8 敌人组成预览标注飞行、潜地、远程与首领威胁类型', async () => {
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: makeConfig({
        levels: [makeLevel({ id: 1, chapter: 1 })],
        enemies: [
          makeEnemy({ id: 13, name: '浮空囊', fly_height: 180 }),
          makeEnemy({ id: 17, name: '潜地者', burrow: true }),
          makeEnemy({ id: 10, name: '铁罐炮', attack_range: 500 }),
          makeEnemy({ id: 22, name: '白垩母皇', is_boss: true }),
        ],
      }),
      serverTimeMs: 0,
    })
    mockApi.fetchLevel.mockResolvedValue({
      waves: [{ spawns: [
        { enemy_id: 13, count: 6 },
        { enemy_id: 17, count: 2 },
        { enemy_id: 10, count: 3 },
        { enemy_id: 22, count: 1 },
      ] }],
    } as any)
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { level: 1 })
    await flushPromises()
    const spawns = wrapper.findAll('.wave-spawn').map((s) => s.text())
    expect(spawns.some((s) => s.includes('浮空囊') && s.includes('[飞行]'))).toBe(true)
    expect(spawns.some((s) => s.includes('潜地者') && s.includes('[潜地]'))).toBe(true)
    expect(spawns.some((s) => s.includes('铁罐炮') && s.includes('[远程]'))).toBe(true)
    expect(spawns.some((s) => s.includes('白垩母皇') && s.includes('[首领]'))).toBe(true)
    wrapper.unmount()
  })


/**
 * R8 缺口①：星级口径诚实解释。数值只能来自配置（max_score / star_targets），
 * 禁止写死 11941 / 20187 等具体关卡数字；必须解释按满分百分比给星与非单调。
 */
it('R8 星级口径说明卡展示配置满分/1★门槛与百分比口径，不写死关卡数字', async () => {
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({
      levels: [makeLevel({ id: 98, chapter: 1, max_score: 33646, star_targets: [20187, 28000, 33000], difficulty: 1500, wave_count: 7 })],
    }),
    serverTimeMs: 0,
  })
  const { wrapper } = mountPage(Stage)
  await flushPromises()
  triggerUniHook(wrapper.vm, 'onLoad', { level: 98 })
  await flushPromises()
  const text = wrapper.text()
  const card = wrapper.find('.star-rule-card')
  expect(card.exists(), '缺少 .star-rule-card 星级口径说明卡').toBe(true)
  expect(card.text()).toContain('按本关满分百分比给星')
  expect(card.text()).toMatch(/本关满分\s*33646/)
  expect(card.text()).toMatch(/1★门槛\s*20187/)
  expect(card.text()).toMatch(/约满分的60%|约 60%/)
  expect(card.text()).toContain('关卡难度仍逐级上升')
  expect(card.text()).toContain('难度 1500‰')
  expect(card.text()).toContain('波次 7')
  expect(text).not.toMatch(/11941|39132|65220/)
  wrapper.unmount()
})

/** R8 缺口②：难度曲线标注 boss / 新敌种首现 / 地形变化；r5AiStage 不得再称「本章最大跳变」。 */
it('R8 难度曲线按机制拐点标注 boss/新敌种/地形，r5AiStage 改为机制节奏说明', async () => {
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({
      levels: [
        makeLevel({ id: 95, chapter: 1, difficulty: 1000, is_boss: true }),
        makeLevel({ id: 96, chapter: 1, difficulty: 1033, terrain: [{ kind: 'charge_tower', x: 1, y: 1, param: 1 }] }),
        makeLevel({ id: 98, chapter: 1, difficulty: 1066 }),
      ],
      enemies: [makeEnemy({ id: 13, name: '浮空囊', fly_height: 180 })],
    }),
    serverTimeMs: 0,
  })
  mockApi.fetchLevel.mockResolvedValue({
    waves: [{ spawns: [{ enemy_id: 13, count: 6 }] }],
  } as any)
  const { wrapper } = mountPage(Stage)
  await flushPromises()
  triggerUniHook(wrapper.vm, 'onLoad', { level: 98 })
  await flushPromises()
  const curve = wrapper.find('.diff-curve-card')
  expect(curve.exists()).toBe(true)
  const markers = wrapper.findAll('.diff-milestone')
  expect(markers.length).toBeGreaterThanOrEqual(2)
  const markerText = markers.map((m) => m.text()).join(' | ')
  expect(markerText).toMatch(/首领|BOSS|boss/i)
  expect(markerText).toMatch(/飞行|浮空囊/)
  expect(markerText).toMatch(/蓄能塔|地形/)
  // 回归：当前关的敌种不能伪造成整章每一关的"首现"；只有一个关卡带敌种标记
  const enemyMarkers = wrapper.findAll('.diff-milestone').filter((m) => m.text().includes('本关敌种'))
  expect(enemyMarkers.length).toBeGreaterThan(0)
  for (const m of enemyMarkers) expect(m.text()).toContain('第 98 关')
  const aiText = wrapper.find('.r5-ai-stage').exists() ? wrapper.find('.r5-ai-stage').text() : wrapper.text()
  expect(aiText).not.toContain('本章最大跳变')
  expect(aiText).not.toContain('+33‰')
  expect(aiText).toMatch(/机制|拐点|节奏/)
  const aiBasis = wrapper.find('.r3-ai-basis')
  expect(aiBasis.exists()).toBe(true)
  expect(aiBasis.text()).toMatch(/关卡首领/)
  expect(aiBasis.text()).toMatch(/敌种/)
  expect(aiBasis.text()).toMatch(/地形配置/)
  expect(aiBasis.text()).not.toMatch(/is_boss|敌种 id|地形 id/)
  wrapper.unmount()
})

describe('stage.vue 选关页', () => {
  it('挂载后默认选中可解锁关（第 1 关），详情卡与开始按钮齐全，诊断可用时展示', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    // 2026-10-21（P2-7）：失败次数不再由客户端**硬编码成 2** ——
    // 那让每个玩家第一次进关都看到「卡关诊断」卡片。
    // 现在服务端算这个数，客户端不再编。
    expect(mockApi.diagnose).toHaveBeenCalledWith(1)
    expect(wrapper.text()).toContain('第 1 关 · 测试关')
    expect(wrapper.text()).toContain('防线血量')
    expect(wrapper.text()).toContain('1000‰') // difficulty
    expect(wrapper.text()).toContain('1★ 100') // star_targets
    expect(wrapper.find('.btn-primary').text()).toBe('开始战斗（消耗 6 体力）')
    // 诊断卡
    expect(wrapper.text()).toContain('卡关诊断')
    expect(wrapper.text()).toContain('置信度 80%')
    expect(wrapper.text()).toContain('补一种元素')
    // 章节徽标：第 2 关地形、BOSS 关在第 2 章
    expect(wrapper.find('.level-badge.terrain').exists()).toBe(true)
    expect(wrapper.text()).not.toContain('BOSS')
  })

  it('诊断返回 unclear → 不展示诊断卡；诊断失败 → 静默不阻塞', async () => {
    mockApi.diagnose.mockResolvedValue({
      stage: 'unclear',
      title: '',
      detail: '',
      suggestions: [],
      confidence: 0,
      failed_times: 0,
      stuck: false,
    })
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    expect(wrapper.text()).not.toContain('卡关诊断')

    mockApi.diagnose.mockRejectedValue(new Error('诊断不可用'))
    triggerUniHook(wrapper.vm, 'onLoad') // query 缺省（undefined）→ level 0 → 默认选中
    await flushPromises()
    expect(um.mock.showToast).not.toHaveBeenCalled() // 不阻塞选关
  })

  it('switchChapter：点击章节 chip 切换关卡集合并重置选中与诊断', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    const chips = wrapper.findAll('.chapter-chip')
    expect(chips.length).toBe(2)
    await chips[1]!.trigger('click')
    await flushPromises()
    // 第 2 章的两关，且带 BOSS/地形徽标
    const cells = wrapper.findAll('.level-cell')
    expect(cells.length).toBe(2)
    expect(cells[0]!.classes()).toContain('boss')
    expect(wrapper.find('.stage-hero-cta').text()).toContain('第 3 关')
    expect(wrapper.find('.stage-hero-cta').text()).toContain('未解锁')
    expect(cells[1]!.classes()).toContain('terrain')
    expect(wrapper.text()).not.toContain('卡关诊断') // diagnoseInfo 被重置
  })

  it('enter：点击关卡格选中并显示该关详情（含地形名与未知地形回退）', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    await wrapper.findAll('.chapter-chip')[1]!.trigger('click')
    await wrapper.findAll('.level-cell')[1]!.trigger('click') // 第 4 关（未知地形）
    await flushPromises()
    expect(wrapper.text()).toContain('第 4 关 · 测试关')
    expect(wrapper.text()).toContain('alien_kind') // TERRAIN_NAME 未命中 → 原文
  })

  /**
   * 2026-10-21（P2-7）：服务端说「没卡住」时，诊断卡**不显示**。
   *
   * 这是本次修复的核心判据：此前客户端无条件显示这张卡，
   * 于是每个玩家第一次进关都看到「卡关诊断」——
   * 一张对所有人说同一句话的卡片。
   */
  it('服务端说没卡住时不显示诊断卡', async () => {
    mockApi.diagnose.mockResolvedValue({
      stage: 'no_element',
      confidence: 60,
      title: '这一局没打出任何元素',
      detail: '元素伤害占比 0%',
      suggestions: ['带上元素技能'],
      failed_times: 0,
      stuck: false,
    })
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    expect(wrapper.text()).not.toContain('卡关诊断')
    wrapper.unmount()
  })

  it('startLabel：未选关 / 未解锁 / 体力不足 三种文案', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    // 未选关（query 指向不存在的关 → selected 为 null）
    triggerUniHook(wrapper.vm, 'onLoad', { level: '99' })
    await flushPromises()
    expect(wrapper.find('.btn-primary').text()).toBe('未选择关卡')
    // 诊断此时回退用 unlockedLevel
    // 2026-10-21（P2-7）：失败次数不再由客户端**硬编码成 2** ——
    // 那让每个玩家第一次进关都看到「卡关诊断」卡片。
    // 现在服务端算这个数，客户端不再编。
    expect(mockApi.diagnose).toHaveBeenCalledWith(1)

    // selected 为 null 时点击开始：守卫直接返回，不 toast 不导航
    await wrapper.find('.btn-primary').trigger('click')
    expect(um.mock.showToast).not.toHaveBeenCalled()
    expect(um.mock.navigateTo).not.toHaveBeenCalled()

    // 未解锁：进入第 2 关之后 maxStage 停在 1 → 第 3 关锁定
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' })
    await flushPromises()
    expect(wrapper.find('.btn-primary').text()).toBe('第 3 关未解锁')

    // 体力不足（第 1 关消耗 6，体力清零）
    store.wallet.energy = 0
    triggerUniHook(wrapper.vm, 'onLoad', { level: '1' })
    await flushPromises()
    expect(wrapper.find('.btn-primary').text()).toBe('体力不足')
  })

  it('startBattle：不可进入 + 体力不足 → toast；不可进入 + 体力充足 → 静默返回', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { level: '3' }) // 第 3 关未解锁
    await flushPromises()

    store.wallet.energy = 0
    await wrapper.find('.btn-primary').trigger('click')
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '体力不足', icon: 'none' })
    expect(um.mock.navigateTo).not.toHaveBeenCalled()

    // 体力充足但未解锁：静默 return，无 toast 无导航
    store.wallet.energy = 30
    await wrapper.find('.btn-primary').trigger('click')
    expect(um.mock.navigateTo).not.toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledTimes(1)
  })

  it('体力不足不误开战，刷新余额后再次点击才进入所选关卡', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    store.setMaxStage(1) // unlockedLevel = 2
    triggerUniHook(wrapper.vm, 'onLoad', { level: '2' })
    await flushPromises()
    store.wallet.energy = 0
    await wrapper.find('.btn-primary').trigger('click')
    expect(um.mock.navigateTo).not.toHaveBeenCalled()
    await flushPromises()
    expect(store.wallet.energy).toBe(30)
    await wrapper.find('.btn-primary').trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/pages/battle/battle?level=2' }),
    )
  })

  it('startBattle：双击只导航一次', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    store.setMaxStage(1)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '2' })
    await flushPromises()
    const btn = wrapper.find('.btn-primary')
    await btn.trigger('click')
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)
    expect(um.mock.navigateTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/pages/battle/battle?level=2' }),
    )
  })

  // t654：导航在途锁在 fail/complete 后必须复位。旧代码只在 onShow 复位，
  // 一次 navigateTo 失败会让锁永久停在 true —— 玩家再点「开始战斗」被挡死，
  // 只能退出重进。这条钉住「失败后再次点击能重新导航」。
  it('startBattle：导航失败后复位锁，再次点击可重新导航', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    store.setMaxStage(1)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '2' })
    await flushPromises()
    const btn = wrapper.find('.btn-primary')

    // 第一击：navigateTo 失败 → 触发 fail 回调（旧代码没注册，锁残留）。
    um.mock.navigateTo.mockImplementationOnce((opts: any) => opts?.fail?.())
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(1)

    // 第二击：锁应已复位 → 能再次发起导航。旧代码锁残留时被 if 挡住，
    // navigateTo 仍为 1 次，断言失败（红）。
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(2)
  })

  it('startBattle：navigateTo 同步抛异常后复位锁，再次点击可重新导航', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    store.setMaxStage(1)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '2' })
    await flushPromises()
    const btn = wrapper.find('.btn-primary')

    um.mock.navigateTo.mockImplementationOnce(() => { throw new Error('navigateTo boom') })
    await btn.trigger('click') // 同步抛错被 catch 吞掉，不应让点击冒泡成测试失败
    await btn.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledTimes(2)
  })

  // 音效解锁（2026-10-23）：整条音效链的唯一闸门。
  //
  // 删掉 `startBattle` 里那行 `unlockSfx()`，`playSfx` 永远在第一行
  // `if (!unlocked || muted) return` 返回 —— 没有报错、没有视觉变化、
  // 所有测试绿，线上整局静音。所以必须有一条断言盯着这个手势点。
  it('startBattle：在用户手势里解锁音频（否则整局静音且无任何报错）', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    store.setMaxStage(1)
    triggerUniHook(wrapper.vm, 'onLoad', { level: '2' })
    await flushPromises()

    expect(isSfxUnlocked()).toBe(false) // 进页面前未解锁
    await wrapper.find('.btn-primary').trigger('click')
    expect(isSfxUnlocked()).toBe(true)
  })

  it('onMounted：未登录时自动登录', async () => {
    mountPage(Stage)
    await flushPromises()
    expect(mockApi.guestLogin).toHaveBeenCalledTimes(1)
  })

  it('星级以服务端为准：/me/stars 下发后，已清关卡点亮 stars 行与 cleared 标记', async () => {
    mockApi.fetchMyStars.mockResolvedValue({ stars: { 1: 2, 2: 3 } })
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    expect(mockApi.fetchMyStars).toHaveBeenCalledTimes(1)
    const cells = wrapper.findAll('.level-cell')
    // 第 1 关 2 星 / 第 2 关 3 星，都在第 1 章
    expect(cells[0]!.classes()).toContain('cleared')
    expect(cells[0]!.findAll('.stars .star').length).toBe(3)
    expect(cells[0]!.find('.stars .star.off').exists()).toBe(true) // 第 3 颗灰
    expect(cells[1]!.find('.stars .star.off').exists()).toBe(false) // 3 星全亮
    // 第 2 章（3/4 关）无星级记录 → 不渲染星行，cleared 不亮
    await wrapper.findAll('.chapter-chip')[1]!.trigger('click')
    await flushPromises()
    const ch2 = wrapper.findAll('.level-cell')
    expect(ch2[0]!.find('.stars').exists()).toBe(false)
    expect(ch2[0]!.classes()).not.toContain('cleared')
  })

  it('星级拉取失败 → 不阻塞选关，星行保持不渲染', async () => {
    mockApi.fetchMyStars.mockRejectedValue(new Error('网络异常'))
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    expect(wrapper.findAll('.stars').length).toBe(0)
    expect(um.mock.showToast).not.toHaveBeenCalled()
    // 选关本身仍可用：默认选中第 1 关，详情卡照常渲染
    expect(wrapper.text()).toContain('第 1 关 · 测试关')
  })
})

// ==================== 关卡页状态化（2026-11-17 100 轮打磨 R11/R12/R13）====================

describe('stage.vue 关卡页状态化（100 轮打磨）', () => {
  it('R11+R12：锁定关出锁图标，当前关带 current 描边与「当前」徽章', async () => {
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    store.setMaxStage(0) // unlockedLevel = 1 → 第 1 关是当前关、第 2 关锁定（夹具每章 2 关）
    await flushPromises()

    const cells = wrapper.findAll('.level-cell')
    expect(cells.length).toBe(2)
    // 第 1 关 = 当前关：current 类 + 「当前」徽章，无锁图标
    expect(cells[0]!.classes()).toContain('current')
    expect(cells[0]!.find('.current-badge').exists()).toBe(true)
    expect(cells[0]!.find('.lock-glyph').exists()).toBe(false)
    // R41 当前关才出播放键
    expect(cells[0]!.find('.play-glyph').exists()).toBe(true)
    // 第 2 关锁定：锁图标 + locked 类
    expect(cells[1]!.classes()).toContain('locked')
    expect(cells[1]!.find('.lock-glyph').exists()).toBe(true)
    expect(cells[1]!.find('.stars').exists()).toBe(false)
    expect(cells[1]!.find('.play-glyph').exists()).toBe(false)
  })

  it('R13 开始按钮吸底：sticky 类常驻，不可进入仍走 btn-disabled 降透明', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    const btn = wrapper.find('.start-btn')
    expect(btn.exists()).toBe(true)
    expect(btn.classes()).toContain('btn-primary')
    // 锁定关：选中第 99 关（若存在）→ btn-disabled；否则保持可点语义
    const locked = wrapper.findAll('.level-cell.locked')[0]
    if (locked) {
      await locked.trigger('click')
      await flushPromises()
      expect(wrapper.find('.start-btn').classes()).toContain('btn-disabled')
    }
  })

  it('R54 章节星级进度条随星级渲染', async () => {
    // M1（t231）：进度条只在星级成功时渲染（失败改显示「星数不可用」），
    // 所以成功路径必须真的给出成功响应。
    mockApi.fetchMyStars.mockResolvedValue({ stars: { 1: 1 } })
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    const track = wrapper.find('.chapter-star-track')
    expect(track.exists()).toBe(true)
    const fill = wrapper.find('.chapter-star-fill')
    expect(fill.exists()).toBe(true)
    expect(fill.attributes('style')).toContain('width:')
  })
})

// ==================== 选关即时反馈（第六批 R2）====================
// 用户点名：最新是第 4 关、点了第 2 关，页面上方毫无反馈，要往下划才知道。
// 判据：当前关=玩家选择的关；最新关=服务端解锁进度；两个概念各自的徽章不串位。
describe('stage.vue 选关即时反馈（第六批 R2）', () => {
  function fourLevelConfig() {
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: makeConfig({
        levels: [
          makeLevel({ id: 1, chapter: 1 }),
          makeLevel({ id: 2, chapter: 1 }),
          makeLevel({ id: 3, chapter: 1 }),
          makeLevel({ id: 4, chapter: 1 }),
        ],
      }),
      serverTimeMs: 0,
    })
  }

  it('R2 点第 2 关后「当前」跟到第二关，「最新」仍留在第四关', async () => {
    fourLevelConfig()
    const { wrapper, store } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    store.setMaxStage(3) // unlockedLevel = 4 → 第 4 关是最新关
    await flushPromises()

    let cells = wrapper.findAll('.level-cell')
    expect(cells.length).toBe(4)
    // 未点选：当前=最新，合并徽章在第 4 关
    expect(cells[3]!.find('.current-badge.both').exists()).toBe(true)
    expect(cells[3]!.find('.current-badge').text()).toContain('最新')

    // 点第 2 关（用户场景）
    await cells[1]!.trigger('click')
    await flushPromises()
    cells = wrapper.findAll('.level-cell')
    // 当前关跟着玩家的选择走
    expect(cells[1]!.classes()).toContain('current')
    expect(cells[1]!.find('.current-badge').exists()).toBe(true)
    expect(cells[1]!.find('.latest-badge').exists()).toBe(false)
    // 最新关仍表达服务端解锁进度，不再被「当前」占用
    expect(cells[3]!.find('.latest-badge').exists()).toBe(true)
    expect(cells[3]!.find('.current-badge').exists()).toBe(false)
    expect(cells[3]!.find('.play-glyph').exists()).toBe(true)
  })

  it('R2 点选后自动把详情卡滚进视野（无需手动下划）', async () => {
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    expect(um.mock.pageScrollTo).not.toHaveBeenCalled()
    await wrapper.findAll('.level-cell')[0]!.trigger('click')
    await flushPromises()
    expect(um.mock.pageScrollTo).toHaveBeenCalledWith(
      expect.objectContaining({ selector: '#level-detail' }),
    )
  })
})

// ==================== M1 失败态不装空态（t226 审计 / t231）====================
describe('stage.vue 失败态不装空态（M1）', () => {
  it('配置加载失败：显示失败卡与重试，不显示「本章节还没有关卡」', async () => {
    mockApi.fetchConfigIfVersion.mockRejectedValue(new Error('网络断了'))
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('配置加载失败')
    expect(text).toContain('重试')
    expect(text).not.toContain('本章节还没有关卡')

    // 重试要真的能恢复，而不是只换个文案。
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: makeConfig({ levels: [makeLevel({ id: 1, chapter: 1 })] }),
      serverTimeMs: 0,
    })
    await wrapper.find('.load-error-retry').trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('配置加载失败')
    expect(wrapper.findAll('.level-cell').length).toBe(1)
  })

  it('星级拉取失败：显示「星数不可用」而不是 0 / 总，重试可恢复', async () => {
    mockApi.fetchMyStars.mockRejectedValue(new Error('网络异常'))
    const { wrapper } = mountPage(Stage)
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    const row = wrapper.find('.star-progress')
    expect(row.exists()).toBe(true)
    expect(row.text()).toContain('星数不可用')
    expect(row.text()).not.toMatch(/\b0 \//)

    mockApi.fetchMyStars.mockResolvedValue({ stars: { 1: 2, 2: 3 } })
    await row.find('[role="button"]').trigger('click')
    await flushPromises()
    const after = wrapper.find('.star-progress')
    expect(after.text()).not.toContain('星数不可用')
    expect(after.text()).toMatch(/\d+ \/ \d+/)
  })
})
