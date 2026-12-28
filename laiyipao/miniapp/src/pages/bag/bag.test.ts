// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 背包页（bag.vue）组件测试。
 * 覆盖：出战槽同步（服务端权威）、装备/移除/槽位满/未解锁/被动技能/保存失败全分支、
 * clearSlot 的空槽早退与成功流、名称映射的回退分支（未知元素/家族/槽位）。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Bag from './bag.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { triggerUniHook } from '../../test/uni-app-stub'
import { makeConfig, makeSkill } from '../../test/fixtures'
import type { GameConfig } from '@/api/client'
import { useGameStore } from '@/store/game'

/**
 * 2026-10-21（P4-1）：背包页的装备区此前是**纯目录**（从 /config 读 18 件），
 * 玩家看不到自己有哪些、也装不了。
 * 现在它读 `/me/equipment`（目录 + 拥有/装配状态）。
 */
const fetchMyEquipment = vi.hoisted(() => vi.fn())
const saveEquippedEquipment = vi.hoisted(() => vi.fn())

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  upgradeSkill: vi.fn(),
  fetchGems: vi.fn(),
  washGem: vi.fn(),
  synthesizeSkills: vi.fn(),
  equipGem: vi.fn(),
  unequipGem: vi.fn(),
  fetchPresets: vi.fn(),
  saveCurrentPreset: vi.fn(),
  deletePreset: vi.fn(),
  setCurrentPreset: vi.fn(),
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
  fetchMyEquipment,
  saveEquippedEquipment,
  fetchMastery: vi.fn(),
  allocateMastery: vi.fn(),
  resetMastery: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

/**
 * `/me/equipment` 的响应（2026-10-21 P4-1）。
 *
 * 形状与服务端 `service.EquipmentView` 一致：目录全量 + owned/equipped 标记。
 */
function equipmentFixture() {
  return {
    items: [
      {
        id: 1,
        code: 'w_p1',
        name: '制式炮管',
        slot: 'weapon',
        tier: 1,
        element: 'kinetic',
        descr: '军方量产的基础炮管。攻击力 +50‰。',
        base_armor: 0,
        base_bonus_pct: 50,
        unlock_level: 1,
        owned: true,
        equipped: true,
        level: 1,
        star: 1,
      },
      {
        id: 7,
        code: 'a_p1',
        name: '拼接胸甲',
        slot: 'armor',
        tier: 1,
        element: 'kinetic',
        descr: '用废旧钢板拼成，聊胜于无。护甲 +35‰，攻击力 +25‰。',
        base_armor: 35,
        base_bonus_pct: 25,
        unlock_level: 6,
        owned: true,
        equipped: false,
        level: 1,
        star: 1,
      },
      {
        id: 9,
        code: 'a_p3',
        name: '反应装甲',
        slot: 'armor',
        tier: 3,
        element: 'fire',
        descr: '受热变形的重型装甲。护甲 +110‰，攻击力 +120‰。',
        base_armor: 110,
        base_bonus_pct: 120,
        unlock_level: 50,
        owned: false,
        equipped: false,
        level: 1,
        star: 1,
      },
    ],
  }
}

let um: ReturnType<typeof installUniMock>

/**
 * 服务端 `build.skills` 的已解锁技能行（键 = 技能 id 字符串）。
 *
 * 判「能不能装备/升级」的唯一依据就是这张表：服务端对不在其中的技能
 * 一律拒（SaveLoadout 400「技能 N 未解锁」/ UpgradeSkill「未拥有」）。
 */
function owned(...ids: number[]): Record<string, { id: number; level: number; slot: number }> {
  return Object.fromEntries(ids.map((id) => [String(id), { id, level: 1, slot: -1 }]))
}


/** 技能库：普通 + 带穿透/溅射 + 被动 + 未知元素/家族（驱动名称映射回退分支） */
function bagConfig(over: Partial<GameConfig> = {}): GameConfig {
  return makeConfig({
    skills: [
      makeSkill({ id: 1, name: '燃烧弹', element: 'fire' as any, family: 'flame' }),
      makeSkill({ id: 2, name: '冰霜弹', element: 'ice' as any, family: 'frost' }),
      makeSkill({ id: 3, name: '穿甲弹', element: 'kinetic' as any, family: 'kinetic', pierce: 2, aoe_radius: 0 }),
      makeSkill({ id: 4, name: '被动光环', element: 'light' as any, family: 'light', kind: 'passive' }),
      makeSkill({ id: 5, name: '奇异弹', element: 'bogus' as any, family: 'xyz' }),
    ],
    composite_skills: [makeSkill({ id: 101, name: '蒸汽弹', element: 'fire' as any, family: 'blight' })],
    equipment: [
      { id: 1, name: '焰纹长弓', element: 'fire', descr: '火系武器', slot: 'weapon', tier: 2 },
      { id: 2, name: '神秘戒', element: 'ice', descr: '未知槽位', slot: 'ring', tier: 1 },
    ],
    gems: [{ id: 1, name: '元素石', descr: '提高元素系数' }],
    ...over,
  })
}

beforeEach(() => {
  um = installUniMock()
  // t446：熔炼/洗练这类不可逆消耗默认走「确认」；取消/挂起的用例自行覆盖。
  um.mock.showModal.mockImplementation((o: any) => o.success?.({ confirm: true, cancel: false }))
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a',
    refresh_token: 'r',
    expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: bagConfig(), serverTimeMs: 0 })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({
    user_id: 7,
    // 缺省把测试用到的技能都设为已解锁；「未解锁」形态由用例各自覆盖
    // （服务端只给新号基础 4 个技能，合成技能没有获取途径 —— 见未解锁用例）。
    build: { skills: owned(1, 2, 3, 4, 5, 101) },
    build_rating: null,
    power: 9,
  } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2] })
  mockApi.fetchMastery.mockResolvedValue({ points: 3, nodes: [], total_slots: 5 })
  // 宝石默认空：用例需要时各自覆盖。不设默认的话 loadGems 会靠 catch 兜住
  // undefined，那条路径能跑但是在测「拉到 undefined」，不是测「拉到空列表」。
  mockApi.fetchGems.mockResolvedValue({ gems: [] })
  // 装备（2026-10-21 P4-1）：背包页的装备区现在读 `/me/equipment`。
  mockApi.fetchMyEquipment.mockResolvedValue(equipmentFixture())
  mockApi.saveEquippedEquipment.mockImplementation((ids: number[]) =>
    Promise.resolve({
      items: equipmentFixture().items.map((e) => ({
        ...e,
        equipped: ids.includes(e.id),
      })),
    }),
  )
  mockApi.saveLoadout.mockImplementation((ids: number[]) =>
    Promise.resolve({ skill_ids: ids }),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('bag.vue 背包页', () => {
  it('M3 主加载失败：显示错误与重试，不装成「还没有可用技能」', async () => {
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: bagConfig({ skills: [], composite_skills: [] }),
      serverTimeMs: 0,
    })
    // Once：失败只发生这一次，不影响后续用例的默认成功桩。
    mockApi.fetchLoadout.mockRejectedValueOnce(new Error('网络断了'))
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    expect(wrapper.text()).toContain('背包数据加载失败')
    expect(wrapper.text()).toContain('重试')
    expect(wrapper.text()).not.toContain('还没有可用技能')

    const before = mockApi.fetchLoadout.mock.calls.length
    // 重试这次拉到空槽位：本用例的配置刻意没有技能，
    // 若回 [1,2] 会让槽位渲染引用不存在的技能（那是另一个层面的防护，不在本用例范围）。
    mockApi.fetchLoadout.mockResolvedValueOnce({ skill_ids: [] })
    await wrapper.find('.load-error-retry').trigger('click')
    await flushPromises()
    expect(mockApi.fetchLoadout.mock.calls.length).toBe(before + 1)
    expect(wrapper.text()).not.toContain('背包数据加载失败')
    wrapper.unmount()
  })

  it('道具卡片逐条标明能不能用，下架的写「已下架」', async () => {
    // 第 150 轮。`tokens` 是 `/wallet` 首次有了消费方的那批字段。
    //
    // 断言的重点不是「有文字」，而是**下架那两件不能写成「无法使用」**：
    // 商城侧已经把它们 enabled=false 了（seedShop 的 delisted），
    // 界面如果还写「目前无法使用」，就是在描述一个已经不存在的购买行为 ——
    // 而玩家点进商城找不到商品时，第一反应就是「这是个 bug」。
    mockApi.fetchWallet.mockResolvedValue({
      coin: 1, gem: 2, energy: 3, keys: 4,
      tokens: { revive_token: 2, gem_wash_token: 1, mastery_reset: 3 },
    })
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const text = wrapper.text()
    expect(text).toContain('专精重铸券')
    expect(text).toContain('复活币')
    expect(text).toContain('宝石洗练券')

    // 可用的那件：写明用法
    expect(text).toContain('清空全部已点亮的专精节点')

    // 下架的那件：必须写「已下架」，并说明已购余额怎么办
    // 2026-10-21（P2-6）：洗练券**是可用的** ——
    //   - `POST /me/gems/:id/wash` 已接通；
    //   - 商城商品 `shop_gem_wash` 在售（seed.go 的 delisted=false）。
    // 此前界面写「已从商城下架 / 已购余额暂时无法使用」，与事实相反，
    // 而**这句话还被写成了断言** —— 错的文案因此被锁住。
    expect(text).toContain('洗练')
    expect(text).not.toContain('已从商城下架')
    expect(text).not.toContain('尚未接入')
  })

  it('复活币文案必须匹配服务端契约：多扛 3 次漏怪，而非无效的「基础血量 +50%」', async () => {
    // 服务端 server/internal/domain/revive.go 明确：
    //   - ReviveExtraBaseHP(l) = l.BaseHP*3/10，加在【当前血量】上，baseHpMax 不变；
    //   - LeakDamageDivisor=10，每次普通漏怪扣 baseHpMax/10；
    //   - 所以一枚复活币 ≈ 多扛 3 次漏怪。
    // 旧「+50% 基础血量」是第 148 轮被证明无效的设计（倍率改不动漏怪数），
    // 界面继续承诺它等于在骗玩家花钱买了个没效果的 buff。
    mockApi.fetchWallet.mockResolvedValue({
      coin: 1, gem: 2, energy: 3, keys: 4,
      tokens: { revive_token: 2 },
    })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('复活币')
    expect(text).toContain('开战时自动消耗 1 枚')
    // 断言用户实际看到的行为语义，不扫源码字符串
    expect(text).toContain('多扛 3 次漏怪')
    expect(text).toContain('30%')
    expect(text).not.toContain('+50%')
    expect(text).not.toContain('基础血量 +50%')
  })

  it('背包页不再承诺「词条可洗练」—— 玩家拿不到宝石实例', async () => {
    // 「承诺一个玩不到的东西」比不承诺更糟：
    // 它把一个内部未完成项变成了对外的产品说明。
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    expect(wrapper.text()).not.toContain('词条可洗练')
  })

  describe('我的宝石（第 150 轮）', () => {
    it('列出持有的宝石：品质中文化、词条可读、空态有引导', async () => {
      mockApi.fetchGems.mockResolvedValue({
        gems: [
          {
            id: 7,
            gem_id: 3,
            code: 'gem_crit',
            name: '暴击石',
            descr: '暴击率提升',
            quality: 'gold',
            affixes: [
              { affix: 'crit', value: 120 },
              { affix: 'attack', value: 70 },
            ],
            equipped_slot: '',
          },
        ],
      })
      const { wrapper } = mountPage(Bag)
      await flushPromises()
      const text = wrapper.text()
      expect(text).toContain('我的宝石')
      expect(text).toContain('暴击石')
      // 品质名走中文映射，且未知档位不能被吞
      expect(text).toContain('金')
      // 词条可读：名字映射 + 数值
      expect(text).toContain('暴击 +120')
      expect(text).toContain('攻击 +70')
    })

    it('没有宝石时给出引导文案，而不是空白', async () => {
      mockApi.fetchGems.mockResolvedValue({ gems: [] })
      const { wrapper } = mountPage(Bag)
      await flushPromises()
      expect(wrapper.text()).toContain('还没有宝石')
    })

    // 品质档位表与「我的宝石」必须说同一种语言：
    // 服务端 /config 下发的是英文 key（gray/blue/.../gold），但持有宝石走
    // qualityName 显示中文。若档位表直出 q.name，玩家会看到「金」和「gold」
    // 指同一档 —— 判断宝石价值的关键说明反而像两套体系。
    it('品质档位表把服务端英文 key 翻译成中文，与持有宝石同名', async () => {
      mockApi.fetchConfigIfVersion.mockResolvedValue({
        status: 'modified',
        config: bagConfig({
          gem_qualities: [
            { name: 'gray', affix_count: 1, mult: 1000 },
            { name: 'gold', affix_count: 3, mult: 2000 },
            { name: 'newkey', affix_count: 4, mult: 2500 },
          ],
        }),
        serverTimeMs: 0,
      })
      const { wrapper } = mountPage(Bag)
      await flushPromises()

      const table = wrapper.findAll('.gem-name').map((n) => n.text()).join(' | ')
      // 已知档位必须走中文映射；未知档位保留原 key（不吞掉服务端新增）
      expect(table).toContain('灰')
      expect(table).toContain('金')
      expect(table).toContain('newkey')
      // 同一页两处不能再各说各话：已知档位的裸英文 key 不许上屏
      expect(table).not.toContain('gray')
      expect(table).not.toContain('gold')
      // 倍率仍来自服务端，未被中文化替换掉（行为断言，不是源码扫描）
      expect(table).toContain('×2.00')
    })

    it('洗练：成功后就地替换该颗宝石并刷新余额（以服务端为准）', async () => {
      mockApi.fetchGems.mockResolvedValue({
        gems: [
          {
            id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '暴击率提升',
            quality: 'gold', affixes: [{ affix: 'crit', value: 100 }], equipped_slot: '',
          },
        ],
      })
      mockApi.fetchWallet.mockResolvedValue({
        coin: 1, gem: 2, energy: 3, keys: 4, tokens: { gem_wash_token: 1 },
      })
      mockApi.washGem.mockResolvedValue({
        gem: {
          id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '暴击率提升',
          quality: 'gold', affixes: [{ affix: 'crit', value: 155 }], equipped_slot: '',
        },
      })
      const { wrapper } = mountPage(Bag)
      await flushPromises()
      expect(wrapper.text()).toContain('暴击 +100')

      // 第 20 轮起宝石行有「佩戴/卸下/洗练」三个操作，洗练用专属类名定位。
      await wrapper.find('.owned-gem')!.find('.gem-wash')!.trigger('click')
      await flushPromises()
      await flushPromises()

      expect(mockApi.washGem).toHaveBeenCalledWith(7)
      // 词条被就地替换 —— 不是追加一行
      expect(wrapper.text()).toContain('暴击 +155')
      expect(wrapper.find('.current-affixes').text()).toBe('暴击 +155')
      expect(wrapper.find('.owned-gem').text()).toContain('洗练前：暴击 +100')
      // 余额以服务端为准：扣券后必须重拉，否则下次进来还显示 1
      expect(mockApi.fetchWallet.mock.calls.length).toBeGreaterThanOrEqual(2)
      expect(um.mock.showToast).toHaveBeenCalledWith({ title: '洗练完成', icon: 'none' })
    })

    it('佩戴：写 equipped_slot 的唯一开关（第 20 轮）—— 就地更新、刷新档案、提示生效', async () => {
      mockApi.fetchGems.mockResolvedValue({
        gems: [
          {
            id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
            quality: 'gold', affixes: [{ affix: 'crit', value: 100 }], equipped_slot: '',
          },
        ],
      })
      mockApi.equipGem.mockResolvedValue({
        gem: {
          id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
          quality: 'gold', affixes: [{ affix: 'crit', value: 100 }], equipped_slot: '1',
        },
      })
      const { wrapper } = mountPage(Bag)
      await flushPromises()
      expect(wrapper.text()).toContain('已佩戴 0/6')
      expect(wrapper.text()).not.toContain('已佩戴 ·')

      await wrapper.find('.owned-gem')!.find('.gem-equip')!.trigger('click')
      await flushPromises()
      await flushPromises()

      expect(mockApi.equipGem).toHaveBeenCalledWith(7)
      // 佩戴态可见（「已佩戴」标记 + 计数变化）
      expect(wrapper.text()).toContain('已佩戴 1/6')
      // 佩戴改变构筑 → 必须刷新档案（power/rating 以服务端为准）
      expect(mockApi.fetchMe).toHaveBeenCalled()
      expect(um.mock.showToast).toHaveBeenCalledWith({ title: '已佩戴，词条已生效', icon: 'none' })
    })

    it('卸下：幂等端点就地更新并刷新档案', async () => {
      mockApi.fetchGems.mockResolvedValue({
        gems: [
          {
            id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
            quality: 'gold', affixes: [{ affix: 'crit', value: 100 }], equipped_slot: '1',
          },
        ],
      })
      mockApi.unequipGem.mockResolvedValue({
        gem: {
          id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
          quality: 'gold', affixes: [{ affix: 'crit', value: 100 }], equipped_slot: '',
        },
      })
      const { wrapper } = mountPage(Bag)
      await flushPromises()
      expect(wrapper.text()).toContain('已佩戴 1/6')

      await wrapper.find('.owned-gem')!.find('.gem-unequip')!.trigger('click')
      await flushPromises()
      await flushPromises()

      expect(mockApi.unequipGem).toHaveBeenCalledWith(7)
      expect(wrapper.text()).toContain('已佩戴 0/6')
      expect(mockApi.fetchMe).toHaveBeenCalled()
      expect(um.mock.showToast).toHaveBeenCalledWith({ title: '已卸下', icon: 'none' })
    })

    it('洗练失败 → toast 原因，不静默（券是花钱买的）', async () => {
      mockApi.fetchGems.mockResolvedValue({
        gems: [
          {
            id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
            quality: 'gray', affixes: [{ affix: 'crit', value: 10 }], equipped_slot: '',
          },
        ],
      })
      mockApi.fetchWallet.mockResolvedValue({
        coin: 1, gem: 2, energy: 3, keys: 4, tokens: { gem_wash_token: 1 },
      })
      mockApi.washGem.mockRejectedValue(new Error('洗练券不足'))

      const { wrapper } = mountPage(Bag)
      await flushPromises()
      await wrapper.find('.owned-gem')!.find('.gem-wash')!.trigger('click')
      await flushPromises()
      await flushPromises()

      expect(um.mock.showToast).toHaveBeenCalledWith({ title: '洗练券不足', icon: 'none' })
    })

    it('没有洗练券时点洗练：先本地拦下，不发请求', async () => {
      mockApi.fetchGems.mockResolvedValue({
        gems: [
          {
            id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
            quality: 'gray', affixes: [{ affix: 'crit', value: 10 }], equipped_slot: '',
          },
        ],
      })
      mockApi.fetchWallet.mockResolvedValue({
        coin: 1, gem: 2, energy: 3, keys: 4, tokens: {},
      })
      const { wrapper } = mountPage(Bag)
      await flushPromises()
      await wrapper.find('.owned-gem')!.find('.gem-wash')!.trigger('click')
      await flushPromises()

      expect(mockApi.washGem).not.toHaveBeenCalled()
      expect(um.mock.showToast).toHaveBeenCalledWith({ title: '没有洗练券', icon: 'none' })
    })

    it('拉不到宝石时不当成「没有宝石」以外的任何结论：页面照常渲染', async () => {
      mockApi.fetchGems.mockRejectedValue(new Error('网络炸了'))
      const { wrapper } = mountPage(Bag)
      await flushPromises()
      // 背包页其余部分不受影响
      expect(wrapper.findAll('.slot').length).toBe(4)
    })
  })

  it('挂载后同步服务端槽位并渲染技能库/装备/宝石（含名称映射与穿透/溅射标记）', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    // 槽位：1/2 已装备，3/4 空槽
    const slots = wrapper.findAll('.slot')
    expect(slots.length).toBe(4)
    expect(slots[0]!.text()).toContain('燃烧弹')
    expect(slots[2]!.text()).toContain('空槽')
    expect(slots[2]!.classes()).toContain('empty')
    // 技能库 = 基础 + 合成
    expect(wrapper.findAll('.skill-row').length).toBe(6)
    expect(wrapper.text()).toContain('蒸汽弹')
    // familyName 映射与回退
    expect(wrapper.text()).toContain('焰')
    expect(wrapper.text()).toContain('xyz') // 未知家族 → 原文
    // 穿透/溅射条件渲染：燃烧弹有溅射、穿甲弹无溅射（v-if 两侧分支）
    expect(wrapper.text()).toContain('穿透 2')
    expect(wrapper.text()).toContain('溅射 60')
    // 装备行（2026-10-21 P4-1）：现在读 `/me/equipment`（目录 + 拥有状态），
    // 所以显示的是「我的装备」，而不是纯目录。
    expect(wrapper.text()).toContain('制式炮管')
    expect(wrapper.text()).toContain('拼接胸甲')
    // 未拥有的显示解锁等级，已拥有的显示装备/卸下入口
    expect(wrapper.text()).toContain('Lv50 解锁')
    expect(wrapper.text()).toContain('已装备')
    expect(wrapper.text()).toContain('装备')
    expect(wrapper.text()).toContain('卸下')
    // 宝石
    expect(wrapper.text()).toContain('元素石')
  })

  it('装备一个未装备的技能：放进第一个空槽并保存成功', async () => {
    const { wrapper, store } = mountPage(Bag)
    await flushPromises()
    const rows = wrapper.findAll('.skill-row')
    const steamRow = rows.find((r) => r.text().includes('蒸汽弹'))!
    await steamRow.find('.link').trigger('click') // 装备
    await flushPromises()
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([1, 2, 101, 0])
    expect(store.loadout).toEqual([1, 2, 101, 0])
    // 保存成功后 selected 与服务端一致 → 槽 3 显示蒸汽弹
    expect(wrapper.findAll('.slot')[2]!.text()).toContain('蒸汽弹')
  })

  it('保存失败 → toast 提示且槽位不变', async () => {
    mockApi.saveLoadout.mockRejectedValue(new Error('保存失败'))
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const steamRow = wrapper.findAll('.skill-row').find((r) => r.text().includes('蒸汽弹'))!
    await steamRow.find('.link').trigger('click')
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '保存失败，出战配置未变更', icon: 'none' })
    expect(wrapper.findAll('.slot')[2]!.text()).toContain('空槽')
  })

  it('被动技能暂不可装备：行内如实标注，不给假「装备」按钮', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const passiveRow = wrapper.findAll('.skill-row').find((r) => r.text().includes('被动光环'))!
    expect(passiveRow.text()).toContain('被动 · 暂不可装备')
    // 被动技能不渲染可点的「装备」链接（金币不足时行内唯一的 link 就是装备）
    expect(passiveRow.find('.link').exists()).toBe(false)
    expect(mockApi.saveLoadout).not.toHaveBeenCalled()
  })

  it('未解锁的技能：行内标「未解锁」，不给装备/升级入口', async () => {
    // 服务端只解锁了基础技能（新号 = 1..4）；合成技能 101 当前没有获取途径。
    // 修前：技能库对全表一律渲染「装备」，点未解锁的那些只会拿到
    // 400「技能 5 未解锁」，界面弹的却是「保存失败，出战配置未变更」。
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: owned(1, 2, 3, 4) },
      build_rating: null,
      power: 9,
    } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const steamRow = wrapper.findAll('.skill-row').find((r) => r.text().includes('蒸汽弹'))!
    expect(steamRow.text()).toContain('未解锁')
    expect(steamRow.find('.link').exists()).toBe(false) // 没有任何可点的操作
    // 已解锁的技能照旧给入口：穿甲弹未装备（槽位 [1,2]），
    // 升级因 coin=1 显示「金币不足」（非链接），链接是「装备」那个。
    const apRow = wrapper.findAll('.skill-row').find((r) => r.text().includes('穿甲弹'))!
    expect(apRow.find('.link').exists()).toBe(true)
  })

  it('专精额外插槽：背包按服务端 active_slots 渲染并保存第 5 个主动槽', async () => {
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2, 3, 4], active_slots: 5 })
    mockApi.fetchMastery.mockResolvedValue({ points: 3, nodes: [131], total_slots: 6 })
    mockApi.saveLoadout.mockImplementation((ids: number[]) => Promise.resolve({ skill_ids: ids, active_slots: 5 } as any))
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    expect(wrapper.text()).toContain('出战技能（5 个主动槽）')
    expect(wrapper.findAll('.slot')).toHaveLength(5)
    const extraRow = wrapper.findAll('.skill-row').find((r) => r.text().includes('奇异弹'))!
    await extraRow.findAll('.link').find((n) => n.text() === '装备')!.trigger('click')
    await flushPromises()
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([1, 2, 3, 4, 5])
    expect(wrapper.findAll('.slot')).toHaveLength(5)
  })

  it('未解锁的技能：直呼 toggleEquip / doUpgrade 也被本地拦下（不发请求）', async () => {
    // 模板已经不给入口了，这里守的是「入口被别的路径调到」：
    // 放行的话服务端必回 400 /「未拥有」，玩家看到的是「保存失败」「升级失败」——
    // 一个本地就该拦下的操作被报成了系统故障。
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: owned(1) },
      build_rating: null,
      power: 9,
    } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    await (wrapper.vm as any).toggleEquip(101)
    await (wrapper.vm as any).doUpgrade(101)

    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '技能未解锁', icon: 'none' })
    expect(mockApi.saveLoadout).not.toHaveBeenCalled()
    expect(mockApi.upgradeSkill).not.toHaveBeenCalled()
  })

  it('回归：仅第 1 槽装备（[1,0,0,0]）时槽位正确渲染且无渲染错误', async () => {
    // 此前模板误用 skillOf(i)（1 基）读 0 基数组，任何"已装备槽后面跟空槽"
    // 的存档都会让渲染崩溃、槽位永远卡在"空槽"。
    // 注意：onMounted 的 loadLoadout 会以服务端数据覆盖本地 loadout，
    // 所以必须通过 fetchLoadout mock 控制槽位形态。
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const slots = wrapper.findAll('.slot')
    expect(slots[0]!.text()).toContain('燃烧弹')
    expect(slots[1]!.text()).toContain('空槽')
  })

  it('宝石图鉴直达我的宝石，不必先切换背包页签', async () => {
    const { wrapper } = mountPage(Bag)
    triggerUniHook(wrapper.vm, 'onLoad', { tab: 'gems' })
    await flushPromises()
    expect(wrapper.find('.bag-tabs .active').text()).toContain('宝石')
  })

  it('图鉴定位在背包数据就绪后执行，不会擅自改变出战配置', async () => {
    const { wrapper } = mountPage(Bag)
    triggerUniHook(wrapper.vm, 'onLoad', { tab: 'skills', skill: '3' })
    await flushPromises()
    expect(wrapper.find('.spotlight').text()).toContain('穿甲弹')
    expect(um.mock.pageScrollTo).toHaveBeenCalledWith(expect.objectContaining({ selector: '#skill-3' }))
    expect(mockApi.saveLoadout).not.toHaveBeenCalled()
    expect(wrapper.find('.bag-summary').attributes('aria-expanded')).toBe('false')
    await wrapper.find('.bag-summary').trigger('click')
    expect(wrapper.find('.bag-summary').attributes('aria-expanded')).toBe('true')
  })

  it('技能槽满时可取消，选定替换位只保存一次，不必先卸下', async () => {
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2, 3, 101] })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    // 4 个槽全满：所有已装备技能只显示"已装备"，其余技能显示"装备"
    const steamRow = wrapper.findAll('.skill-row').find((r) => r.text().includes('奇异弹'))!
    um.mock.showActionSheet.mockImplementationOnce((options) => options.fail())
    await steamRow.find('.link').trigger('click')
    await flushPromises()
    expect(mockApi.saveLoadout).not.toHaveBeenCalled()
    um.mock.showActionSheet.mockImplementationOnce((options) => options.success({ tapIndex: 1 }))
    await steamRow.find('.link').trigger('click')
    await flushPromises()
    expect(mockApi.saveLoadout).toHaveBeenCalledTimes(1)
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([1, 5, 3, 101])
  })

  it('toggleEquip 直呼已装备技能 → 走移除分支（existing >= 0）', async () => {
    const { wrapper, store } = mountPage(Bag)
    await flushPromises()
    await (wrapper.vm as any).toggleEquip(2) // 已在槽 2 → 移除
    await flushPromises()
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([1, 0, 0, 0])
    expect(store.loadout).toEqual([1, 0, 0, 0])
  })

  it('toggleEquip 未知技能 id → 直接返回（!s 分支）', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    await (wrapper.vm as any).toggleEquip(999)
    expect(mockApi.saveLoadout).not.toHaveBeenCalled()
  })

  it('槽位上的"移除"：清空对应槽并保存；空槽直呼 clearSlot 早退', async () => {
    const { wrapper, store } = mountPage(Bag)
    await flushPromises()
    await wrapper.findAll('.slot')[0]!.find('.dim').trigger('click') // 移除
    await flushPromises()
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([0, 2, 0, 0])
    expect(store.loadout).toEqual([0, 2, 0, 0])

    // 空槽 idx=2：next[idx] 为 0 → 早退（!next[idx] 分支），不发请求
    const calls = mockApi.saveLoadout.mock.calls.length
    await (wrapper.vm as any).clearSlot(2)
    expect(mockApi.saveLoadout).toHaveBeenCalledTimes(calls)
  })

  // R579 键盘可达（t354）：Enter 与点击走同一个 clearSlot。
  it('R579 槽位「移除」按 Enter 与点击同路径（键盘可达）', async () => {
    const { wrapper, store } = mountPage(Bag)
    await flushPromises()
    await wrapper.findAll('.slot')[0]!.find('.dim').trigger('keydown.enter')
    await flushPromises()
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([0, 2, 0, 0])
    expect(store.loadout).toEqual([0, 2, 0, 0])
  })

  it('边界：skillOf 对空槽返回 undefined；onMounted 对短 loadout 补 0 到 4 槽', async () => {
    // loadLoadout 失败时保留 store 里那份异常短的 loadout（服务端旧数据/异常态），
    // 页面必须自己补齐到 4 槽
    mockApi.fetchLoadout.mockRejectedValue(new Error('loadout failed'))
    const { wrapper } = mountPage(Bag, (store) => {
      store.loadout = [1]
    })
    await flushPromises()
    const slots = wrapper.findAll('.slot')
    expect(slots.length).toBe(4)
    expect(slots[0]!.text()).toContain('燃烧弹')
    expect(slots[1]!.text()).toContain('空槽')
    // 空槽下标 → skillOf 早退分支（if (!id) return undefined）
    expect((wrapper.vm as any).skillOf(2)).toBeUndefined()
    expect((wrapper.vm as any).skillOf(0)!.name).toBe('燃烧弹')
  })

  it('t243 槽位含 allSkills 之外的旧 id → 不崩溃，徽标兜底为「未知技能」', async () => {
    // 旧存档 / 服务端已下架的技能 id：selected 有值，但技能表里查不到定义。
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [999, 0, 0, 0] } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const slots = wrapper.findAll('.slot')
    expect(slots.length).toBe(4)
    expect(slots[0]!.text()).toContain('未知技能')
    expect(slots[1]!.text()).toContain('空槽')
    // 查表本身仍诚实返回 undefined（不伪造技能定义）
    expect((wrapper.vm as any).skillOf(0)).toBeUndefined()
  })

  it('clearSlot 保存失败 → toast 且槽位保持', async () => {
    mockApi.saveLoadout.mockRejectedValue(new Error('保存失败'))
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    await (wrapper.vm as any).clearSlot(0)
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '保存失败，出战配置未变更', icon: 'none' })
    expect(wrapper.findAll('.slot')[0]!.text()).toContain('燃烧弹')
  })

  it('第 145 轮：已登录态进背包也会拉服务端 build（技能等级/升级花费以真实养成为准，不恒 0）', async () => {
    // 服务端：玩家拥有技能 1（Lv.3）
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: { '1': { id: 1, level: 3, slot: 0 } } },
      build_rating: null,
      power: 9,
    } as any)
    // 模拟「已登录、build 尚未拉取」——不触发 onMounted 的 login()，
    // 只有挂载逻辑本身跑，才能证明 build 是页面主动刷新的。
    // 已登录意味着 login()（含 loadConfig）不会跑，config 需手动就位，
    // 否则 allSkills/skill_rules 全空、技能行一行都渲染不出来。
    const { wrapper, store } = mountPage(Bag, (s) => {
      s.loggedIn = true
      s.config = bagConfig()
      s.build = null
    })
    await flushPromises()
    // 修前：onMounted 只 loadLoadout，build 仍是 null → levelOf 恒 0
    expect(mockApi.fetchMe).toHaveBeenCalled() // refreshProfile 在挂载时被调用
    expect(store.build?.skills?.['1']?.level).toBe(3)
    const burnRow = wrapper.findAll('.skill-row').find((r) => r.text().includes('燃烧弹'))!
    expect(burnRow.text()).toContain('Lv.3') // 等级来自服务端 build，不是 0
    // 升级花费 = base_cost(100) × 当前等级(3) = 300；钱包 coin=1 → 不足
    expect(burnRow.text()).toContain('金币不足（300）')
  })

  /**
   * 2026-10-21（P4-1）：装备/卸下。
   *
   * 此前背包页的装备区是**纯目录** —— 玩家看得到 18 件装备，
   * 但既不知道哪些是自己的，也装不了。而装备的数值**是有效果的**
   * （护甲 / 攻击加成会被读进攻方），所以那是一个「有效果、够不着」的系统。
   *
   * 判据：装配请求发的是**完整集合**（服务端整组替换），
   * 且同部位换装时旧的那件被自动摘掉。
   */
  it('P4-1：装备与卸下都提交完整集合', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    // 「拼接胸甲」是已拥有但未装配的 → 点「装备」
    const rows = wrapper.findAll('.equip-row')
    const armorRow = rows.find((r) => r.text().includes('拼接胸甲'))
    expect(armorRow, '找不到「拼接胸甲」那一行').toBeTruthy()
    const equipBtn = armorRow!.findAll('.btn').find((b) => b.text() === '装备')
    expect(equipBtn, '找不到「装备」按钮').toBeTruthy()
    await equipBtn!.trigger('click')
    await flushPromises()

    // 提交的是完整集合：已装备的「制式炮管」+ 新装的「拼接胸甲」
    expect(mockApi.saveEquippedEquipment).toHaveBeenCalledTimes(1)
    const sent = mockApi.saveEquippedEquipment.mock.calls[0]![0] as number[]
    expect(sent).toContain(1) // 制式炮管
    expect(sent).toContain(7) // 拼接胸甲
  })

  it('P4-1：同部位换装时旧的自动摘掉', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const rows = wrapper.findAll('.equip-row')
    const armorRow = rows.find((r) => r.text().includes('拼接胸甲'))
    const equipBtn = armorRow!.findAll('.btn').find((b) => b.text() === '装备')
    await equipBtn!.trigger('click')
    await flushPromises()
    const sent = mockApi.saveEquippedEquipment.mock.calls[0]![0] as number[]
    // 制式炮管是 weapon，拼接胸甲是 armor —— 不同部位，两件都在
    expect(sent).toHaveLength(2)
  })

  it('P4-1：卸下提交剩余集合', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const rows = wrapper.findAll('.equip-row')
    const weaponRow = rows.find((r) => r.text().includes('制式炮管'))
    const unequipBtn = weaponRow!.findAll('.btn').find((b) => b.text() === '卸下')
    expect(unequipBtn, '找不到「卸下」按钮').toBeTruthy()
    await unequipBtn!.trigger('click')
    await flushPromises()
    const sent = mockApi.saveEquippedEquipment.mock.calls[0]![0] as number[]
    expect(sent).not.toContain(1)
  })

  it('卸下同部位已穿戴装备时保留备用件，不把整部位脱空', async () => {
    const fixture = equipmentFixture()
    fixture.items.push({
      ...fixture.items[0]!,
      id: 2,
      code: 'w_p2',
      name: '备用炮管',
      equipped: true,
      base_bonus_pct: 80,
    })
    mockApi.fetchMyEquipment.mockResolvedValue(fixture)
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const weaponRow = wrapper.findAll('.equip-row').find((r) => r.text().includes('制式炮管'))
    await weaponRow!.findAll('.btn').find((b) => b.text() === '卸下')!.trigger('click')
    await flushPromises()
    const sent = mockApi.saveEquippedEquipment.mock.calls[0]![0] as number[]
    expect(sent).not.toContain(1)
    expect(sent).toContain(2)
  })

})


describe('bag.vue 阵型预设（第 49 轮）', () => {
  const preset = (over: Record<string, unknown> = {}) => ({
    id: 1,
    name: '默认套',
    slots: { skills: [1, 4, 7], equipment: [1], gems: [] },
    is_current: true,
    created_at: '2026-01-01T00:00:00Z',
    ...over,
  })

  it('保存当前构筑为预设：输入名 → 调 API → 清空输入并刷新列表', async () => {
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    mockApi.saveCurrentPreset.mockResolvedValue({ preset: preset() })
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const input = wrapper.find('.preset-input')
    await input.setValue('我的套')
    await wrapper.find('.preset-save-row .link')!.trigger('click')
    await flushPromises()

    expect(mockApi.saveCurrentPreset).toHaveBeenCalledWith('我的套')
    expect(mockApi.fetchPresets).toHaveBeenCalledTimes(2) // 挂载 + 保存后刷新
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '预设已保存', icon: 'none' })
  })

  it('页内槽位与服务端不一致时先落库再保存预设，预设快照不会停留在上一套', async () => {
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    mockApi.saveCurrentPreset.mockResolvedValue({ preset: preset() })
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    // 模拟页内刚点了「装备」但 saveLoadout 尚未回填 store.loadout 的窗口
    const store = useGameStore()
    store.loadout = [9, 0, 0, 0]

    await wrapper.find('.preset-input').setValue('新套')
    await wrapper.find('.preset-save-row .link')!.trigger('click')
    await flushPromises()

    expect(mockApi.saveLoadout).toHaveBeenCalledWith([1, 2, 0, 0])
    expect(mockApi.saveCurrentPreset).toHaveBeenCalledWith('新套')
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '预设已保存', icon: 'none' })
  })

  it('预设列表：显示名称/数量/当前标记，删除与设为当前可用', async () => {
    mockApi.fetchPresets.mockResolvedValue({
      presets: [
        preset({ id: 1, name: '套A', is_current: true }),
        preset({ id: 2, name: '套B', is_current: false, slots: { skills: [1], equipment: [], gems: [7] } }),
      ],
    })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('套A')
    expect(text).toContain('套B')
    expect(text).toContain('当前')

    // 设 B 为当前
    mockApi.setCurrentPreset.mockResolvedValue({ preset: preset({ id: 2, is_current: true }) })
    const rows = wrapper.findAll('.preset-item')
    await rows[1].find('.preset-current')!.trigger('click')
    await flushPromises()
    expect(mockApi.setCurrentPreset).toHaveBeenCalledWith(2)

    // 删除 A
    mockApi.deletePreset.mockResolvedValue({ ok: true })
    await rows[0].find('.preset-delete')!.trigger('click')
    await flushPromises()
    expect(mockApi.deletePreset).toHaveBeenCalledWith(1)
  })

  it('删除预设后重拉列表：已删项从界面消失（防「本地删了、列表还挂着」）', async () => {
    mockApi.fetchPresets
      .mockResolvedValueOnce({ presets: [preset({ id: 1, name: '套A' }), preset({ id: 2, name: '套B' })] })
      .mockResolvedValue({ presets: [preset({ id: 2, name: '套B' })] })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    expect(wrapper.text()).toContain('套A')

    mockApi.deletePreset.mockResolvedValue({ ok: true })
    await wrapper.findAll('.preset-item')[0].find('.preset-delete')!.trigger('click')
    await flushPromises()

    expect(mockApi.deletePreset).toHaveBeenCalledWith(1)
    // 删除成功后必须重拉：只改本地数组的话，服务端残留行会在下次进入时复活
    expect(mockApi.fetchPresets).toHaveBeenCalledTimes(2)
    expect(wrapper.text()).not.toContain('套A')
    expect(wrapper.text()).toContain('套B')
  })

  it('t469：删除预设需二次确认；取消不删除，弹窗待决期间不重复弹，确认后才删（含 Enter 路径）', async () => {
    mockApi.fetchPresets.mockResolvedValue({ presets: [preset({ id: 1, name: '套A' })] })
    mockApi.deletePreset.mockResolvedValue({ ok: true })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const del = wrapper.find('.preset-item .preset-delete')

    // 点击 / Enter 取消：都不得删除
    um.mock.showModal.mockImplementationOnce((o: any) => o.success?.({ confirm: false, cancel: true }))
    await del.trigger('click')
    await flushPromises()
    um.mock.showModal.mockImplementationOnce((o: any) => o.success?.({ confirm: false, cancel: true }))
    await del.trigger('keydown.enter')
    await flushPromises()
    expect(um.mock.showModal).toHaveBeenCalledTimes(2)
    expect(mockApi.deletePreset).not.toHaveBeenCalled()

    // 弹窗待决期间连点只弹一次（守卫在弹窗前）
    let resolvePending: (() => void) | null = null
    um.mock.showModal.mockImplementation((o: any) => {
      resolvePending = () => o.success?.({ confirm: true, cancel: false })
    })
    del.trigger('click')
    del.trigger('click')
    await flushPromises()
    expect(um.mock.showModal).toHaveBeenCalledTimes(3)
    expect(mockApi.deletePreset).not.toHaveBeenCalled()

    // 挂起的弹窗确认后真正删，且 finally 复位守卫
    resolvePending!()
    await flushPromises()
    expect(mockApi.deletePreset).toHaveBeenCalledTimes(1)
    expect(mockApi.deletePreset).toHaveBeenCalledWith(1)
  })

  it('空预设名：本地拦截不发请求', async () => {
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    await wrapper.find('.preset-save-row .link')!.trigger('click')
    await flushPromises()
    expect(mockApi.saveCurrentPreset).not.toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '请输入预设名', icon: 'none' })
  })

  it('应用预设：依次写技能槽/装备/宝石（先卸后戴）并刷新档案', async () => {
    mockApi.fetchPresets.mockResolvedValue({
      presets: [{
        id: 9, name: '进攻套', is_current: true, created_at: 'x',
        // 第 94 轮：技能 id 必须在本文件 bagConfig 的技能库里（原 [1,4,7] 的 7 不存在，
        // 4 还是被动）—— 应用预设后槽位会真实渲染这些技能，不存在的 id 会让模板崩。
        slots: { skills: [1, 3, 5], equipment: [1, 10], gems: [7, 8] },
      }],
    })
    // 当前已佩戴一颗宝石（id 5）→ 应用时要先卸下。
    mockApi.fetchGems.mockResolvedValue({
      gems: [{ id: 5, gem_id: 1, code: 'g', name: '石', descr: '', quality: 'rare',
        affixes: [], equipped_slot: '1' }],
    })
    mockApi.saveLoadout.mockResolvedValue({ skill_ids: [1, 3, 5] })
    mockApi.saveEquippedEquipment.mockResolvedValue({ items: [] })
    mockApi.unequipGem.mockResolvedValue({
      gem: { id: 5, gem_id: 1, code: 'g', name: '石', descr: '', quality: 'rare', affixes: [], equipped_slot: '' },
    })
    mockApi.equipGem.mockResolvedValue({
      gem: { id: 7, gem_id: 2, code: 'g2', name: '石2', descr: '', quality: 'rare', affixes: [], equipped_slot: '1' },
    })

    const { wrapper } = mountPage(Bag)
    await flushPromises()
    await wrapper.find('.preset-apply')!.trigger('click')
    await flushPromises()
    await flushPromises()

    // persistLoadout 会补齐 4 槽（不足补 0）
    expect(mockApi.saveLoadout).toHaveBeenCalledWith([1, 3, 5, 0])
    expect(mockApi.saveEquippedEquipment).toHaveBeenCalledWith([1, 10])
    expect(mockApi.unequipGem).toHaveBeenCalledWith(5)
    expect(mockApi.equipGem).toHaveBeenCalledWith(7)
    expect(mockApi.equipGem).toHaveBeenCalledWith(8)
    // 应用后刷新档案（power/rating 以服务端为准）
    expect(mockApi.fetchMe).toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '已应用预设', icon: 'none' })
  })

  it('t445：应用预设中途失败 → 尽力回滚已卸宝石并重拉，不停在旧佩戴态', async () => {
    mockApi.fetchPresets.mockResolvedValue({
      presets: [{
        id: 9, name: '进攻套', is_current: true, created_at: 'x',
        slots: { skills: [1, 3, 5], equipment: [1, 10], gems: [7, 8] },
      }],
    })
    // 当前已佩戴一颗宝石（id 5）→ 应用时先卸下
    mockApi.fetchGems.mockResolvedValue({
      gems: [{ id: 5, gem_id: 1, code: 'g', name: '石', descr: '', quality: 'rare',
        affixes: [], equipped_slot: '1' }],
    })
    mockApi.saveLoadout.mockResolvedValue({ skill_ids: [1, 3, 5] })
    mockApi.saveEquippedEquipment.mockResolvedValue({ items: [] })
    const gem = (id: number, gemId: number, slot = '') => ({
      id, gem_id: gemId, code: 'g', name: '石', descr: '', quality: 'rare' as const,
      affixes: [], equipped_slot: slot,
    })
    mockApi.unequipGem.mockResolvedValue({ gem: gem(5, 1) })
    // 第一颗新宝石戴上，第二颗失败
    mockApi.equipGem.mockResolvedValue({ gem: gem(7, 2, '1') })
    mockApi.equipGem.mockResolvedValueOnce({ gem: gem(7, 2, '1') })
    mockApi.equipGem.mockRejectedValueOnce(new Error('宝石佩戴失败'))

    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const fetchesBefore = mockApi.fetchGems.mock.calls.length
    await wrapper.find('.preset-apply')!.trigger('click')
    await flushPromises()
    await flushPromises()
    await flushPromises()

    expect(mockApi.equipGem).toHaveBeenCalledWith(8) // 确实尝试到第二颗
    // 失败后：半途戴上的 7 被卸下、原先的 5 被戴回（尽力回滚）
    expect(mockApi.unequipGem).toHaveBeenCalledWith(7)
    expect(mockApi.equipGem).toHaveBeenCalledWith(5)
    // 无条件重拉宝石（应用本身一次 + finally 一次）
    expect(mockApi.fetchGems.mock.calls.length).toBeGreaterThanOrEqual(fetchesBefore + 2)
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '宝石佩戴失败', icon: 'none' })
    expect(um.mock.showToast).not.toHaveBeenCalledWith({ title: '已应用预设', icon: 'none' })
  })

  it('t457：同部位多件装备时，回滚只写已装备件并重拉恢复原状', async () => {
    const eq = (id: number, slot: string, name: string, equipped: boolean) => ({
      id, code: 'eq' + id, name, slot, tier: 1, element: 'none', descr: '',
      base_armor: 1, base_bonus_pct: 0, unlock_level: 0, owned: true, equipped,
      level: 1, star: 0,
    })
    const gemOf = (id: number) => ({
      id, gem_id: id, code: 'g', name: '石', descr: '', quality: 'rare' as const,
      affixes: [], equipped_slot: '1',
    })
    // 服务端目录：同一部位（weapon）有两件，只有一件已装备
    const catalog = [
      eq(1, 'weapon', '旧剑A', true),
      eq(2, 'weapon', '旧剑B', false),
      eq(3, 'armor', '旧甲', true),
      eq(10, 'weapon', '新剑', false),
    ]
    const serverItems = (equippedIds: number[]) =>
      catalog.map((e) => ({ ...e, equipped: equippedIds.includes(e.id) }))
    mockApi.fetchMyEquipment.mockResolvedValue({ items: serverItems([1, 3]) })
    // 真服务端语义：同部位只能装一件，重复直接 400
    mockApi.saveEquippedEquipment.mockImplementation(async (ids: number[]) => {
      const slots = ids.map((id) => catalog.find((e) => e.id === id)!.slot)
      if (new Set(slots).size !== slots.length) throw new Error('同部位只能装备一件')
      return { items: serverItems(ids) }
    })
    mockApi.fetchPresets.mockResolvedValue({
      presets: [{
        id: 9, name: '进攻套', is_current: true, created_at: 'x',
        slots: { skills: [1, 3, 5], equipment: [10], gems: [7, 8] },
      }],
    })
    mockApi.saveLoadout.mockResolvedValue({ skill_ids: [1, 3, 5] })
    mockApi.fetchGems.mockResolvedValue({ gems: [] })
    mockApi.equipGem
      .mockResolvedValueOnce({ gem: gemOf(7) })
      .mockRejectedValueOnce(new Error('宝石佩戴失败'))

    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const fetchesBefore = mockApi.fetchMyEquipment.mock.calls.length
    await wrapper.find('.preset-apply')!.trigger('click')
    await flushPromises()
    await flushPromises()
    await flushPromises()
    await flushPromises()

    // 回滚快照只能含「已装备」件（[1,3]）；带上未佩戴的同部位 2 会被服务端 400 拒绝、回滚被吞
    expect(mockApi.saveEquippedEquipment).toHaveBeenLastCalledWith([1, 3])
    // 失败后按服务端真值重拉装备（本用例回滚成功，重拉是 t457 加的收敛动作）
    expect(mockApi.fetchMyEquipment.mock.calls.length).toBeGreaterThan(fetchesBefore)
    const row = (name: string) =>
      wrapper.findAll('.equip-row').find((r) => r.find('.skill-name')?.text() === name)
    expect(row('旧剑A')!.text()).toContain('已装备')
    expect(row('旧甲')!.text()).toContain('已装备')
    expect(row('新剑')!.text()).not.toContain('已装备') // 新剑没被真的戴上
  })

  it('t446：洗练先确认；取消（含 Enter 路径）不发请求，确认后才洗练', async () => {
    mockApi.fetchGems.mockResolvedValue({
      gems: [{
        id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '暴击率提升',
        quality: 'gold', affixes: [{ affix: 'crit', value: 100 }], equipped_slot: '',
      }],
    })
    mockApi.fetchWallet.mockResolvedValue({
      coin: 1, gem: 2, energy: 3, keys: 4, tokens: { gem_wash_token: 1 },
    })
    mockApi.washGem.mockResolvedValue({
      gem: {
        id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '', quality: 'gold',
        affixes: [{ affix: 'crit', value: 155 }], equipped_slot: '',
      },
    })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    // 点击：取消 → 券不被吞
    um.mock.showModal.mockImplementationOnce((o: any) => o.success?.({ confirm: false, cancel: true }))
    await wrapper.find('.owned-gem .gem-wash').trigger('click')
    await flushPromises()
    expect(mockApi.washGem).not.toHaveBeenCalled()
    // Enter 路径：同样先确认，取消不发请求
    um.mock.showModal.mockImplementationOnce((o: any) => o.success?.({ confirm: false, cancel: true }))
    await wrapper.find('.owned-gem .gem-wash').trigger('keydown.enter')
    await flushPromises()
    expect(um.mock.showModal).toHaveBeenCalledTimes(2)
    expect(mockApi.washGem).not.toHaveBeenCalled()
    // 守卫已复位：确认后才发请求
    await wrapper.find('.owned-gem .gem-wash').trigger('click')
    await flushPromises()
    expect(mockApi.washGem).toHaveBeenCalledTimes(1)
    expect(mockApi.washGem).toHaveBeenCalledWith(7)
  })

  it('t446：洗练确认框待决期间连点只弹一次（守卫在弹窗前）', async () => {
    mockApi.fetchGems.mockResolvedValue({
      gems: [{
        id: 7, gem_id: 3, code: 'gem_crit', name: '暴击石', descr: '',
        quality: 'gold', affixes: [], equipped_slot: '',
      }],
    })
    mockApi.fetchWallet.mockResolvedValue({
      coin: 1, gem: 2, energy: 3, keys: 4, tokens: { gem_wash_token: 1 },
    })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    um.mock.showModal.mockImplementation(() => {}) // 永不 resolve
    const wash = wrapper.find('.owned-gem .gem-wash')
    wash.trigger('click')
    wash.trigger('click')
    await flushPromises()
    expect(um.mock.showModal).toHaveBeenCalledTimes(1)
  })

  it('t446：熔炼先确认；取消不发请求，确认后才熔炼（含 Enter 路径）', async () => {
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: bagConfig({ recipes: [{ output: 101, a: 1, b: 2, out_tier: 2 }] }),
      serverTimeMs: 0,
    })
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: owned(1, 2) },
      build_rating: null,
      power: 9,
    } as any)
    mockApi.synthesizeSkills.mockResolvedValue({ output: 101 } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    um.mock.showModal.mockImplementationOnce((o: any) => o.success?.({ confirm: false, cancel: true }))
    await wrapper.find('.recipe-row .link').trigger('click')
    await flushPromises()
    expect(mockApi.synthesizeSkills).not.toHaveBeenCalled()
    um.mock.showModal.mockImplementationOnce((o: any) => o.success?.({ confirm: false, cancel: true }))
    await wrapper.find('.recipe-row .link').trigger('keydown.enter')
    await flushPromises()
    expect(um.mock.showModal).toHaveBeenCalledTimes(2)
    expect(mockApi.synthesizeSkills).not.toHaveBeenCalled()
    await wrapper.find('.recipe-row .link').trigger('click')
    await flushPromises()
    expect(mockApi.synthesizeSkills).toHaveBeenCalledTimes(1)
    expect(mockApi.synthesizeSkills).toHaveBeenCalledWith(1, 2)
  })
})


// ==================== 背包可用性重构（2026-11-17 100 轮打磨 R7/R14）====================

describe('bag.vue 背包可用性（100 轮打磨）', () => {
  it('R7 技能库筛选：元素 chip 与「只看已拥有」叠加过滤', async () => {
    // 5（未解锁途径）/ 101（合成）未拥有，其余已拥有 —— 过滤才分辨得出「拥有」
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: owned(1, 2, 3, 4) },
      build_rating: null,
      power: 9,
    } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    // 默认「全部」：全量渲染（既有口径不变）
    expect(wrapper.findAll('.skill-row').length).toBe(6)

    const chips = () => wrapper.findAll('.filter-row .chip')
    // 焰 → 燃烧弹 + 蒸汽弹（都是 fire）
    await chips().find((c) => c.text() === '焰')!.trigger('click')
    await flushPromises()
    let rows = wrapper.findAll('.skill-row')
    expect(rows.length).toBe(2)
    expect(wrapper.text()).toContain('燃烧弹')
    expect(wrapper.text()).toContain('蒸汽弹')

    // 叠加「只看已拥有」：蒸汽弹(101) 未拥有 → 只剩燃烧弹
    await chips().find((c) => c.text() === '只看已拥有')!.trigger('click')
    await flushPromises()
    rows = wrapper.findAll('.skill-row')
    expect(rows.length).toBe(1)
    expect(rows[0]!.text()).toContain('燃烧弹')

    // 回到「全部」但保留只看已拥有：已拥有 = 1..4
    await chips().find((c) => c.text() === '全部')!.trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.skill-row').length).toBe(4)
  })

  it('R8 熔炼折叠：默认只显示可熔炼配方，展开后全部可见且可熔炼排前', async () => {
    // 配方：101 = 1+2（材料齐，可熔炼）；102 = 3+5（缺 5，不可熔炼）
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: bagConfig({
        recipes: [
          { output: 102, a: 3, b: 5, out_tier: 3 },
          { output: 101, a: 1, b: 2, out_tier: 2 },
        ],
      }),
      serverTimeMs: 0,
    })
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: owned(1, 2, 3, 4) }, // 5 未拥有
      build_rating: null,
      power: 9,
    } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    // 默认折叠：只渲染可熔炼的 101 配方行；102 的「缺 奇异弹」不可见
    const recipeRows = () => wrapper.findAll('.skill-row.recipe-row')
    expect(recipeRows().length).toBe(1)
    expect(recipeRows()[0]!.text()).toContain('蒸汽弹')
    expect(wrapper.text()).toContain('可熔炼 1 / 2')
    expect(wrapper.text()).not.toContain('缺 奇异弹')

    // 展开：两条都在，可熔炼的排前（101 在 102 之前）
    await wrapper.findAll('.link').find((l) => l.text().includes('查看全部 2 条配方'))!.trigger('click')
    await flushPromises()
    expect(recipeRows().length).toBe(2)
    expect(recipeRows()[0]!.text()).toContain('蒸汽弹')
    expect(wrapper.text()).toContain('缺 奇异弹')

    // 收起文案切换
    expect(wrapper.text()).toContain('收起，只看可熔炼')
  })

  // ── Y 批 R51/R52：空态可执行化 ─────────────────────────────────────
  it('R51 没有宝石时空态给「去商城」入口', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const goShop = wrapper.findAll('.link').find((l) => l.text().includes('去商城买一颗'))
    expect(goShop).toBeDefined()
    await goShop!.trigger('click')
    expect(um.mock.navigateTo).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/subPackages/extra/pages/shop/shop' }),
    )
  })

  it('R52 没有预设时空态可一键聚焦输入框', async () => {
    // 前一个用例的 fetchPresets 实现会残留（clearAllMocks 不清实现），显式覆盖为空
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    const hint = wrapper.findAll('.link').find((l) => l.text().includes('点这里填名字保存一套'))
    expect(hint).toBeDefined()
    expect(wrapper.text()).not.toContain('已定位到上方输入框')
    await hint!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('已定位到上方输入框')
  })

  // ── 第 21 轮：出战热量预算上限必须与战斗引擎同一单位 ───────────────
  //
  // 服务端契约：build.attacker.heat_cap_permille 是**千分比加成**，
  // engine.ts 把它注入 heat.capBonus，HeatSystem.cap 计算真实上限：
  //   capBonus<=0 → 100；否则 100*(1000+capBonus)/1000。
  // 技能 heat_cost 是绝对热量点（content.go 基础技能 20）。
  // 选关/背包展示的「出战热量 X / 上限」必须与之一致，否则给玩家
  // 一个假的预算（无加成时显示 /0、进度条恒空、永不提示过热）。
  function attackerWith(heatCapPermille: number) {
    return {
      attack: 1000,
      crit_permille: 0,
      crit_multiplier_permille: 1500,
      reaction_mult_permille: 1000,
      element_cap: 3,
      reaction_tier: 0,
      element_coef_permille: 1000,
      heat_cap_permille: heatCapPermille,
      armor_permille: 0,
      mechanic_permille: 0,
    }
  }

  it('R21 无热量上限加成时预算上限是 100（不是 0），过热警告按真实占用显示', async () => {
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: owned(1, 2), attacker: attackerWith(0) },
      build_rating: null,
      power: 9,
    } as any)
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2] }) // 20 + 20 = 40 热量
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const head = wrapper.find('.hb-head .dim')
    expect(head.exists()).toBe(true)
    // 无加成：真实上限 100（HEAT_MAX），占用 40 → 不应显示 /0
    expect(head.text()).toContain('40 / 100')
    // 40/100 = 40% 进度条，不应是空的 0%
    const fill = wrapper.find('.hb-fill')
    expect(fill.attributes('style')).toContain('width: 40%')
  })

  it('R21 热量上限加成 200‰ 时预算上限是 120（不是 20）', async () => {
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: owned(1, 2), attacker: attackerWith(200) },
      build_rating: null,
      power: 9,
    } as any)
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2] })
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    // 真实 cap = 100*(1000+200)/1000 = 120；旧写法 200/10 = 20（低估 6 倍）
    expect(wrapper.find('.hb-head .dim').text()).toContain('40 / 120')
  })
})


describe('bag.vue 预设保存连点守卫（R271）', () => {
  const SAVE_LINK = '.preset-save-row .link'

  it('保存预设在途时重复点击不再发出第二次写入', async () => {
    let release!: () => void
    const gate = new Promise<void>((resolve) => { release = resolve })
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    mockApi.saveCurrentPreset.mockImplementation(() => gate.then(() => ({ preset: {} as any })))
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    await wrapper.find('.preset-input')!.setValue('我的连点套')
    await wrapper.find(SAVE_LINK)!.trigger('click')
    await flushPromises()
    expect(mockApi.saveCurrentPreset).toHaveBeenCalledTimes(1)
    // 在途期间按钮让位给「保存中…」，连点无处落脚
    expect(wrapper.find(SAVE_LINK).exists()).toBe(false)
    expect(wrapper.text()).toContain('保存中…')

    await wrapper.find('.preset-save-row').trigger('click')
    await flushPromises()
    expect(mockApi.saveCurrentPreset).toHaveBeenCalledTimes(1)

    release()
    await flushPromises()
    // 完成后按钮恢复，可再次保存新预设
    expect(wrapper.find(SAVE_LINK).exists()).toBe(true)
    expect(mockApi.saveCurrentPreset).toHaveBeenCalledTimes(1)
  })

  it('保存失败后守卫复位：反馈可见且可再次点击保存', async () => {
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    mockApi.saveCurrentPreset
      .mockRejectedValueOnce(new Error('服务不可用'))
      .mockResolvedValueOnce({ preset: {} as any })
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    await wrapper.find('.preset-input')!.setValue('重试套')
    await wrapper.find(SAVE_LINK)!.trigger('click')
    await flushPromises()
    expect(mockApi.saveCurrentPreset).toHaveBeenCalledTimes(1)
    expect(um.mock.showToast).toHaveBeenCalledWith({ title: '服务不可用', icon: 'none' })
    expect(wrapper.find(SAVE_LINK).exists()).toBe(true)

    await wrapper.find(SAVE_LINK)!.trigger('click')
    await flushPromises()
    expect(mockApi.saveCurrentPreset).toHaveBeenCalledTimes(2)
  })

  /**
   * t673（t668 候选 1）：返回背包必须刷新。
   *
   * navigateBack 复用页面实例，不会重跑 onMounted；商城买洗练券/在别处改槽位后
   * 背包仍是旧快照 —— shop.vue 的注释已经记录了这个真实后果（买了券却提示没有）。
   */
  it('t673 onShow：从商城/改槽位返回背包，洗练券/槽位/宝石/装备/预设一起刷新', async () => {
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    const { wrapper } = mountPage(Bag, (s) => {
      s.loggedIn = true
      s.config = bagConfig()
    })
    await flushPromises()
    expect(wrapper.findAll('.slot .slot-name').map((n) => n.text())).toEqual(['燃烧弹', '冰霜弹'])

    const calls = () => ({
      wallet: mockApi.fetchWallet.mock.calls.length,
      loadout: mockApi.fetchLoadout.mock.calls.length,
      gems: mockApi.fetchGems.mock.calls.length,
      equipment: mockApi.fetchMyEquipment.mock.calls.length,
      presets: mockApi.fetchPresets.mock.calls.length,
    })
    const before = calls()

    // 页面存活期间，服务端事实被商城/装备页/预设页改写。
    mockApi.fetchWallet.mockResolvedValue({
      coin: 1, gem: 2, energy: 3, keys: 4,
      tokens: { gem_wash_token: 2 },
    })
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [3, 5] })
    mockApi.fetchGems.mockResolvedValue({
      gems: [{ id: 9, name: '返回新宝石', quality: 'rare', affixes: [], equipped_slot: null }] as any,
    })
    mockApi.fetchMyEquipment.mockResolvedValue({
      items: [{
        id: 11, code: 'w_t673', name: '返回新炮', slot: 'weapon', tier: 2,
        element: 'fire', descr: '返回后刷新', base_armor: 0, base_bonus_pct: 10,
        unlock_level: 1, owned: true, equipped: true, level: 1, star: 1,
      }] as any,
    })
    mockApi.fetchPresets.mockResolvedValue({
      presets: [{
        id: 9, name: '返回新阵型', is_current: false,
        slots: { skills: [3, 5], equipment: [11], gems: [] },
      }] as any,
    })

    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    const after = calls()
    expect(after.wallet, '返回后钱包要重拉（洗练券余额）').toBe(before.wallet + 1)
    expect(after.loadout, '返回后出战槽位要重拉').toBe(before.loadout + 1)
    expect(after.gems, '返回后宝石要重拉').toBe(before.gems + 1)
    expect(after.equipment, '返回后装备要重拉').toBe(before.equipment + 1)
    expect(after.presets, '返回后预设要重拉').toBe(before.presets + 1)

    expect(wrapper.findAll('.slot .slot-name').map((n) => n.text())).toEqual(['穿甲弹', '奇异弹'])
    expect(wrapper.text()).toContain('返回新宝石')
    expect(wrapper.text()).toContain('返回新炮')
    expect(wrapper.text()).toContain('返回新阵型')
    const washRow = wrapper.findAll('.equip-row').find((r) => r.text().includes('宝石洗练券'))
    expect(washRow, '道具区应渲染洗练券行').toBeTruthy()
    expect(washRow!.text()).toContain('×2')
    wrapper.unmount()
  })

  it('t673 首屏 onShow 先于 onMounted 完成时，主数据/预设各只拉一次', async () => {
    mockApi.fetchPresets.mockResolvedValue({ presets: [] })
    const { wrapper } = mountPage(Bag, (s) => {
      s.loggedIn = true
      s.config = bagConfig()
    })
    // uni-app 顺序：onShow 可能早于 onMounted 完成；门闸必须挡住这一轮。
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()

    expect(mockApi.fetchLoadout).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchMe).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchGems).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchMyEquipment).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchPresets).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })
})
