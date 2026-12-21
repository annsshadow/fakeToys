// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * LevelsView.vue 测试。
 *
 * 关卡页是写操作最密集的页面：启停、改血量、重新生成 100 关、看波次。
 * 全部走「命令式弹窗确认 → 调 API → 原行合并返回值」的套路，
 * 每个动作的成功/取消/失败三态都直接影响线上关卡数据，因此逐一断言。
 */
import { flushPromises, mount } from '@vue/test-utils'
import { ElDrawer, ElSelect } from 'element-plus'
import ElementPlus from 'element-plus'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'
import type { AdminLevelView } from '@/api'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'

const fetchLevels = vi.hoisted(() => vi.fn())
const updateLevel = vi.hoisted(() => vi.fn())
const regenerateLevels = vi.hoisted(() => vi.fn())
const fetchLevelWaves = vi.hoisted(() => vi.fn())
const updateLevelWaves = vi.hoisted(() => vi.fn())
const rebuildLevelWaves = vi.hoisted(() => vi.fn())
const box = vi.hoisted(() => ({ prompt: vi.fn(), confirm: vi.fn() }))

vi.mock('@/api', () => ({ fetchLevels, updateLevel, regenerateLevels, fetchLevelWaves, updateLevelWaves, rebuildLevelWaves }))
vi.mock('element-plus', async (importOriginal) => {
  const mod = await importOriginal<typeof import('element-plus')>()
  return { ...mod, ElMessageBox: box }
})

import LevelsView from '@/views/LevelsView.vue'

function levelFixture(overrides: Partial<AdminLevelView> = {}): AdminLevelView {
  return {
    id: 1,
    chapter: 1,
    name: '第1关',
    // seed 是 64 位 LCG 值的十进制字符串（t483 起可在编辑弹窗里改）。
    seed: '123456789',
    base_hp: 1000,
    wave_count: 5,
    difficulty: 1200,
    energy_cost: 6,
    is_boss: false,
    enabled: true,
    terrain_config: [
      { kind: 'oil_drum', x: 600, y: 600, param: 50 },
      { kind: 'mystery_terrain', x: 1, y: 1, param: 1 },
    ],
    star_targets: [60, 120, 180],
    // attempts / clears 是**必填**（服务端一直返回）——
    // 此前夹具里没有，于是类型门禁红了。
    attempts: 12,
    clears: 8,
    // 第 23 条产品决策：这两个字段是**必填**（服务端一直返回）——
    // 此前夹具里没有，于是类型门禁红了。
    player_authority: 'table',
    applied_to_players: true,
    clear_rate: 55,
    avg_wave: 3.2,
    ...overrides,
  }
}

async function mountLevels(
  items: AdminLevelView[] = [],
  total = items.length,
  opts: { readonly?: boolean } = {},
) {
  fetchLevels.mockResolvedValue({ items, total })
  const wrapper = mount(LevelsView, {
    global: {
      plugins: [ElementPlus],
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

describe('LevelsView 列表渲染', () => {
  it('加载成功：难度/通关率色阶、地形文案、状态如实渲染', async () => {
    const wrapper = await mountLevels([
      levelFixture({ id: 1, difficulty: 1000, clear_rate: 60 }),
      levelFixture({ id: 2, difficulty: 1500, clear_rate: 30, terrain_config: [] }),
      levelFixture({ id: 3, difficulty: 3000, clear_rate: 15, terrain_config: undefined as unknown as AdminLevelView['terrain_config'] }),
      levelFixture({ id: 4, difficulty: 4000, clear_rate: 5, enabled: false }),
    ])
    const text = wrapper.text()
    // 共 N 关
    expect(text).toContain('共 4 关')
    // 难度四档色阶都出现
    for (const d of ['1000‰', '1500‰', '3000‰', '4000‰']) expect(text).toContain(d)
    // 通关率已是百分数，直接展示
    expect(text).toContain('60.0%')
    expect(text).toContain('5.0%')
    // 地形：已知映射 + 未知回退原文 / 空数组与 undefined → 无
    expect(text).toContain('油桶、mystery_terrain')
    expect(text).toContain('无')
    // 状态
    expect(text).toContain('启用')
    expect(text).toContain('停用')
    wrapper.unmount()
  })

  it('查询按钮把章节/关键词传给 fetchLevels；空关键词传 undefined', async () => {
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as { chapter?: number; keyword: string; load: () => void }

    vm.keyword = '火'
    await wrapper.findAll('button').find((b) => b.text() === '查询')!.trigger('click')
    await flushPromises()
    expect(fetchLevels).toHaveBeenLastCalledWith({ chapter: undefined, keyword: '火' })

    vm.chapter = 3
    vm.keyword = ''
    await wrapper.findAll('button').find((b) => b.text() === '查询')!.trigger('click')
    await flushPromises()
    expect(fetchLevels).toHaveBeenLastCalledWith({ chapter: 3, keyword: undefined })
    wrapper.unmount()
  })

  // 第 66 轮：快速连续搜索时，旧请求的慢响应不得覆盖新结果（与 BattlesView/UsersView 同族守卫）。
  it('关键词连续搜索：旧响应后到不得覆盖新结果（第 66 轮）', async () => {
    type Deferred = { promise: Promise<unknown>; resolve: (v: unknown) => void }
    const deferred = (): Deferred => {
      let resolve!: (v: unknown) => void
      const promise = new Promise<unknown>((r) => { resolve = r })
      return { promise, resolve }
    }
    fetchLevels.mockReset()
    fetchLevels.mockResolvedValue({ items: [], total: 0 })
    const wrapper = mount(LevelsView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    const d1 = deferred()
    const d2 = deferred()
    fetchLevels.mockReset()
    fetchLevels.mockImplementationOnce(() => d1.promise)
    fetchLevels.mockImplementationOnce(() => d2.promise)
    const vm = wrapper.vm as unknown as { keyword: string; load: () => void }
    vm.keyword = '旧'
    vm.load()
    vm.keyword = '新'
    vm.load()
    d2.resolve({ items: [levelFixture({ id: 99, name: '新筛选结果' })], total: 1 })
    await flushPromises()
    d1.resolve({ items: [levelFixture({ id: 1, name: '旧筛选结果' })], total: 1 })
    await flushPromises()
    expect(wrapper.text()).toContain('新筛选结果')
    expect(wrapper.text()).not.toContain('旧筛选结果')
    wrapper.unmount()
  })
  it('加载失败：错误消息弹条 + 不崩溃', async () => {
    fetchLevels.mockRejectedValueOnce(new Error('数据库不可用'))
    const wrapper = mount(LevelsView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    expect(document.body.textContent).toContain('关卡加载失败：数据库不可用')
    wrapper.unmount()
  })
})

describe('LevelsView 启停开关', () => {
  it('启用成功：合并返回值、按新状态提示「已启用」', async () => {
    const row = levelFixture({ enabled: false })
    updateLevel.mockResolvedValueOnce({ level: { ...row, enabled: true } })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as { toggleEnabled: (r: AdminLevelView) => Promise<void> }
    await vm.toggleEnabled(row)
    await flushPromises()

    expect(updateLevel).toHaveBeenCalledWith(1, { enabled: true })
    expect(row.enabled).toBe(true)
    expect(document.body.textContent).toContain('第1关 已启用')
    wrapper.unmount()
  })

  it('停用成功：提示「已停用」', async () => {
    const row = levelFixture({ enabled: true })
    updateLevel.mockResolvedValueOnce({ level: { ...row, enabled: false } })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as { toggleEnabled: (r: AdminLevelView) => Promise<void> }
    await vm.toggleEnabled(row)
    await flushPromises()
    expect(document.body.textContent).toContain('第1关 已停用')
    wrapper.unmount()
  })

  it('启停失败：弹出错误消息', async () => {
    updateLevel.mockRejectedValueOnce(new Error('并发冲突'))
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as { toggleEnabled: (r: AdminLevelView) => Promise<void> }
    await vm.toggleEnabled(levelFixture())
    await flushPromises()
    expect(document.body.textContent).toContain('并发冲突')
    wrapper.unmount()
  })
})

describe('LevelsView 完整编辑（P5-3）', () => {
  it('提交**整行**字段（服务端白名单有 9 个键，此前界面只有 2 个入口）', async () => {
    const row = levelFixture({ base_hp: 1000 })
    updateLevel.mockResolvedValueOnce({ level: { ...row, base_hp: 500, wave_count: 7 } })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as {
      openEdit: (r: AdminLevelView) => void
      submitEdit: () => Promise<void>
      editForm: { base_hp: number; wave_count: number; star_targets: number[] }
      starTargetsText: string
    }
    vm.openEdit(row)
    vm.editForm.base_hp = 500
    vm.editForm.wave_count = 7
    vm.starTargetsText = '1000, 5000, 12000'
    await vm.submitEdit()
    await flushPromises()

    // 判据：提交的是**整行**，不是单个字段
    expect(updateLevel).toHaveBeenCalledWith(1, {
      name: row.name,
      seed: row.seed,
      base_hp: 500,
      wave_count: 7,
      difficulty: row.difficulty,
      energy_cost: row.energy_cost,
      star_targets: [1000, 5000, 12000],
      terrain_config: row.terrain_config,
      is_boss: row.is_boss,
    })
    expect(row.base_hp).toBe(500)
    expect(document.body.textContent).toContain('已保存')
    wrapper.unmount()
  })

  // t913：difficulty 是纯整数 override 字段，改了必须原样进提交载荷。
  // 上一条用例断言的是「未改动的 difficulty 也在整行里」，
  // 这一条盯的是「改动的值真的被提交」，而不是被表单默认值盖回去。
  it('难度改动随整行载荷提交，并用返回值回显', async () => {
    const row = levelFixture({ difficulty: 1200 })
    updateLevel.mockResolvedValueOnce({ level: { ...row, difficulty: 2500 } })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as {
      openEdit: (r: AdminLevelView) => void
      submitEdit: () => Promise<void>
      editForm: { difficulty: number }
    }
    vm.openEdit(row)
    vm.editForm.difficulty = 2500
    await vm.submitEdit()
    await flushPromises()

    expect(updateLevel).toHaveBeenCalledWith(1, expect.objectContaining({ difficulty: 2500 }))
    expect(row.difficulty).toBe(2500)
    wrapper.unmount()
  })

  it('难度非正：本地拦下、不提交并说清原因', async () => {
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as {
      openEdit: (r: AdminLevelView) => void
      submitEdit: () => Promise<void>
      editForm: { difficulty: number }
    }
    vm.openEdit(levelFixture())
    vm.editForm.difficulty = 0
    await vm.submitEdit()
    await flushPromises()

    expect(updateLevel).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('难度系数必须是正整数')
    wrapper.unmount()
  })

  it('星级门槛格式非法：不提交，并说清原因', async () => {
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as {
      openEdit: (r: AdminLevelView) => void
      submitEdit: () => Promise<void>
      starTargetsText: string
    }
    vm.openEdit(levelFixture())
    vm.starTargetsText = '1000, abc'
    await vm.submitEdit()
    await flushPromises()

    // 静默提交空数组 → 服务端整单拒绝 → 运营看到一句与输入无关的 400。
    // 所以这里必须**本地**拦下并说清。
    expect(updateLevel).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('星级门槛')
    wrapper.unmount()
  })

  it('防线血量非正：不提交', async () => {
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as {
      openEdit: (r: AdminLevelView) => void
      submitEdit: () => Promise<void>
      editForm: { base_hp: number }
      starTargetsText: string
    }
    vm.openEdit(levelFixture())
    vm.editForm.base_hp = 0
    await vm.submitEdit()
    await flushPromises()
    expect(updateLevel).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('保存失败：弹出错误消息', async () => {
    updateLevel.mockRejectedValueOnce(new Error('并发冲突'))
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as {
      openEdit: (r: AdminLevelView) => void
      submitEdit: () => Promise<void>
    }
    vm.openEdit(levelFixture())
    await vm.submitEdit()
    await flushPromises()
    expect(document.body.textContent).toContain('并发冲突')
    wrapper.unmount()
  })
})

// t483：后台逐关 override 交互补齐 —— seed 与 terrain_config 此前没有编辑入口。
// seed 是 64 位 LCG 值，必须按字符串传输；地形是 JSON 数组，必须在本地先校验，
// 否则服务端整单拒绝时运营看到的是一句与输入无关的 400。
describe('LevelsView 完整编辑：seed 与地形配置（t483）', () => {
  type EditVM = {
    openEdit: (r: AdminLevelView) => void
    submitEdit: () => Promise<void>
    editForm: { seed: string }
    terrainEditText: string
    starTargetsText: string
  }

  it('打开编辑回填 seed 与地形 JSON；保存时按字符串 seed + 解析后的地形提交', async () => {
    const row = levelFixture({
      seed: '-7046029255919282421',
      terrain_config: [{ kind: 'oil_drum', x: 1, y: 2, param: 3 }],
    })
    updateLevel.mockResolvedValueOnce({ level: { ...row, seed: '42', terrain_config: [] } })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as EditVM

    vm.openEdit(row)
    expect(vm.editForm.seed).toBe('-7046029255919282421')
    expect(JSON.parse(vm.terrainEditText)).toEqual([{ kind: 'oil_drum', x: 1, y: 2, param: 3 }])

    vm.editForm.seed = '42'
    vm.terrainEditText = '[{"kind":"mystery_terrain","x":9,"y":8,"param":0}]'
    vm.starTargetsText = '60, 120, 180'
    await vm.submitEdit()
    await flushPromises()

    expect(updateLevel).toHaveBeenCalledWith(1, expect.objectContaining({
      seed: '42',
      terrain_config: [{ kind: 'mystery_terrain', x: 9, y: 8, param: 0 }],
    }))
    // 成功回显：行被服务端返回值覆盖
    expect(row.seed).toBe('42')
    expect(row.terrain_config).toEqual([])
    wrapper.unmount()
  })

  it('地形不是合法 JSON：本地拦下、不提交且说清原因', async () => {
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as EditVM
    vm.openEdit(levelFixture())
    vm.terrainEditText = '[{"kind": "oil_drum",'
    await vm.submitEdit()
    await flushPromises()

    expect(updateLevel).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('地形配置')
    wrapper.unmount()
  })

  it('地形不是对象数组：本地拦下、不提交', async () => {
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as EditVM
    vm.openEdit(levelFixture())
    vm.terrainEditText = '42'
    await vm.submitEdit()
    await flushPromises()
    expect(updateLevel).not.toHaveBeenCalled()

    vm.terrainEditText = '[1, 2]'
    await vm.submitEdit()
    await flushPromises()
    expect(updateLevel).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('种子不是 int64 十进制字符串：本地拦下、不提交', async () => {
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as EditVM
    vm.openEdit(levelFixture())
    vm.starTargetsText = '60, 120, 180'

    for (const bad of ['12x', '', '9223372036854775808', '-9223372036854775809']) {
      vm.editForm.seed = bad
      await vm.submitEdit()
      await flushPromises()
    }
    expect(updateLevel).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('种子')
    wrapper.unmount()
  })
})

describe('LevelsView 重新生成 100 关', () => {
  it('确认后重新生成并刷新列表', async () => {
    box.confirm.mockResolvedValueOnce('confirm')
    regenerateLevels.mockResolvedValueOnce({ generated: 100 })
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as { onRegen: () => Promise<void> }
    await vm.onRegen()
    await flushPromises()

    expect(box.confirm).toHaveBeenCalled()
    expect(regenerateLevels).toHaveBeenCalledTimes(1)
    expect(document.body.textContent).toContain('已重新生成 100 关')
    expect(fetchLevels).toHaveBeenCalledTimes(2) // 挂载一次 + 生成后刷新一次
    wrapper.unmount()
  })

  it('取消确认：直接返回，不触发重新生成', async () => {
    box.confirm.mockRejectedValueOnce('cancel')
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as { onRegen: () => Promise<void> }
    await vm.onRegen()
    await flushPromises()
    expect(regenerateLevels).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('重新生成接口失败：弹出错误', async () => {
    box.confirm.mockResolvedValueOnce('confirm')
    regenerateLevels.mockRejectedValueOnce(new Error('生成器异常'))
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as { onRegen: () => Promise<void> }
    await vm.onRegen()
    await flushPromises()
    expect(document.body.textContent).toContain('生成器异常')
    wrapper.unmount()
  })

  // t31：重新生成覆盖全部 100 关，是破坏性写操作（后端 requireWritable）。
  // 只读账号此前仍能看到并点击，确认后必吃 403；必须与同页其它写按钮一致隐藏。
  it('readonly 账号：不显示「重新生成 100 关」按钮', async () => {
    const wrapper = await mountLevels([levelFixture()], 1, { readonly: true })
    expect(wrapper.text(), '只读账号不得看到全量重新生成入口').not.toContain('重新生成 100 关')
    expect(regenerateLevels).not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('LevelsView 工具栏与操作列交互', () => {
  it('关键词输入与章节下拉的 v-model 双向生效，查询按钮携带筛选参数', async () => {
    const wrapper = await mountLevels()
    // el-select 内部也有 input，必须用 placeholder 精确定位关键词输入框
    const input = wrapper.find('input[placeholder="按名称搜索"]')
    await input.setValue('火')
    expect((input.element as HTMLInputElement).value).toBe('火')

    const select = wrapper.findComponent(ElSelect)
    await select.vm.$emit('update:modelValue', 3)
    await flushPromises()

    await wrapper.findAll('button').find((b) => b.text() === '查询')!.trigger('click')
    await flushPromises()
    expect(fetchLevels).toHaveBeenLastCalledWith({ chapter: 3, keyword: '火' })
    wrapper.unmount()
  })

  it('操作列三个按钮（波次/改血量/启停）逐个点击走真实流程', async () => {
    const row = levelFixture({ id: 2, name: '交互关', enabled: false })
    fetchLevels.mockResolvedValue({ items: [row], total: 1 })
    // 编辑的返回值不带 enabled，避免合并后按钮状态提前翻转
    updateLevel
      .mockResolvedValueOnce({ level: { ...row, base_hp: 500 } })
      .mockResolvedValueOnce({ level: { ...row, enabled: true } })
    fetchLevelWaves.mockResolvedValue({ waves: [] })

    const wrapper = mount(LevelsView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    const buttons = wrapper.findAll('.el-table__row')[0].findAll('button')
    expect(buttons.map((b) => b.text())).toEqual(['波次', '编辑', '启用'])

    await buttons[0].trigger('click') // 波次
    await flushPromises()
    expect(fetchLevelWaves).toHaveBeenCalledWith(2)

    // 「编辑」现在开的是**整行编辑对话框**（P5-3），
    // 所以流程是：开对话框 → 改字段 → 提交。
    await buttons[1].trigger('click') // 编辑
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      editForm: { base_hp: number }
      starTargetsText: string
      submitEdit: () => Promise<void>
    }
    vm.editForm.base_hp = 500
    vm.starTargetsText = '1000, 5000, 12000'
    await vm.submitEdit()
    await flushPromises()
    expect(updateLevel).toHaveBeenCalledWith(2, expect.objectContaining({ base_hp: 500 }))

    await buttons[2].trigger('click') // 启用
    await flushPromises()
    expect(updateLevel).toHaveBeenLastCalledWith(2, { enabled: true })
    expect(document.body.textContent).toContain('交互关 已启用')
    wrapper.unmount()
  })

  it('抽屉关闭走 v-model 的 onUpdate 处理器', async () => {
    fetchLevelWaves.mockResolvedValue({ waves: [] })
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as { openWaves: (r: AdminLevelView) => Promise<void>; waveDrawer: boolean }
    await vm.openWaves(levelFixture())
    await flushPromises()
    expect(vm.waveDrawer).toBe(true)

    await wrapper.findComponent(ElDrawer).vm.$emit('update:modelValue', false)
    await flushPromises()
    expect(vm.waveDrawer).toBe(false)
    wrapper.unmount()
  })
})

describe('LevelsView 波次抽屉', () => {
  it('打开抽屉加载波次：spawns 摊平为可读文本，非数组显示「—」', async () => {
    fetchLevelWaves.mockResolvedValueOnce({
      waves: [
        { wave_index: 1, spawns: [{ enemy_id: 3, count: 5, interval: 800, delay: 0 }] },
        { wave_index: 2, spawns: 'corrupted' },
      ],
    })
    const wrapper = await mountLevels([levelFixture({ name: '试炼一' })])
    const vm = wrapper.vm as unknown as {
      openWaves: (r: AdminLevelView) => Promise<void>
      waveDrawer: boolean
    }
    await vm.openWaves(levelFixture({ id: 7, name: '试炼一' }))
    await flushPromises()

    expect(fetchLevelWaves).toHaveBeenCalledWith(7)
    expect(vm.waveDrawer).toBe(true)
    // el-drawer 默认不 teleport，渲染在组件树内
    const text = wrapper.text()
    expect(text).toContain('试炼一 · 波次编排')
    expect(text).toContain('#3×5（间隔 800ms，延迟 0ms）')
    expect(text).toContain('—')
    wrapper.unmount()
  })

  it('波次接口失败：弹错误且抽屉已打开（用户能看到失败重试入口）', async () => {
    fetchLevelWaves.mockRejectedValueOnce(new Error('波次查询失败'))
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as { openWaves: (r: AdminLevelView) => Promise<void>; waveDrawer: boolean }
    await vm.openWaves(levelFixture())
    await flushPromises()
    expect(vm.waveDrawer).toBe(true)
    expect(document.body.textContent).toContain('波次查询失败')
    wrapper.unmount()
  })

  it('抽屉在无目标行时打开不炸：标题回退为空串（防御分支）', async () => {
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as { waveDrawer: boolean; waveTarget: AdminLevelView | null }
    vm.waveDrawer = true
    vm.waveTarget = null
    await flushPromises()
    expect(wrapper.text()).toContain('· 波次编排')
    wrapper.unmount()
  })

  // 第 73 轮：快速连开两个关卡的波次抽屉，旧关慢响应不得覆盖新关的波次列表。
  it('波次抽屉连开：旧关慢响应后到不得覆盖新关波次（第 73 轮）', async () => {
    type Deferred = { promise: Promise<unknown>; resolve: (v: unknown) => void }
    const deferred = (): Deferred => {
      let resolve!: (v: unknown) => void
      const promise = new Promise<unknown>((r) => { resolve = r })
      return { promise, resolve }
    }
    fetchLevelWaves.mockReset()
    const dOld = deferred()
    const dNew = deferred()
    fetchLevelWaves.mockImplementationOnce(() => dOld.promise)
    fetchLevelWaves.mockImplementationOnce(() => dNew.promise)
    const wrapper = await mountLevels([levelFixture({ id: 1, name: '旧关' }), levelFixture({ id: 2, name: '新关' })])
    const vm = wrapper.vm as unknown as {
      openWaves: (r: AdminLevelView) => Promise<void>
      waveRows: Array<{ wave_index: number; spawns: unknown }>
    }
    // 先开旧关再开新关；新关的响应先到，旧关的慢响应后到。
    const pOld = vm.openWaves(levelFixture({ id: 1, name: '旧关' }))
    const pNew = vm.openWaves(levelFixture({ id: 2, name: '新关' }))
    dNew.resolve({ waves: [{ wave_index: 9, spawns: [{ enemy_id: 99, count: 2, interval: 500, delay: 0 }] }] })
    await flushPromises()
    dOld.resolve({ waves: [{ wave_index: 1, spawns: [{ enemy_id: 1, count: 5, interval: 800, delay: 0 }] }] })
    await Promise.all([pOld, pNew])
    await flushPromises()
    // 抽屉标题跟随最后一次点击（新关），波次列表也必须是新关的。
    expect(vm.waveRows).toEqual([{ wave_index: 9, spawns: [{ enemy_id: 99, count: 2, interval: 500, delay: 0 }] }])
    expect(wrapper.text()).toContain('#99×2（间隔 500ms，延迟 0ms）')
    expect(wrapper.text()).not.toContain('#1×5（间隔 800ms，延迟 0ms）')
    wrapper.unmount()
  })

  // 可编辑抽屉的核心契约：保存调用 PUT、成功用响应回填、失败展示后端原文。
  type WaveVM = {
    openWaves: (r: ReturnType<typeof levelFixture>) => Promise<void>
    saveWaves: () => Promise<void>
    rebuildWavesFromGenerator: () => Promise<void>
    addWave: () => void
    removeWave: (i: number) => void
    addSpawn: (w: { spawns: unknown[] }) => void
    removeSpawn: (w: { spawns: unknown[] }, i: number) => void
    waveRows: Array<{ wave_index: number; spawns: Array<{ enemy_id: number; count: number; interval: number; delay: number }> }>
  }

  it('保存波次成功：调用 PUT 整关替换，并用响应回填 waveRows', async () => {
    const before = { wave_index: 0, spawns: [{ enemy_id: 3, count: 5, interval: 800, delay: 0 }] }
    const after = { wave_index: 0, spawns: [{ enemy_id: 3, count: 9, interval: 900, delay: 50 }] }
    fetchLevelWaves.mockResolvedValueOnce({ waves: [before] })
    updateLevelWaves.mockResolvedValueOnce({ waves: [after] })
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as WaveVM
    await vm.openWaves(levelFixture({ id: 2, name: '保存关' }))
    await flushPromises()
    await vm.saveWaves()
    await flushPromises()

    expect(updateLevelWaves).toHaveBeenCalledWith(2, [before])
    // 回填的是**响应**里的值，不是提交前的值 —— 证明运营看到的是服务端最终落库结果。
    expect(vm.waveRows).toEqual([after])
    expect(document.body.textContent).toContain('波次已保存')
    wrapper.unmount()
  })

  it('保存波次失败 400：原样展示后端校验文案，不吞成通用错误', async () => {
    fetchLevelWaves.mockResolvedValueOnce({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 3, count: 1, interval: 800, delay: 0 }] }],
    })
    const detail = '第 1 波第 2 组的 count 必须在 1..1000'
    const apiErr = Object.assign(new Error(detail), { status: 400, code: 'bad_input' })
    updateLevelWaves.mockRejectedValueOnce(apiErr)
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as WaveVM
    await vm.openWaves(levelFixture({ id: 2 }))
    await flushPromises()
    await vm.saveWaves()
    await flushPromises()

    expect(document.body.textContent).toContain(detail)
    expect(document.body.textContent).not.toContain('保存失败，请稍后重试')
    // 失败不得用响应覆盖本地编辑，运营能改完重试。
    expect(vm.waveRows[0].spawns[0].count).toBe(1)
    wrapper.unmount()
  })

  // 单关重建：确认后调用 POST rebuild，并用响应回填编辑区与列表行波数。
  it('从生成器重建：调用新接口，成功回填波次与列表 wave_count', async () => {
    const dirty = { wave_index: 0, spawns: [{ enemy_id: 9, count: 1, interval: 0, delay: 0 }] }
    const restored = [
      { wave_index: 0, spawns: [{ enemy_id: 1, count: 2, interval: 800, delay: 0 }] },
      { wave_index: 1, spawns: [{ enemy_id: 2, count: 3, interval: 900, delay: 100 }] },
    ]
    fetchLevelWaves.mockResolvedValueOnce({ waves: [dirty] })
    rebuildLevelWaves.mockResolvedValueOnce({ waves: restored })
    const row = levelFixture({ id: 7, wave_count: 1 })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as WaveVM
    await vm.openWaves(row)
    await flushPromises()
    await vm.rebuildWavesFromGenerator()
    await flushPromises()

    expect(rebuildLevelWaves).toHaveBeenCalledWith(7)
    expect(vm.waveRows).toEqual(restored)
    expect(row.wave_count).toBe(2)
    expect(document.body.textContent).toContain('已按生成器重建波次')
    wrapper.unmount()
  })

  it('增删波次与刷怪组后 wave_index 自动重排为 0..n-1', async () => {
    fetchLevelWaves.mockResolvedValueOnce({ waves: [] })
    const wrapper = await mountLevels()
    const vm = wrapper.vm as unknown as WaveVM
    await vm.openWaves(levelFixture({ id: 2 }))
    await flushPromises()

    vm.addWave()
    vm.addWave()
    vm.addWave()
    expect(vm.waveRows.map((w) => w.wave_index)).toEqual([0, 1, 2])
    // 每波默认带一组刷怪，且字段合法。
    expect(vm.waveRows[0].spawns).toHaveLength(1)

    // 删掉中间那波，剩余两波必须重新连续（不能留 0,2）。
    vm.removeWave(1)
    expect(vm.waveRows.map((w) => w.wave_index)).toEqual([0, 1])

    // 刷怪组增删：加一组变两组，删一组回一组。
    vm.addSpawn(vm.waveRows[0])
    expect(vm.waveRows[0].spawns).toHaveLength(2)
    vm.removeSpawn(vm.waveRows[0], 0)
    expect(vm.waveRows[0].spawns).toHaveLength(1)
    wrapper.unmount()
  })

  // t25 F1：切关时旧请求没回来，上一关的波次不能留在抽屉里被保存到新关。
  it('切关立即清空旧波次，加载中不许保存（t25 F1）', async () => {
    fetchLevelWaves.mockResolvedValueOnce({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 2, interval: 800, delay: 0 }] }],
    })
    const wrapper = await mountLevels([levelFixture({ id: 5 })])
    const vm = wrapper.vm as unknown as {
      openWaves: (r: AdminLevelView) => Promise<void>
      waveRows: Array<{ wave_index: number }>
      waveLoading: boolean
    }
    await vm.openWaves(levelFixture({ id: 5 }))
    await flushPromises()
    expect(vm.waveRows).toHaveLength(1)

    let resolveB: (v: unknown) => void = () => {}
    fetchLevelWaves.mockImplementationOnce(
      () => new Promise((r) => { resolveB = r }),
    )
    const pending = vm.openWaves(levelFixture({ id: 6 }))
    await flushPromises()
    expect(vm.waveRows, '上一关的波次必须立刻清空').toHaveLength(0)
    expect(vm.waveLoading).toBe(true)
    resolveB({ waves: [] })
    await pending
    await flushPromises()
    expect(vm.waveLoading).toBe(false)
    wrapper.unmount()
  })

  // t25 F2：只读账号在波次抽屉里不能有任何写入口。
  it('readonly 账号：波次抽屉不出现保存按钮，字段全禁用（t25 F2）', async () => {
    fetchLevelWaves.mockResolvedValue({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 2, interval: 800, delay: 0 }] }],
    })
    const wrapper = await mountLevels([levelFixture()], 1, { readonly: true })
    const vm = wrapper.vm as unknown as { openWaves: (r: AdminLevelView) => Promise<void> }
    await vm.openWaves(levelFixture())
    await flushPromises()

    expect(wrapper.text(), '只读账号不得看到保存入口').not.toContain('保存波次')
    expect(wrapper.text(), '只读账号不得看到重建入口').not.toContain('从生成器重建')
    const numbers = wrapper.findAllComponents({ name: 'ElInputNumber' })
    expect(numbers.length).toBeGreaterThan(0)
    for (const n of numbers) expect(n.props('disabled')).toBe(true)
    wrapper.unmount()
  })

  // t53：补齐「按 wave_index 渲染」的显式断言 —— 此前只断言了 spawns 摊平文本，
  // 没有断言每波卡片读出后端给的 wave_index；索引错位会让运营改错波次。
  it('打开抽屉：每波按后端 wave_index 标注「第 N 波」', async () => {
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({
      waves: [
        { wave_index: 0, spawns: [{ enemy_id: 1, count: 2, interval: 800, delay: 0 }] },
        { wave_index: 1, spawns: [{ enemy_id: 2, count: 3, interval: 900, delay: 100 }] },
        { wave_index: 2, spawns: [{ enemy_id: 3, count: 4, interval: 1000, delay: 200 }] },
      ],
    })
    const wrapper = await mountLevels([levelFixture()])
    const vm = wrapper.vm as unknown as { openWaves: (r: AdminLevelView) => Promise<void> }
    await vm.openWaves(levelFixture())
    await flushPromises()

    const text = wrapper.text()
    expect(text).toContain('第 0 波')
    expect(text).toContain('第 1 波')
    expect(text).toContain('第 2 波')
    expect(text).toContain('共 3 波')
    wrapper.unmount()
  })

  // t53：增删后 wave_index 重排已有用例，但「保存请求体与界面一致」没验 ——
  // 若 reindex 只改了显示数组、真正提交时用了旧快照，运营看到的和实际落库的会不一致。
  it('增删波次后保存：PUT 请求体与界面 waveRows 完全一致且索引连续', async () => {
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({ waves: [] })
    updateLevelWaves.mockReset()
    const saved = [
      { wave_index: 0, spawns: [{ enemy_id: 1, count: 1, interval: 800, delay: 0 }] },
      { wave_index: 1, spawns: [{ enemy_id: 1, count: 1, interval: 800, delay: 0 }] },
    ]
    updateLevelWaves.mockResolvedValue({ waves: saved })
    const wrapper = await mountLevels([levelFixture({ id: 4, wave_count: 0 })])
    const vm = wrapper.vm as unknown as WaveVM & {
      levels: Array<{ id: number; wave_count: number }>
    }
    await vm.openWaves(levelFixture({ id: 4 }))
    await flushPromises()

    vm.addWave()
    vm.addWave()
    vm.removeWave(0) // 先加两波再删第一波：剩余一波必须重排成索引 0
    vm.addWave()     // 再补一波：索引 0,1
    await flushPromises()
    expect(vm.waveRows.map((w) => w.wave_index)).toEqual([0, 1])

    // 记录提交瞬间的界面状态（保存后会被响应回填，所以要在调用前留快照）。
    const uiSnapshot = JSON.parse(JSON.stringify(vm.waveRows))
    await vm.saveWaves()
    await flushPromises()

    expect(updateLevelWaves).toHaveBeenCalledTimes(1)
    expect(updateLevelWaves).toHaveBeenCalledWith(4, uiSnapshot)
    wrapper.unmount()
  })

  // t53：saveWaves 成功同步列表 wave_count 此前只在「生成器重建」路径验过，
  // 正常保存路径没有断言 —— 运营改完波数后列表仍显示旧值是可见的数据错位。
  it('保存成功：响应回填编辑区并同步列表行 wave_count', async () => {
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 1, interval: 800, delay: 0 }] }],
    })
    updateLevelWaves.mockReset()
    const after = [
      { wave_index: 0, spawns: [{ enemy_id: 1, count: 1, interval: 800, delay: 0 }] },
      { wave_index: 1, spawns: [{ enemy_id: 2, count: 2, interval: 900, delay: 0 }] },
    ]
    updateLevelWaves.mockResolvedValue({ waves: after })
    const row = levelFixture({ id: 9, wave_count: 1 })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as WaveVM
    await vm.openWaves(row)
    await flushPromises()

    vm.addWave() // 界面加到 2 波
    await vm.saveWaves()
    await flushPromises()

    expect(vm.waveRows).toEqual(after)          // 编辑区用响应回填
    expect(row.wave_count).toBe(2)              // 列表行同步服务端最终波数
    wrapper.unmount()
  })

  // t53：readonly 下的新增/删除/添加第一波按钮此前没验，只验了保存与字段 ——
  // 这些入口若漏挂 disabled，只读账号仍能在界面上改编辑区数据（虽无法提交）。
  it('readonly 账号：新增/删除/添加第一波入口全部禁用', async () => {
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 2, interval: 800, delay: 0 }] }],
    })
    const wrapper = await mountLevels([levelFixture()], 1, { readonly: true })
    const vm = wrapper.vm as unknown as { openWaves: (r: AdminLevelView) => Promise<void> }
    await vm.openWaves(levelFixture())
    await flushPromises()

    const byText = (needle: string) =>
      wrapper.findAllComponents({ name: 'ElButton' }).filter((b) => b.text().includes(needle))
    const add = byText('新增波次')
    const del = byText('删除本波')
    expect(add.length).toBeGreaterThan(0)
    expect(del.length).toBeGreaterThan(0)
    for (const b of [...add, ...del]) expect(b.props('disabled')).toBe(true)
    wrapper.unmount()

    // 空态下的「添加第一波」也必须禁用（另一个入口，非空态时不渲染）。
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({ waves: [] })
    const wrapper2 = await mountLevels([levelFixture()], 1, { readonly: true })
    const vm2 = wrapper2.vm as unknown as { openWaves: (r: AdminLevelView) => Promise<void> }
    await vm2.openWaves(levelFixture())
    await flushPromises()
    const first = wrapper2.findAllComponents({ name: 'ElButton' })
      .filter((b) => b.text().includes('添加第一波'))
    expect(first.length).toBeGreaterThan(0)
    expect(first[0].props('disabled')).toBe(true)
    wrapper2.unmount()
  })

  // t53：保存中重复点击是任务点名的缺陷形态。代码有 waveSaving 守卫但无测试，
  // 这里用未决 Promise 卡住第一次保存，第二次点击必须被拦（只发一次 PUT）。
  it('保存中重复点击：只发一次 PUT（waveSaving 守卫）', async () => {
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 1, interval: 800, delay: 0 }] }],
    })
    updateLevelWaves.mockReset()
    let resolveSave!: (v: unknown) => void
    updateLevelWaves.mockImplementationOnce(
      () => new Promise((r) => { resolveSave = r }),
    )
    const wrapper = await mountLevels([levelFixture({ id: 3, wave_count: 1 })])
    const vm = wrapper.vm as unknown as WaveVM & { waveSaving: boolean }
    await vm.openWaves(levelFixture({ id: 3 }))
    await flushPromises()

    const p1 = vm.saveWaves()
    await flushPromises()
    expect(vm.waveSaving).toBe(true)
    const p2 = vm.saveWaves() // 保存中再点：必须直接返回，不再发请求
    expect(updateLevelWaves).toHaveBeenCalledTimes(1)

    resolveSave({ waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 9, interval: 800, delay: 0 }] }] })
    await Promise.all([p1, p2])
    await flushPromises()
    expect(vm.waveSaving).toBe(false)
    wrapper.unmount()
  })

  // t53 缺陷修复：saveWaves 与 rebuild 同为写操作，但重建函数有 isReadonly
  // 守卫、saveWaves 曾漏掉 —— 仅靠模板 v-if 隐藏按钮不是 fail-closed，
  // 程序化触发（键盘快捷键/状态竞态重渲染）仍会让 readonly 发出 PUT。
  // 此用例在修复前会红（updateLevelWaves 被调用），修复后必须零调用。
  it('readonly 账号直接调用 saveWaves 也不得发 PUT（函数级守卫）', async () => {
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 2, interval: 800, delay: 0 }] }],
    })
    updateLevelWaves.mockReset()
    updateLevelWaves.mockResolvedValue({ waves: [] })
    const wrapper = await mountLevels([levelFixture()], 1, { readonly: true })
    const vm = wrapper.vm as unknown as WaveVM
    await vm.openWaves(levelFixture())
    await flushPromises()

    await vm.saveWaves()
    await flushPromises()

    expect(updateLevelWaves, 'readonly 不得发出写请求，守卫必须在函数级 fail-closed')
      .not.toHaveBeenCalled()
    wrapper.unmount()
  })

  // t143：加载 / 保存未决时编辑区必须锁住。
  // 两种响应都会整段回填 waveRows：此间新增/删除的波次与刷怪组会被静默吞掉，
  // 运营看到的编辑结果与实际落库内容不一致。
  it('波次加载中：新增入口禁用且函数级拒绝，不产生会被回填吞掉的幻影波', async () => {
    fetchLevelWaves.mockReset()
    let resolveLoad!: (v: unknown) => void
    fetchLevelWaves.mockImplementationOnce(() => new Promise((r) => { resolveLoad = r }))
    const wrapper = await mountLevels([levelFixture({ id: 12 })])
    const vm = wrapper.vm as unknown as WaveVM & { waveLoading: boolean }
    const pending = vm.openWaves(levelFixture({ id: 12 }))
    await flushPromises()
    expect(vm.waveLoading).toBe(true)

    // 空态「添加第一波」在加载中必须禁用（描述已经写着「加载中…」）。
    const first = wrapper.findAllComponents({ name: 'ElButton' }).filter((b) => b.text().includes('添加第一波'))
    expect(first.length).toBeGreaterThan(0)
    expect(first[0].props('disabled'), '加载中不得允许新增波次').toBe(true)
    // 模板 disabled 不是 fail-closed：程序化调用同样必须 no-op。
    vm.addWave()
    expect(vm.waveRows).toHaveLength(0)

    resolveLoad({ waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 1, interval: 800, delay: 0 }] }] })
    await pending
    await flushPromises()
    expect(vm.waveRows, '加载结果原样落地，未被幻影波干扰').toHaveLength(1)
    wrapper.unmount()
  })

  it('保存未决时：新增/删除波次与刷怪组被拒绝，不会被响应回填吞掉', async () => {
    fetchLevelWaves.mockReset()
    fetchLevelWaves.mockResolvedValue({
      waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 1, interval: 800, delay: 0 }] }],
    })
    updateLevelWaves.mockReset()
    let resolveSave!: (v: unknown) => void
    updateLevelWaves.mockImplementationOnce(() => new Promise((r) => { resolveSave = r }))
    const wrapper = await mountLevels([levelFixture({ id: 13, wave_count: 1 })])
    const vm = wrapper.vm as unknown as WaveVM & { waveSaving: boolean }
    await vm.openWaves(levelFixture({ id: 13 }))
    await flushPromises()

    const p = vm.saveWaves()
    await flushPromises()
    expect(vm.waveSaving).toBe(true)

    const add = wrapper.findAllComponents({ name: 'ElButton' }).filter((b) => b.text().includes('新增波次'))
    expect(add[0].props('disabled'), '保存中不得继续改编辑区').toBe(true)

    vm.addWave()
    vm.addSpawn(vm.waveRows[0])
    vm.removeWave(0)
    expect(vm.waveRows, '保存中的编辑必须 no-op').toHaveLength(1)
    expect(vm.waveRows[0].spawns).toHaveLength(1)

    resolveSave({ waves: [{ wave_index: 0, spawns: [{ enemy_id: 1, count: 9, interval: 800, delay: 0 }] }] })
    await p
    await flushPromises()
    expect(vm.waveSaving).toBe(false)
    expect(vm.waveRows[0].spawns[0].count).toBe(9)
    wrapper.unmount()
  })

})

describe('LevelsView 加载失败不得伪装成空态（t242）', () => {
  it('关卡拉取失败：DOM 里保留错误原文与重试入口，重试请求次数 +1', async () => {
    fetchLevels.mockRejectedValueOnce(new Error('关卡服务不可用'))
    const wrapper = await mountLevels()

    expect(wrapper.text(), '失败时必须留下可读错误，而不是只剩空态').toContain('关卡列表加载失败')
    expect(wrapper.text()).toContain('关卡服务不可用')
    const retry = wrapper.findAll('button').find((b) => b.text() === '重试')
    expect(retry, '失败态必须提供重试入口').toBeTruthy()

    await retry!.trigger('click')
    await flushPromises()
    expect(fetchLevels).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })
})

describe('LevelsView 只读账号的函数级写守卫（t266）', () => {
  it('模板隐藏之外：直接调用启停/编辑保存/重新生成都不发请求', async () => {
    box.confirm.mockResolvedValue(undefined)
    const row = levelFixture({ id: 1, enabled: true })
    fetchLevels.mockResolvedValue({ items: [row], total: 1 })
    updateLevel.mockResolvedValue({ level: row })
    regenerateLevels.mockResolvedValue({ generated: 100 })
    const wrapper = mount(LevelsView, {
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
    await flushPromises()
    const vm = wrapper.vm as unknown as {
      toggleEnabled: (r: AdminLevelView) => Promise<void>
      onRegen: () => Promise<void>
      openEdit: (r: AdminLevelView) => void
      submitEdit: () => Promise<void>
    }

    await vm.toggleEnabled(row)
    vm.openEdit(row)
    await vm.submitEdit()
    await vm.onRegen()
    await flushPromises()

    expect(updateLevel, '只读账号不得启停/保存关卡').not.toHaveBeenCalled()
    expect(regenerateLevels, '只读账号不得重新生成关卡').not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('LevelsView 编辑后筛选结果同步', () => {
  it('关键词筛选下改名：保存后按当前筛选重拉，不让旧行留在结果里', async () => {
    const row = levelFixture({ id: 2, name: '旧名字' })
    const wrapper = await mountLevels([row])
    const vm = wrapper.vm as unknown as {
      keyword: string
      openEdit: (r: AdminLevelView) => void
      editForm: { name: string }
      starTargetsText: string
      submitEdit: () => Promise<void>
    }
    vm.keyword = '旧'
    updateLevel.mockResolvedValueOnce({ level: { ...row, name: '新名字' } })
    vm.openEdit(row)
    vm.editForm.name = '新名字'
    vm.starTargetsText = '60, 120, 180'
    const before = fetchLevels.mock.calls.length

    await vm.submitEdit()
    await flushPromises()

    expect(fetchLevels, '改名后该行可能不再匹配关键词筛选，必须按当前条件重拉').toHaveBeenCalledTimes(before + 1)
    expect(fetchLevels).toHaveBeenLastCalledWith({ chapter: undefined, keyword: '旧' })
    wrapper.unmount()
  })
})

// t964：固定 limit=200 的关卡表在 total > 已加载条数时曾是「静默截断」——
// 页签显示真实 total，表格却只显示前若干条，运营以为关卡丢了。
describe('LevelsView 列表截断提示（t964）', () => {
  it('total 超过已加载条数：显示「仅显示前 N 条，请用筛选」提示', async () => {
    const items = Array.from({ length: 3 }, (_, i) => levelFixture({ id: i + 1 }))
    const wrapper = await mountLevels(items, 250)
    const text = wrapper.text()
    expect(text, '被截断时必须给出可见提示，不能让运营以为关卡丢失').toContain('仅显示前')
    expect(text).toContain('3 条')
    expect(text, '必须引导用户用筛选缩小范围，而不是误以为数据不全').toContain('筛选')
    wrapper.unmount()
  })

  it('total 不超过已加载条数：不显示截断提示', async () => {
    const items = Array.from({ length: 3 }, (_, i) => levelFixture({ id: i + 1 }))
    const wrapper = await mountLevels(items, 3)
    expect(wrapper.text(), '数据完整时不该出现误导性的截断提示').not.toContain('仅显示前')
    wrapper.unmount()
  })
})
