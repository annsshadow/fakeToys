// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * ContentView.vue 测试。
 *
 * 公告与兑换码页的表单校验全在前端：
 * - 公告标题/正文必填；
 * - 兑换码奖励「货币:数量」解析（半角/全角冒号、逗号分隔、非法项整体拒绝）；
 * - 提交成功后表单重置并重新拉取列表。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, ref } from 'vue'
import { fmtTime } from '@/utils/format'
import { ADMIN_ROLE_KEY } from '@/utils/adminRole'

const fetchAnnouncements = vi.hoisted(() => vi.fn())
const createAnnouncement = vi.hoisted(() => vi.fn())
const updateAnnouncement = vi.hoisted(() => vi.fn())
const deleteAnnouncement = vi.hoisted(() => vi.fn())
const fetchRedeemCodes = vi.hoisted(() => vi.fn())
const createRedeemCode = vi.hoisted(() => vi.fn())
const createRedeemCodesBatch = vi.hoisted(() => vi.fn())
const setRedeemCodeEnabled = vi.hoisted(() => vi.fn())
const fetchAuditLogs = vi.hoisted(() => vi.fn())
const fetchAdminRedeemUsages = vi.hoisted(() => vi.fn())
const exportAnnouncementsCsv = vi.hoisted(() => vi.fn())
const exportRedeemCodesCsv = vi.hoisted(() => vi.fn())
const exportAuditLogsCsv = vi.hoisted(() => vi.fn())
const box = vi.hoisted(() => ({ confirm: vi.fn(), alert: vi.fn(), prompt: vi.fn() }))

vi.mock('@/api', () => ({
  fetchAnnouncements,
  createAnnouncement,
  updateAnnouncement,
  deleteAnnouncement,
  fetchRedeemCodes,
  createRedeemCode,
  createRedeemCodesBatch,
  setRedeemCodeEnabled,
  fetchAuditLogs,
  fetchAdminRedeemUsages,
  exportAnnouncementsCsv,
  exportRedeemCodesCsv,
  exportAuditLogsCsv,
}))
vi.mock('element-plus', async (importOriginal) => {
  const mod = await importOriginal<typeof import('element-plus')>()
  return { ...mod, ElMessageBox: box }
})

import ContentView from '@/views/ContentView.vue'

type Row = Record<string, unknown>

/** 使用记录玩家列是 el-link（第 51 轮），点击跳转用户页 —— 必须注入真实 router。 */
let lastRouter: ReturnType<typeof createRouter> | null = null

async function makeRouter() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/content', component: { template: '<div />' } },
      { path: '/admin/users', component: { template: '<div />' } },
    ],
  })
  await router.push('/content')
  await router.isReady()
  lastRouter = router
  return router
}

async function mountContent(
  data: { announcements?: Row[]; codes?: Row[]; logs?: Row[] } = {},
  opts: { readonly?: boolean } = {},
) {
  fetchAnnouncements.mockResolvedValue({ items: data.announcements ?? [] })
  fetchRedeemCodes.mockResolvedValue({ items: data.codes ?? [] })
  fetchAuditLogs.mockResolvedValue({ items: data.logs ?? [] })
  fetchAdminRedeemUsages.mockResolvedValue({ items: [], total: 0 })
  const router = await makeRouter()
  const wrapper = mount(ContentView, {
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

type Vm = {
  annForm: { title: string; body: string; published: boolean }
  codeForm: { code: string; reward: string; max_uses: number; expires_at: string }
  parseReward: (s: string) => Record<string, number> | null
  rewardText: (v: Record<string, number> | undefined) => string
  submitAnnouncement: () => Promise<void>
  submitCode: () => Promise<void>
  fmtTime: (s: string) => string
}

beforeEach(() => {
  vi.clearAllMocks()
})

describe('ContentView 列表渲染', () => {
  it('表单与页签的真实交互：公告/兑换码输入 v-model、立即发布勾选、页签切换', async () => {
    const wrapper = await mountContent()

    // 公告表单：标题输入、正文 textarea、立即发布勾选（三个 v-model 处理器）
    const title = wrapper.find('input[placeholder="例如：1.2 版本更新说明"]')
    await title.setValue('交互公告')
    const body = wrapper.find('textarea')
    await body.setValue('交互正文')
    const vm = wrapper.vm as unknown as Vm
    expect(vm.annForm).toEqual({ title: '交互公告', body: '交互正文', published: false })
    await wrapper.find('input[type="checkbox"]').setValue(true)
    await flushPromises()
    expect(vm.annForm.published).toBe(true)

    // 兑换码表单：码 / 奖励 / 过期时间三个输入 + 次数上限数字输入
    await wrapper.find('input[placeholder="LYP-2026-XXXX"]').setValue('LYP-VT')
    await wrapper.find('input[placeholder="coin:10000, gem:100"]').setValue('coin:7')
    await wrapper.find('input[placeholder="2026-12-31T23:59:59Z"]').setValue('2026-06-01T00:00:00Z')
    expect(vm.codeForm).toEqual({
      code: 'LYP-VT',
      reward: 'coin:7',
      max_uses: 100,
      expires_at: '2026-06-01T00:00:00Z',
    })

    // 点击「审计日志」页签 → el-tabs 的 update:modelValue
    await wrapper.findAll('.el-tabs__item').find((t) => t.text() === '审计日志')!.trigger('click')
    await flushPromises()
    const vmWithTab = wrapper.vm as unknown as { activeTab: string }
    expect(vmWithTab.activeTab).toBe('logs')
    wrapper.unmount()
  })

  it('次数上限（el-input-number）的 v-model 联动', async () => {
    const { ElInputNumber } = await import('element-plus')
    const wrapper = await mountContent()
    const nums = wrapper.findAllComponents(ElInputNumber)
    // 第 57 轮起有两个：次数上限 + 批量生成数量（第一个仍是次数上限）
    expect(nums.length).toBeGreaterThanOrEqual(1)
    await nums[0].vm.$emit('update:modelValue', 7)
    await flushPromises()
    const vm = wrapper.vm as unknown as Vm
    expect(vm.codeForm.max_uses).toBe(7)
    wrapper.unmount()
  })

  it('公告状态（已发布/草稿）、兑换码奖励（字符串 JSON/对象/null）、审计日志字段如实渲染', async () => {
    const wrapper = await mountContent({
      // 2026-10-21：与 service.AdminAnnouncementView 一致 ——
      // `published` 是**布尔**（此前 fixture 写的是 1/0，界面靠 num() 兜底，
      // 于是「已发布/草稿」其实是在比数字，不是比布尔）。
      announcements: [
        {
          id: 1,
          title: '维护公告',
          body: '今晚 02:00 维护',
          published: true,
          published_at: '2026-01-02T03:04:05Z',
          created_at: '2026-01-02T03:04:05Z',
        },
        {
          id: 2,
          title: '草稿公告',
          body: '还没发',
          published: false,
          published_at: null,
          created_at: '2026-01-02T03:04:05Z',
        },
      ],
      // 2026-10-21：reward 现在是**对象**（服务端 jsonb map），
      // 不再是 JSON 字符串。
      codes: [
        {
          id: 1,
          code: 'LYP-A',
          reward: { coin: 1000 },
          max_uses: 100,
          used_count: 3,
          expires_at: null,
          enabled: true,
        },
        {
          id: 2,
          code: 'LYP-B',
          reward: { gem: 50 },
          max_uses: 5,
          used_count: 0,
          expires_at: '2026-06-01T00:00:00Z',
          enabled: false,
        },
      ],
      // 第 121 轮：审计日志字段按**服务端真实形状**（AdminListAuditLogs：
      // username / action / target / detail），修前 UI 读的 admin_username /
      // target_type / target_id / reason 全都不存在，四列恒空白。
      logs: [
        {
          id: 1,
          admin_id: 1,
          username: 'admin',
          action: 'grant_currency',
          target: '9',
          ip: '203.0.113.7',
          detail: { currency: 'coin', amount: -300 },
          created_at: '2026-01-02T03:04:05Z',
        },
      ],
    })
    const text = wrapper.text()
    expect(text).toContain('已发布')
    expect(text).toContain('草稿')
    // 2026-10-21（P5-10）：公告正文与发布时间此前**不显示** ——
    // 服务端一直返回 `body` / `published_at`，运营却看不到自己发了什么。
    expect(text).toContain('今晚 02:00 维护')
    expect(text).toContain('还没发')
    expect(text).toContain('coin×1000')
    expect(text).toContain('gem×50')
    expect(text).toContain('3 / 100')
    expect(text).toContain('可用') // enabled=true
    expect(text).toContain('停用') // enabled=false
    expect(text).toContain('—') // 空时间
    // 审计日志：管理员 / 操作 / 对象 / IP 列按服务端字段渲染
    expect(text).toContain('admin')
    expect(text).toContain('203.0.113.7')
    // 第 56 轮：操作类型显示中文标签
    expect(text).toContain('发放货币')
    expect(text).not.toContain('grant_currency')
    // detail 是 JSON 对象，detailText 渲染成可读文本
    expect(text).toContain('coin')
    expect(text).toContain('-300')
    wrapper.unmount()
  })

  /**
   * 2026-10-21：原先这里还直测了 `str` / `num` 两个「什么都往里塞」的兜底。
   * 它们服务的其实是**服务端根本不会发的形状**（`published: 1`、
   * `reward: '{"coin":1000}'` 这种字符串化 jsonb）——
   * 兜底让界面「看起来有数据」，也让 fixture 与线上错开。
   *
   * 现在数据有类型，兜底删了，判据换成「真实字段算对了没有」。
   */
  it('fmtTime 的容错分支直测', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    expect(vm.fmtTime('')).toBe('—')
    // 第 124 轮：fmtTime 渲染成**查看者本地时区**（服务端下发 UTC）。
    // 判据与生产同一算法（Date + 本地分量），与机器时区无关。
    const iso = '2026-01-02T03:04:05Z'
    const d = new Date(iso)
    const p = (n: number) => String(n).padStart(2, '0')
    const localExpected = `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
    expect(vm.fmtTime(iso)).toBe(localExpected)
    // 非法输入退回纯展示，不崩
    expect(vm.fmtTime('not-a-time')).toContain('not-a-time')
    wrapper.unmount()
  })

  it('奖励格式解析：半角/全角冒号、多币种、空白项跳过；非法整体拒绝', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    expect(vm.parseReward('coin:10000')).toEqual({ coin: 10000 })
    expect(vm.parseReward('coin:100，gem:200')).toEqual({ coin: 100, gem: 200 })
    expect(vm.parseReward(' coin : 50 , energy:1 ')).toEqual({ coin: 50, energy: 1 })
    expect(vm.parseReward('coin:100, bad-part')).toBeNull() // 任一项非法整体拒绝
    expect(vm.parseReward('coin:abc')).toBeNull()
    expect(vm.parseReward('')).toBeNull()
    expect(vm.parseReward(',,')).toBeNull()
    wrapper.unmount()
  })

  it('rewardText 直接验证：对象与空值两态（服务端现在下发对象）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    expect(vm.rewardText({ coin: 5 })).toBe('coin×5')
    expect(vm.rewardText({ gem: 2 })).toBe('gem×2')
    expect(vm.rewardText(undefined)).toBe('')
    wrapper.unmount()
  })

  it('加载失败：按 tab 独立弹出错误消息（2026-10-31 新一轮第 22 轮）', async () => {
    fetchAnnouncements.mockRejectedValueOnce(new Error('公告服务挂了'))
    const wrapper = mount(ContentView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    expect(document.body.textContent).toContain('公告加载失败：公告服务挂了')
    wrapper.unmount()
  })
})

describe('ContentView 公告表单', () => {
  it('标题为空：拦截并提示，不提交', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    vm.annForm = { title: '  ', body: '正文', published: false }
    await vm.submitAnnouncement()
    expect(document.body.textContent).toContain('标题与正文都不能为空')
    expect(createAnnouncement).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('正文为空：同样拦截（|| 右侧分支）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    vm.annForm = { title: '标题', body: '', published: false }
    await vm.submitAnnouncement()
    expect(document.body.textContent).toContain('标题与正文都不能为空')
    expect(createAnnouncement).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('提交成功：创建后清空表单并重新拉取列表', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    createAnnouncement.mockResolvedValueOnce({ item: {} })
    vm.annForm = { title: '新版本公告', body: '内容', published: true }
    await vm.submitAnnouncement()
    await flushPromises()

    expect(createAnnouncement).toHaveBeenCalledWith({ title: '新版本公告', body: '内容', published: true })
    expect(vm.annForm).toEqual({ title: '', body: '', published: false })
    expect(document.body.textContent).toContain('公告已创建')
    expect(fetchAnnouncements).toHaveBeenCalledTimes(2) // 挂载 + 成功后刷新
    wrapper.unmount()
  })

  it('提交失败：弹出后端错误', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    createAnnouncement.mockRejectedValueOnce(new Error('敏感词拦截'))
    vm.annForm = { title: 'T', body: 'B', published: false }
    await vm.submitAnnouncement()
    await flushPromises()
    expect(document.body.textContent).toContain('敏感词拦截')
    wrapper.unmount()
  })
})

describe('ContentView 兑换码表单', () => {
  it('奖励格式非法：拦截并提示', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    vm.codeForm = { code: 'LYP-X', reward: 'coin-100', max_uses: 5, expires_at: '' }
    await vm.submitCode()
    expect(document.body.textContent).toContain('奖励格式错误，应为「coin:10000, gem:100」')
    expect(createRedeemCode).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('兑换码为空：奖励合法也拦截（先验奖励后验码的现有顺序）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    vm.codeForm = { code: '  ', reward: 'coin:100', max_uses: 5, expires_at: '' }
    await vm.submitCode()
    expect(document.body.textContent).toContain('兑换码不能为空')
    expect(createRedeemCode).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('提交成功（带过期时间）：code trim、reward 解析、表单重置、列表刷新', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    createRedeemCode.mockResolvedValueOnce({ item: {} })
    vm.codeForm = {
      code: ' LYP-X ',
      reward: 'coin:100,gem:10',
      max_uses: 5,
      expires_at: '2026-12-31T00:00:00Z',
    }
    await vm.submitCode()
    await flushPromises()

    expect(createRedeemCode).toHaveBeenCalledWith({
      code: 'LYP-X',
      reward: { coin: 100, gem: 10 },
      max_uses: 5,
      expires_at: '2026-12-31T00:00:00Z',
    })
    expect(vm.codeForm).toEqual({ code: '', reward: 'coin:10000', max_uses: 100, expires_at: '' })
    expect(document.body.textContent).toContain('兑换码已创建')
    expect(fetchRedeemCodes).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })

  it('提交成功（无过期时间）：expires_at 传 undefined 而不是空串', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    createRedeemCode.mockResolvedValueOnce({ item: {} })
    vm.codeForm = { code: 'LYP-Y', reward: 'coin:1', max_uses: 1, expires_at: '' }
    await vm.submitCode()
    await flushPromises()

    expect(createRedeemCode).toHaveBeenCalledWith(
      expect.objectContaining({ code: 'LYP-Y', expires_at: undefined }),
    )
    wrapper.unmount()
  })

  it('提交失败：弹出后端错误', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    createRedeemCode.mockRejectedValueOnce(new Error('兑换码已存在'))
    vm.codeForm = { code: 'LYP-Z', reward: 'coin:1', max_uses: 1, expires_at: '' }
    await vm.submitCode()
    await flushPromises()
    expect(document.body.textContent).toContain('兑换码已存在')
    wrapper.unmount()
  })
})

describe('ContentView 使用记录玩家跳转用户详情（第 51 轮）', () => {
  function usageFixture(overrides: Row = {}): Row {
    return {
      id: 1,
      code: 'LYP-A',
      user_id: 7,
      nickname: '兑换玩家',
      reward: { coin: 100 },
      created_at: '2026-01-01T00:00:00Z',
      ...overrides,
    }
  }

  it('点击使用记录玩家昵称：跳转 /admin/users 并携带 user_id', async () => {
    const wrapper = await mountContent()
    // ⚠️ mountContent 内部会重置 mock，必须先挂载再设置使用记录数据
    fetchAdminRedeemUsages.mockResolvedValue({ items: [usageFixture()], total: 1 })
    // 通过「使用记录」按钮打开对话框（会触发 loadRedeemUsages）
    const openBtn = wrapper.findAll('button').find((b) => b.text() === '使用记录')
    expect(openBtn, '找不到「使用记录」按钮').toBeTruthy()
    await openBtn!.trigger('click')
    await flushPromises()

    const link = wrapper.find('.el-dialog \.el-button.is-link')
    expect(link.exists(), '找不到使用记录玩家列链接').toBe(true)
    expect(link.text()).toBe('兑换玩家')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('7')
    wrapper.unmount()
  })

  it('无昵称的使用记录显示「—」，不渲染可点击链接', async () => {
    const wrapper = await mountContent()
    fetchAdminRedeemUsages.mockResolvedValue({ items: [usageFixture({ nickname: '' })], total: 1 })
    const openBtn = wrapper.findAll('button').find((b) => b.text() === '使用记录')
    expect(openBtn, '找不到「使用记录」按钮').toBeTruthy()
    await openBtn!.trigger('click')
    await flushPromises()

    expect(wrapper.find('.el-dialog \.el-button.is-link').exists()).toBe(false)
    expect(wrapper.text()).toContain('—')
    wrapper.unmount()
  })
})

describe('ContentView 公告玩家端预览（第 54 轮）', () => {
  it('填写标题/正文后点击预览：对话框展示标题与正文', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as { annForm: { title: string; body: string; published: boolean } }
    vm.annForm = { title: '周末双倍', body: '所有关卡金币翻倍', published: true }

    const btn = wrapper.findAll('button').find((b) => b.text() === '预览玩家端')
    expect(btn, '找不到「预览玩家端」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).toContain('玩家端预览')
    expect(wrapper.text()).toContain('周末双倍')
    expect(wrapper.text()).toContain('所有关卡金币翻倍')
    wrapper.unmount()
  })

  it('标题或正文为空时点击预览：提示错误，不打开对话框', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as { annForm: { title: string; body: string; published: boolean } }
    vm.annForm = { title: '', body: '只有正文', published: false }

    const btn = wrapper.findAll('button').find((b) => b.text() === '预览玩家端')
    await btn!.trigger('click')
    await flushPromises()

    expect(document.body.textContent).toContain('标题与正文都不能为空')
    expect(wrapper.text()).not.toContain('玩家端预览')
    wrapper.unmount()
  })

  it('行级预览（第 69 轮）：点击公告行的「预览」直接打开玩家端预览', async () => {
    const wrapper = await mountContent({
      announcements: [
        { id: 1, title: '版本更新', body: '修复若干问题', published: true, published_at: '2026-01-01T00:00:00Z', created_at: '2026-01-01T00:00:00Z' },
      ],
    })
    const btn = wrapper.findAll('button').find((b) => b.text() === '预览')
    expect(btn, '找不到公告行「预览」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).toContain('玩家端预览')
    expect(wrapper.text()).toContain('版本更新')
    expect(wrapper.text()).toContain('修复若干问题')
    wrapper.unmount()
  })

  it('发布时间显示服务端真实 published_at，而非打开预览的此刻（第 55 轮）', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2030-06-15T10:00:00Z'))
    try {
      const realPublishedAt = '2026-01-01T00:00:00Z'
      const wrapper = await mountContent({
        announcements: [
          { id: 1, title: '时间校对', body: '看发布时间', published: true, published_at: realPublishedAt, created_at: realPublishedAt },
        ],
      })
      const btn = wrapper.findAll('button').find((b) => b.text() === '预览')
      expect(btn, '找不到公告行「预览」按钮').toBeTruthy()
      await btn!.trigger('click')
      await flushPromises()

      // 玩家端真实看到的是 published_at 格式化后的时间
      expect(wrapper.text()).toContain(fmtTime(realPublishedAt))
      // 绝不能是「打开预览这一刻」（2030-06-15）——旧实现 new Date().toLocaleString() 会命中
      expect(wrapper.text()).not.toContain('2030')
      wrapper.unmount()
    } finally {
      vi.useRealTimers()
    }
  })

  it('新建公告未发布前的预览不伪造发布时间（第 55 轮）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as { annForm: { title: string; body: string; published: boolean } }
    vm.annForm = { title: '新公告', body: '正文', published: true }

    const btn = wrapper.findAll('button').find((b) => b.text() === '预览玩家端')
    await btn!.trigger('click')
    await flushPromises()

    // 还没有真实 published_at 时应如实说明，而不是编一个当前时间骗运营
    expect(wrapper.text()).toContain('发布后生成')
    wrapper.unmount()
  })
})

describe('ContentView 审计日志操作中文标签（第 56 轮）', () => {
  async function mountWithLogs(logs: Row[]) {
    const wrapper = await mountContent({ logs })
    // 切到审计日志 tab
    await wrapper.findAll('.el-tabs__item').find((t) => t.text() === '审计日志')!.trigger('click')
    await flushPromises()
    return wrapper
  }

  it('已知 action 显示中文标签', async () => {
    const wrapper = await mountWithLogs([
      { id: 1, username: 'admin', action: 'ban_user', target: '9', detail: { reason: '刷分' }, created_at: '2026-01-01T00:00:00Z' },
    ])
    expect(wrapper.text()).toContain('封禁用户')
    expect(wrapper.text()).not.toContain('ban_user')
    wrapper.unmount()
  })

  it('未知 action 回退原值（fail-loud：不吞掉新动作）', async () => {
    const wrapper = await mountWithLogs([
      { id: 2, username: 'admin', action: 'brand_new_action', target: '1', detail: null, created_at: '2026-01-01T00:00:00Z' },
    ])
    expect(wrapper.text()).toContain('brand_new_action')
    wrapper.unmount()
  })
})

describe('ContentView 审计对象点击跳转用户详情（第 68 轮）', () => {
  async function mountWithLogs(logs: Row[]) {
    const wrapper = await mountContent({ logs })
    await wrapper.findAll('.el-tabs__item').find((t) => t.text() === '审计日志')!.trigger('click')
    await flushPromises()
    return wrapper
  }

  it('用户操作（ban_user）的 target 可点击：跳转 /admin/users 并携带 user_id', async () => {
    const wrapper = await mountWithLogs([
      { id: 1, username: 'admin', action: 'ban_user', target: '9', detail: { reason: '刷分' }, created_at: '2026-01-01T00:00:00Z' },
    ])
    const link = wrapper.find('.el-table \.el-button.is-link')
    expect(link.exists(), '找不到审计对象链接').toBe(true)
    expect(link.text()).toBe('9')

    await link.trigger('click')
    await flushPromises()

    expect(lastRouter?.currentRoute.value.path).toBe('/admin/users')
    expect(lastRouter?.currentRoute.value.query.user_id).toBe('9')
    wrapper.unmount()
  })

  it('非用户操作（update_announcement）的 target 不可点击', async () => {
    const wrapper = await mountWithLogs([
      { id: 2, username: 'admin', action: 'update_announcement', target: '5', detail: null, created_at: '2026-01-01T00:00:00Z' },
    ])
    expect(wrapper.find('.el-table \.el-button.is-link').exists()).toBe(false)
    expect(wrapper.text()).toContain('5')
    wrapper.unmount()
  })
})

describe('ContentView 兑换码批量生成（第 57 轮）', () => {
  it('点击批量生成：按当前奖励/次数调用接口并刷新列表', async () => {
    createRedeemCodesBatch.mockResolvedValue({
      items: [
        { id: 1, code: 'ABCDEFGHJKLM', reward: { coin: 100 }, max_uses: 3, expires_at: null, enabled: true },
        { id: 2, code: 'NPQRSTUVWXYZ', reward: { coin: 100 }, max_uses: 3, expires_at: null, enabled: true },
      ],
    })
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as {
      codeForm: { code: string; reward: string; max_uses: number; expires_at: string }
      batchCount: number
    }
    vm.codeForm = { code: '', reward: 'coin:100', max_uses: 3, expires_at: '' }
    vm.batchCount = 2

    const btn = wrapper.findAll('button').find((b) => b.text() === '批量生成')
    expect(btn, '找不到「批量生成」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(createRedeemCodesBatch).toHaveBeenCalledWith({
      count: 2,
      reward: { coin: 100 },
      max_uses: 3,
      expires_at: undefined,
    })
    expect(document.body.textContent).toContain('已批量生成 2 个兑换码')
    wrapper.unmount()
  })

  it('奖励格式错误时批量生成不调用接口', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as { codeForm: { reward: string } }
    vm.codeForm.reward = '金币 100'

    const btn = wrapper.findAll('button').find((b) => b.text() === '批量生成')
    await btn!.trigger('click')
    await flushPromises()

    expect(createRedeemCodesBatch).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('奖励格式错误')
    wrapper.unmount()
  })
})

describe('ContentView 批量生成码展示与复制（第 72 轮）', () => {
  it('批量生成后弹出码列表，展示每个码', async () => {
    createRedeemCodesBatch.mockResolvedValue({
      items: [
        { id: 1, code: 'ABCDEFGHJKLM', reward: { coin: 100 }, max_uses: 3, expires_at: null, enabled: true },
        { id: 2, code: 'NPQRSTUVWXYZ', reward: { coin: 100 }, max_uses: 3, expires_at: null, enabled: true },
      ],
    })
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as {
      codeForm: { code: string; reward: string; max_uses: number; expires_at: string }
      batchCount: number
    }
    vm.codeForm = { code: '', reward: 'coin:100', max_uses: 3, expires_at: '' }
    vm.batchCount = 2

    await wrapper.findAll('button').find((b) => b.text() === '批量生成')!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).toContain('批量生成的兑换码')
    expect(wrapper.text()).toContain('ABCDEFGHJKLM')
    expect(wrapper.text()).toContain('NPQRSTUVWXYZ')
    wrapper.unmount()
  })

  it('点击「复制」调用剪贴板写入该码', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    createRedeemCodesBatch.mockResolvedValue({
      items: [
        { id: 1, code: 'ABCDEFGHJKLM', reward: { coin: 100 }, max_uses: 3, expires_at: null, enabled: true },
      ],
    })
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as {
      codeForm: { code: string; reward: string; max_uses: number; expires_at: string }
      batchCount: number
    }
    vm.codeForm = { code: '', reward: 'coin:100', max_uses: 3, expires_at: '' }
    vm.batchCount = 1

    await wrapper.findAll('button').find((b) => b.text() === '批量生成')!.trigger('click')
    await flushPromises()

    const copyBtn = wrapper.findAll('button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到「复制」按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('ABCDEFGHJKLM')
    expect(document.body.textContent).toContain('已复制 ABCDEFGHJKLM')
    wrapper.unmount()
  })
})

describe('ContentView 兑换码行级复制（第 76 轮）', () => {
  it('点击列表行的「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountContent({
      codes: [
        { id: 1, code: 'LYP-ROW-001', reward: { coin: 100 }, max_uses: 3, used_count: 0, expires_at: null, enabled: true },
      ],
    })
    const copyBtn = wrapper.findAll('button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到行级「复制」按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('LYP-ROW-001')
    expect(document.body.textContent).toContain('已复制 LYP-ROW-001')
    wrapper.unmount()
  })
})

describe('ContentView 公告发布/撤回快捷切换（第 84 轮）', () => {
  function annRow(over: Row = {}): Row {
    return {
      id: 1,
      title: '版本更新',
      body: '修复若干问题',
      published: true,
      published_at: '2026-01-01T00:00:00Z',
      created_at: '2026-01-01T00:00:00Z',
      ...over,
    }
  }

  it('已发布公告点「撤回」：updateAnnouncement(published=false) 并提示', async () => {
    updateAnnouncement.mockResolvedValue({ id: 1, updated: ['published'] })
    const wrapper = await mountContent({ announcements: [annRow()] })

    const btn = wrapper.findAll('button').find((b) => b.text() === '撤回')
    expect(btn, '找不到「撤回」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(updateAnnouncement).toHaveBeenCalledWith(1, {
      title: '版本更新',
      body: '修复若干问题',
      published: false,
    })
    expect(document.body.textContent).toContain('公告已撤回')
    wrapper.unmount()
  })

  it('草稿点「发布」：updateAnnouncement(published=true) 并提示', async () => {
    updateAnnouncement.mockResolvedValue({ id: 2, updated: ['published'] })
    const wrapper = await mountContent({ announcements: [annRow({ id: 2, published: false })] })

    const btn = wrapper.findAll('button').find((b) => b.text() === '发布')
    expect(btn, '找不到「发布」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(updateAnnouncement).toHaveBeenCalledWith(2, {
      title: '版本更新',
      body: '修复若干问题',
      published: true,
    })
    expect(document.body.textContent).toContain('公告已发布')
    wrapper.unmount()
  })

  it('切换失败：提示错误', async () => {
    updateAnnouncement.mockRejectedValueOnce(new Error('公告不存在'))
    const wrapper = await mountContent({ announcements: [annRow()] })

    const btn = wrapper.findAll('button').find((b) => b.text() === '撤回')
    await btn!.trigger('click')
    await flushPromises()

    expect(document.body.textContent).toContain('发布状态切换失败：公告不存在')
    wrapper.unmount()
  })
})

describe('ContentView 只读账号写守卫（t32）', () => {
  const annRow: Row = {
    id: 1,
    title: '版本更新',
    body: '修复若干问题',
    published: true,
    published_at: '2026-01-01T00:00:00Z',
    created_at: '2026-01-01T00:00:00Z',
  }
  const codeRow: Row = {
    id: 1,
    code: 'LYP-RO-001',
    reward: { coin: 100 },
    max_uses: 3,
    used_count: 0,
    expires_at: null,
    enabled: true,
  }

  it('公告与兑换码的写入口全部隐藏或禁用，只读阅读入口保留', async () => {
    const wrapper = await mountContent({ announcements: [annRow], codes: [codeRow] }, { readonly: true })

    const texts = wrapper.findAll('button').map((b) => b.text())
    // 写入口：发布切换、编辑、删除、兑换码编辑/启停。
    for (const t of ['撤回', '发布', '编辑', '删除', '停用', '启用']) {
      expect(texts, `只读账号不得看到写按钮「${t}」`).not.toContain(t)
    }
    // 阅读入口保留：复制正文/预览/复制码。
    expect(texts).toContain('复制正文')
    expect(texts).toContain('预览')
    expect(texts).toContain('复制')

    // 表单提交按钮仍在（可见）但必须禁用。
    for (const t of ['创建', '生成', '批量生成']) {
      const btn = wrapper.findAll('button').find((b) => b.text() === t)
      expect(btn, `找不到「${t}」按钮`).toBeTruthy()
      expect(btn!.attributes('disabled'), `「${t}」必须禁用`).toBeDefined()
    }
    wrapper.unmount()
  })

  it('只读账号即使直接调用写方法也不发请求', async () => {
    const wrapper = await mountContent({ announcements: [annRow], codes: [codeRow] }, { readonly: true })
    const vm = wrapper.vm as unknown as Vm
    vm.annForm = { title: '新公告', body: '正文', published: true }
    vm.codeForm = { code: 'LYP-RO-002', reward: 'coin:100', max_uses: 1, expires_at: '' }
    await vm.submitAnnouncement()
    await vm.submitCode()
    await flushPromises()

    expect(createAnnouncement).not.toHaveBeenCalled()
    expect(createRedeemCode).not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('ContentView 使用记录复制码（第 94 轮）', () => {
  it('点击使用记录行的「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountContent()
    fetchAdminRedeemUsages.mockResolvedValue({
      items: [
        { id: 1, code: 'LYP-USED-001', user_id: 7, nickname: '玩家甲', reward: { coin: 100 }, created_at: '2026-01-01T00:00:00Z' },
      ],
      total: 1,
    })
    const openBtn = wrapper.findAll('button').find((b) => b.text() === '使用记录')
    expect(openBtn, '找不到「使用记录」按钮').toBeTruthy()
    await openBtn!.trigger('click')
    await flushPromises()

    const copyBtn = wrapper.findAll('.el-dialog button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到使用记录复制按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('LYP-USED-001')
    expect(document.body.textContent).toContain('已复制 LYP-USED-001')
    wrapper.unmount()
  })
})

describe('ContentView 审计日志复制对象（第 95 轮）', () => {
  it('点击审计行「复制」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountContent({
      logs: [
        { id: 1, username: 'admin', action: 'update_announcement', target: '5', detail: null, created_at: '2026-01-01T00:00:00Z' },
      ],
    })
    await wrapper.findAll('.el-tabs__item').find((t) => t.text() === '审计日志')!.trigger('click')
    await flushPromises()

    const copyBtn = wrapper.findAll('.el-table button').find((b) => b.text() === '复制')
    expect(copyBtn, '找不到审计对象复制按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('5')
    expect(document.body.textContent).toContain('已复制 5')
    wrapper.unmount()
  })
})

describe('ContentView 审计详情抽屉（R98）', () => {
  async function mountWithLogs(logs: Row[]) {
    const wrapper = await mountContent({ logs })
    await wrapper.findAll('.el-tabs__item').find((t) => t.text() === '审计日志')!.trigger('click')
    await flushPromises()
    return wrapper
  }

  // 与服务端真实 shape 一致（实测 detail=260 字符；before 在前、patch 在后）
  const heavyDetail = {
    before: {
      name: '边境哨站 · 1',
      star_targets: [11941, 16916, 19503],
      terrain_config: [{ x: 881, y: 771, kind: 'oil_drum', param: 9 }],
    },
    patch: {
      name: '边境哨站 · 1-改',
      star_targets: [11942, 16917, 19504],
      terrain_config: [{ x: 882, y: 772, kind: 'oil_drum', param: 9 }],
    },
  }

  it('列表预览切掉新值，完整 before/after 只在「展开」抽屉可见', async () => {
    const wrapper = await mountWithLogs([
      {
        id: 3,
        username: 'admin',
        action: 'update_level',
        target: '1',
        detail: heavyDetail,
        created_at: '2026-01-01T00:00:00Z',
      },
    ])
    // 表格里只有 80 字符预览：新名称与新星目标都看不到（这正是缺陷证据）
    const tableText = wrapper.find('.el-table').text()
    expect(tableText).not.toContain('1-改')
    expect(tableText).not.toContain('11942')

    const expand = wrapper.findAll('.el-table button').find((b) => b.text() === '展开')
    expect(expand, '找不到「展开」按钮').toBeTruthy()
    await expand!.trigger('click')
    await flushPromises()

    const drawer = wrapper.find('.el-drawer')
    expect(drawer.exists(), '翻不开审计详情抽屉').toBe(true)
    expect(drawer.text()).toContain('审计详情')
    const full = drawer.find('.audit-detail-full').text()
    expect(full).toContain('"before"')
    expect(full).toContain('"patch"')
    expect(full).toContain('1-改')
    expect(full).toContain('11942')
    expect(full).not.toContain('…')
    wrapper.unmount()
  })

  it('detail 为 null 的行没有「展开」按钮（不打开空抽屉）', async () => {
    const wrapper = await mountWithLogs([
      {
        id: 4,
        username: 'admin',
        action: 'update_announcement',
        target: '5',
        detail: null,
        created_at: '2026-01-01T00:00:00Z',
      },
    ])
    const expand = wrapper.findAll('.el-table button').filter((b) => b.text() === '展开')
    expect(expand.length).toBe(0)
    wrapper.unmount()
  })

  it('点击「复制完整详情」：写入完整 JSON 而不是预览', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountWithLogs([
      {
        id: 5,
        username: 'admin',
        action: 'update_level',
        target: '1',
        detail: heavyDetail,
        created_at: '2026-01-01T00:00:00Z',
      },
    ])
    await wrapper.findAll('.el-table button').find((b) => b.text() === '展开')!.trigger('click')
    await flushPromises()

    const copyBtn = wrapper.findAll('.el-drawer button').find((b) => b.text() === '复制完整详情')
    expect(copyBtn, '找不到「复制完整详情」按钮').toBeTruthy()
    await copyBtn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith(expect.stringContaining('"patch"'))
    expect(document.body.textContent).toContain('审计详情已复制')
    wrapper.unmount()
  })
})

describe('ContentView 公告复制正文（第 98 轮）', () => {
  it('点击公告行「复制正文」：写入剪贴板并提示', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })

    const wrapper = await mountContent({
      announcements: [
        { id: 1, title: '版本更新', body: '修复若干问题，周末双倍掉落。', published: true, published_at: '2026-01-01T00:00:00Z', created_at: '2026-01-01T00:00:00Z' },
      ],
    })
    const btn = wrapper.findAll('button').find((b) => b.text() === '复制正文')
    expect(btn, '找不到「复制正文」按钮').toBeTruthy()
    await btn!.trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith('修复若干问题，周末双倍掉落。')
    expect(document.body.textContent).toContain('公告正文已复制')
    wrapper.unmount()
  })
})
describe('ContentView CSV 导出条数真值（第 58 轮）', () => {
  const csv = '\uFEFFid,title\n1,公告一\n2,公告二\n3,公告三\n'

  type ExportVm = {
    onExportAnnouncements: () => Promise<void>
    onExportRedeemCodes: () => Promise<void>
    onExportAuditLogs: () => Promise<void>
  }

  it('公告：当前页 1 条但导出全量 3 行 → 提示 3 条', async () => {
    exportAnnouncementsCsv.mockResolvedValue(new Blob([csv]))
    const wrapper = await mountContent({ announcements: [{ id: 1, title: '公告一', body: '正文', published: true }] })
    await (wrapper.vm as unknown as ExportVm).onExportAnnouncements()
    await flushPromises()
    expect(document.body.textContent).toContain('已导出 3 条公告')
    wrapper.unmount()
  })

  it('兑换码：当前页 1 条但导出全量 3 行 → 提示 3 条', async () => {
    exportRedeemCodesCsv.mockResolvedValue(new Blob([csv]))
    const wrapper = await mountContent({ codes: [{ id: 1, code: 'ABCDEFGHJKLM' }] })
    await (wrapper.vm as unknown as ExportVm).onExportRedeemCodes()
    await flushPromises()
    expect(document.body.textContent).toContain('已导出 3 条兑换码')
    wrapper.unmount()
  })

  it('审计日志：当前页 1 条但导出全量 3 行 → 提示 3 条', async () => {
    exportAuditLogsCsv.mockResolvedValue(new Blob([csv]))
    const wrapper = await mountContent({ logs: [{ id: 1, action: 'ban_user' }] })
    await (wrapper.vm as unknown as ExportVm).onExportAuditLogs()
    await flushPromises()
    expect(document.body.textContent).toContain('已导出 3 条审计日志')
    wrapper.unmount()
  })
})
describe('ContentView 公告筛选竞态（第 59 轮）', () => {
  function deferred() {
    let resolve!: (v: { items: Row[] }) => void
    const promise = new Promise<{ items: Row[] }>((r) => { resolve = r })
    return { promise, resolve }
  }

  it('旧筛选慢响应后到，不得覆盖新筛选的公告列表', async () => {
    const oldResp = deferred()
    const newResp = deferred()
    fetchAnnouncements.mockReset()
    fetchAnnouncements
      .mockImplementationOnce(() => Promise.resolve({ items: [] }))
      .mockImplementationOnce(() => oldResp.promise)
      .mockImplementationOnce(() => newResp.promise)
    fetchRedeemCodes.mockResolvedValue({ items: [] })
    fetchAuditLogs.mockResolvedValue({ items: [] })
    fetchAdminRedeemUsages.mockResolvedValue({ items: [], total: 0 })

    const router = await makeRouter()
    const wrapper = mount(ContentView, { global: { plugins: [ElementPlus, router] } })
    await flushPromises()

    const vm = wrapper.vm as unknown as { loadAnnouncements: () => Promise<void> }
    const pOld = vm.loadAnnouncements()
    const pNew = vm.loadAnnouncements()

    // 新筛选响应先到，旧筛选响应后到
    newResp.resolve({ items: [{ id: 99, title: '新筛选结果', body: '新正文', published: true }] })
    await pNew
    await flushPromises()
    oldResp.resolve({ items: [{ id: 1, title: '旧筛选结果', body: '旧正文', published: true }] })
    await pOld
    await flushPromises()

    expect(wrapper.text()).toContain('新筛选结果')
    expect(wrapper.text()).not.toContain('旧筛选结果')
    wrapper.unmount()
  })
})

describe('ContentView 审计日志筛选/分页/错误（t23）', () => {
  type AuditVm = {
    logAction: string
    logUsername: string
    logIP: string
    logTarget: string
    logDateRange: [string, string] | null
    logPage: number
    loadLogs: () => Promise<void>
    applyLogFilter: () => void
  }

  it('筛选条件（action/username/ip/target/日期）原样带给接口，并回到第一页', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as AuditVm
    fetchAuditLogs.mockClear()
    vm.logPage = 3
    vm.logAction = 'update_redeem'
    vm.logUsername = 'ops'
    vm.logIP = '10.0.0.1'
    vm.logTarget = 'user#12'
    vm.logDateRange = ['2026-01-01', '2026-01-31']
    vm.applyLogFilter()
    await flushPromises()

    expect(vm.logPage).toBe(1)
    expect(fetchAuditLogs).toHaveBeenCalledWith(50, 0, {
      action: 'update_redeem',
      username: 'ops',
      ip: '10.0.0.1',
      target: 'user#12',
      date_from: '2026-01-01',
      date_to: '2026-01-31',
    })
    wrapper.unmount()
  })

  it('导出带上与列表相同的 ip 过滤参数', async () => {
    exportAuditLogsCsv.mockResolvedValue(new Blob(['\uFEFFid\n1\n']))
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as AuditVm & { onExportAuditLogs: () => Promise<void> }
    vm.logIP = '10.0.0.1'
    vm.logUsername = 'ops'
    vm.logTarget = 'user#12'
    await vm.onExportAuditLogs()
    await flushPromises()

    expect(exportAuditLogsCsv).toHaveBeenCalledWith({
      action: undefined,
      username: 'ops',
      ip: '10.0.0.1',
      target: 'user#12',
      date_from: undefined,
      date_to: undefined,
    })
    wrapper.unmount()
  })

  it('翻页按 PAGE_SIZE 换算 offset', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as AuditVm
    fetchAuditLogs.mockClear()
    vm.logPage = 2
    await vm.loadLogs()

    expect(fetchAuditLogs).toHaveBeenCalledWith(50, 50, expect.any(Object))
    wrapper.unmount()
  })

  it('加载失败：提示审计日志错误，不抛出未处理拒绝', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as AuditVm
    fetchAuditLogs.mockRejectedValueOnce(new Error('审计服务挂了'))
    await vm.loadLogs()
    await flushPromises()

    expect(document.body.textContent).toContain('审计日志加载失败：审计服务挂了')
    wrapper.unmount()
  })
})
describe('ContentView 导出与列表筛选同口径（第 62 轮）', () => {
  const csv = '\uFEFFid,name\n1,one\n'

  type ExportVm = {
    annPublished: boolean | undefined
    annDateRange: [string, string] | null
    codeKeyword: string
    codeEnabled: boolean | undefined
    codeExpired: boolean | undefined
    onExportAnnouncements: () => Promise<void>
    onExportRedeemCodes: () => Promise<void>
  }

  it('公告：筛选发布状态与日期后导出须把同口径参数传给服务端（当前无参=导出全量）', async () => {
    exportAnnouncementsCsv.mockResolvedValue(new Blob([csv]))
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as ExportVm
    vm.annPublished = true
    vm.annDateRange = ['2026-01-01', '2026-01-31']
    await flushPromises()
    await vm.onExportAnnouncements()
    await flushPromises()
    expect(exportAnnouncementsCsv).toHaveBeenCalledWith({
      published: true,
      date_from: '2026-01-01',
      date_to: '2026-01-31',
    })
    wrapper.unmount()
  })

  it('兑换码：筛选后导出须把 keyword/enabled/expired 传给服务端（当前无参=导出全量）', async () => {
    exportRedeemCodesCsv.mockResolvedValue(new Blob([csv]))
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as ExportVm
    vm.codeKeyword = 'LYP'
    vm.codeEnabled = true
    vm.codeExpired = false
    await flushPromises()
    await vm.onExportRedeemCodes()
    await flushPromises()
    expect(exportRedeemCodesCsv).toHaveBeenCalledWith({
      keyword: 'LYP',
      enabled: true,
      expired: false,
    })
    wrapper.unmount()
  })
})
describe('ContentView 创建提交防重（第 63 轮）', () => {
  function deferred() {
    let resolve!: (v: { item: Row }) => void
    const promise = new Promise<{ item: Row }>((r) => { resolve = r })
    return { promise, resolve }
  }

  it('公告：首次创建请求未返回时重复提交不得再次调用创建接口', async () => {
    const d = deferred()
    createAnnouncement.mockReset()
    createAnnouncement.mockImplementation(() => d.promise)
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as {
      annForm: { title: string; body: string; published: boolean }
      submitAnnouncement: () => Promise<void>
    }
    vm.annForm = { title: '重复提交公告', body: '正文', published: true }

    const p1 = vm.submitAnnouncement()
    const p2 = vm.submitAnnouncement()
    d.resolve({ item: { id: 1 } })
    await Promise.all([p1, p2])
    await flushPromises()

    expect(createAnnouncement, '双击「创建」只应发出一次创建请求').toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })

  it('兑换码：首次创建请求未返回时重复提交不得再次调用创建接口', async () => {
    const d = deferred()
    createRedeemCode.mockReset()
    createRedeemCode.mockImplementation(() => d.promise)
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as {
      codeForm: { code: string; reward: string; max_uses: number; expires_at: string }
      submitCode: () => Promise<void>
    }
    vm.codeForm = { code: 'DUP-CODE', reward: 'coin:100', max_uses: 100, expires_at: '' }

    const p1 = vm.submitCode()
    const p2 = vm.submitCode()
    d.resolve({ item: { id: 1 } })
    await Promise.all([p1, p2])
    await flushPromises()

    expect(createRedeemCode, '双击「创建」只应发出一次创建请求').toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })
})

describe('ContentView 编辑中预览他条公告不得污染编辑表单（第 70 轮）', () => {
  const annA: Row = { id: 1, title: '公告A', body: '正文A', published: false, published_at: '2026-01-01T00:00:00Z', created_at: '2026-01-01T00:00:00Z' }
  const annB: Row = { id: 2, title: '公告B', body: '正文B', published: false, published_at: '2026-01-02T00:00:00Z', created_at: '2026-01-02T00:00:00Z' }

  it('编辑 A 时行级预览 B，随后提交应更新 A 而非把 B 的内容写回 A', async () => {
    updateAnnouncement.mockReset().mockResolvedValue({ id: 1, updated: ['title', 'body'] })
    const wrapper = await mountContent({ announcements: [annA, annB] })
    const vm = wrapper.vm as unknown as {
      annForm: { title: string; body: string; published: boolean }
      editingAnnId: number | null
      startEditAnn: (a: Row) => void
      previewAnnouncement: (a: Row) => void
      submitAnnouncement: () => Promise<void>
    }

    // 运营正在编辑公告 A
    vm.startEditAnn(annA)
    await flushPromises()
    expect(vm.editingAnnId).toBe(1)
    expect(vm.annForm).toEqual({ title: '公告A', body: '正文A', published: false })

    // 点列表里公告 B 的「预览」——只读预览不应改写正在编辑的表单
    vm.previewAnnouncement(annB)
    await flushPromises()
    expect(wrapper.text()).toContain('公告B') // 预览对话框确实展示 B

    // 关闭预览后提交更新
    await vm.submitAnnouncement()
    await flushPromises()

    // 关键：更新目标仍是 A(id=1)，内容也必须是 A 自己的，绝不能被 B 覆盖
    expect(updateAnnouncement).toHaveBeenCalledWith(1, { title: '公告A', body: '正文A', published: false })
    wrapper.unmount()
  })
})

describe('ContentView 兑换码批量生成防重（R272）', () => {
  it('批量生成：首次请求未返回时重复调用不得再次调用批量接口', async () => {
    let resolve!: (v: { items: Row[] }) => void
    const promise = new Promise<{ items: Row[] }>((r) => { resolve = r })
    createRedeemCodesBatch.mockReset()
    createRedeemCodesBatch.mockImplementation(() => promise)
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as {
      codeForm: { code: string; reward: string; max_uses: number; expires_at: string }
      batchCount: number
      submitCodeBatch: () => Promise<void>
    }
    vm.codeForm = { code: '', reward: 'coin:100', max_uses: 3, expires_at: '' }
    vm.batchCount = 2

    const p1 = vm.submitCodeBatch()
    const p2 = vm.submitCodeBatch()
    resolve({ items: [{ id: 1, code: 'AAAAAAAAAAAA', reward: { coin: 100 }, max_uses: 3, expires_at: null, enabled: true }] })
    await Promise.all([p1, p2])
    await flushPromises()

    expect(createRedeemCodesBatch, '双击「批量生成」只应发出一次请求').toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })
})

describe('ContentView 兑换码启停后筛选结果与计数同步', () => {
  function codeRow(over: Row = {}): Row {
    return {
      id: 88,
      code: 'LYP-OFF-001',
      reward: { coin: 100 },
      max_uses: 100,
      used_count: 0,
      expires_at: null,
      enabled: true,
      created_at: '2026-01-01T00:00:00Z',
      ...over,
    }
  }

  it('在「启用状态=启用」筛选下停用最后一条可用码：应按当前筛选重拉列表，行与计数同步移除', async () => {
    box.confirm.mockResolvedValueOnce(undefined)
    setRedeemCodeEnabled.mockResolvedValueOnce({ item: codeRow({ enabled: false }) })
    const wrapper = await mountContent({ codes: [codeRow()] })
    const vm = wrapper.vm as unknown as {
      codeEnabled: boolean | undefined
      applyCodeFilter: () => void
    }

    await wrapper.findAll('.el-tabs__item').find((t) => t.text() === '兑换码')!.trigger('click')
    await flushPromises()
    vm.codeEnabled = true
    vm.applyCodeFilter()
    await flushPromises()
    expect(fetchRedeemCodes).toHaveBeenLastCalledWith(50, 0, {
      keyword: undefined,
      enabled: true,
      expired: undefined,
    })
    expect(wrapper.text()).toContain('LYP-OFF-001')
    const callsBeforeToggle = fetchRedeemCodes.mock.calls.length

    // 服务端停用成功后的筛选结果：已没有「启用」状态的码
    fetchRedeemCodes.mockResolvedValueOnce({ items: [], total: 0 })
    const disableBtn = wrapper.findAll('button').find((b) => b.text() === '停用')
    expect(disableBtn, '启用中的兑换码应提供「停用」按钮').toBeTruthy()
    await disableBtn!.trigger('click')
    await flushPromises()

    expect(box.confirm).toHaveBeenCalledTimes(1)
    expect(setRedeemCodeEnabled).toHaveBeenCalledWith(88, false)
    expect(
      fetchRedeemCodes.mock.calls.length,
      '停用成功后必须按当前筛选重新拉取兑换码列表',
    ).toBe(callsBeforeToggle + 1)
    expect(fetchRedeemCodes).toHaveBeenLastCalledWith(50, 0, {
      keyword: undefined,
      enabled: true,
      expired: undefined,
    })
    expect(wrapper.text(), '已停用的码不应继续留在「启用」筛选结果里').not.toContain('LYP-OFF-001')
    const codeKpi = wrapper.findAll('.kpi-main').find((c) => c.text().includes('兑换码'))
    expect(codeKpi?.find('.kpi-value').text(), '兑换码 KPI 计数应随重拉结果更新').toBe('0')
    wrapper.unmount()
  })
})

describe('ContentView 公告末页删除后回退（分页残留）', () => {
  const annRow: Row = {
    id: 51,
    title: '末页公告',
    body: '正文',
    published: false,
    published_at: null,
    created_at: '2026-01-01T00:00:00Z',
  }

  it('删除当前页最后一条公告：回到上一页并以 offset=0 重拉，不停在已不存在的空页', async () => {
    box.confirm.mockResolvedValueOnce(undefined)
    deleteAnnouncement.mockResolvedValueOnce({ id: 51 })
    const wrapper = await mountContent({ announcements: [annRow] })
    const vm = wrapper.vm as unknown as {
      annPage: number
      onDeleteAnn: (a: Row) => Promise<void>
    }
    // 运营在第 2 页：共 51 条、每页 50 条 → 第 2 页只有这 1 条。
    vm.annPage = 2
    // 删除后服务端只剩第 1 页的 50 条。
    fetchAnnouncements.mockResolvedValue({ items: [], total: 50 })

    await vm.onDeleteAnn(annRow)
    await flushPromises()

    expect(vm.annPage, '删掉末页最后一条后必须回退一页，否则停在已不存在的空页').toBe(1)
    expect(fetchAnnouncements, '重拉必须用第 1 页的 offset').toHaveBeenLastCalledWith(
      50,
      0,
      expect.any(Object),
    )
    wrapper.unmount()
  })
})

describe('ContentView 启停/撤回后分页回落（筛选结果变小时）', () => {
  const annRow: Row = {
    id: 51,
    title: '末页公告',
    body: '正文',
    published: true,
    published_at: '2026-01-01T00:00:00Z',
    created_at: '2026-01-01T00:00:00Z',
  }
  const codeRow: Row = {
    id: 88,
    code: 'LYP-LAST-001',
    reward: { coin: 100 },
    max_uses: 100,
    used_count: 0,
    expires_at: null,
    enabled: true,
    created_at: '2026-01-01T00:00:00Z',
  }

  it('「已发布」筛选下撤回末页最后一条公告：回到上一页并以 offset=0 重拉', async () => {
    updateAnnouncement.mockResolvedValueOnce({ id: 51, updated: ['published'] })
    const wrapper = await mountContent({ announcements: [annRow] })
    const vm = wrapper.vm as unknown as {
      annPublished: boolean | undefined
      annPage: number
      onToggleAnnPublished: (a: Row) => Promise<void>
    }
    vm.annPublished = true
    vm.annPage = 2
    // 撤回后「已发布」结果只剩第 1 页的 50 条
    fetchAnnouncements.mockResolvedValue({ items: [], total: 50 })

    await vm.onToggleAnnPublished(annRow)
    await flushPromises()

    expect(vm.annPage, '撤回末页最后一条后必须回退一页，否则停在已不存在的空页').toBe(1)
    expect(fetchAnnouncements).toHaveBeenLastCalledWith(50, 0, expect.any(Object))
    wrapper.unmount()
  })

  it('「启用状态=启用」筛选下停用末页最后一条兑换码：回到上一页并以 offset=0 重拉', async () => {
    box.confirm.mockResolvedValueOnce(undefined)
    setRedeemCodeEnabled.mockResolvedValueOnce({ item: { ...codeRow, enabled: false } })
    const wrapper = await mountContent({ codes: [codeRow] })
    const vm = wrapper.vm as unknown as {
      codeEnabled: boolean | undefined
      codePage: number
      onToggleRedeemCode: (c: Row) => Promise<void>
    }
    vm.codeEnabled = true
    vm.codePage = 2
    // 停用后「启用」结果只剩第 1 页的 50 条
    fetchRedeemCodes.mockResolvedValue({ items: [], total: 50 })

    await vm.onToggleRedeemCode(codeRow)
    await flushPromises()

    expect(vm.codePage, '停用末页最后一条后必须回退一页，否则停在已不存在的空页').toBe(1)
    expect(fetchRedeemCodes).toHaveBeenLastCalledWith(50, 0, expect.any(Object))
    wrapper.unmount()
  })
})

describe('ContentView 编辑中删除目标（脏状态）', () => {
  const annRow: Row = {
    id: 7,
    title: '待删公告',
    body: '正文',
    published: false,
    published_at: null,
    created_at: '2026-01-01T00:00:00Z',
  }

  it('删除正在编辑的公告后退出编辑态：后续提交不得更新已删除的 id', async () => {
    box.confirm.mockResolvedValueOnce(undefined)
    deleteAnnouncement.mockResolvedValueOnce({ id: 7 })
    const wrapper = await mountContent({ announcements: [annRow] })
    // 删除后服务端不再返回这条
    fetchAnnouncements.mockResolvedValue({ items: [], total: 0 })
    const vm = wrapper.vm as unknown as {
      startEditAnn: (a: Row) => void
      onDeleteAnn: (a: Row) => Promise<void>
      editingAnnId: number | null
      annForm: { title: string; body: string; published: boolean }
      submitAnnouncement: () => Promise<void>
    }
    vm.startEditAnn(annRow)
    expect(vm.editingAnnId).toBe(7)

    await vm.onDeleteAnn(annRow)
    await flushPromises()

    expect(vm.editingAnnId, '删除正在编辑的公告后必须退出编辑态').toBeNull()
    expect(vm.annForm, '编辑表单必须清空，不能留着已删除的公告').toEqual({
      title: '',
      body: '',
      published: false,
    })

    updateAnnouncement.mockClear()
    await vm.submitAnnouncement()
    expect(updateAnnouncement, '不得再对已删除的公告发出更新请求').not.toHaveBeenCalled()
    wrapper.unmount()
  })
})

describe('ContentView 加载失败不得伪装成空态（t242）', () => {
  it('公告拉取失败：DOM 里保留错误原文与重试入口，重试请求次数 +1', async () => {
    fetchAnnouncements.mockRejectedValueOnce(new Error('公告服务挂了'))
    const wrapper = await mountContent()
    await flushPromises()

    expect(wrapper.text(), '失败时必须留下可读错误，而不是只剩空态').toContain('公告列表加载失败')
    expect(wrapper.text()).toContain('公告服务挂了')
    const retry = wrapper.findAll('button').find((b) => b.text() === '重试')
    expect(retry, '失败态必须提供重试入口').toBeTruthy()

    await retry!.trigger('click')
    await flushPromises()
    expect(fetchAnnouncements).toHaveBeenCalledTimes(2)
    wrapper.unmount()
  })
})

describe('ContentView 公告发布切换防重（t256）', () => {
  it('连点「撤回」只发一次更新请求', async () => {
    let resolve!: (v: Row) => void
    const pending = new Promise<Row>((r) => {
      resolve = r
    })
    updateAnnouncement.mockImplementation(() => pending)
    const wrapper = await mountContent({
      announcements: [
        {
          id: 1,
          title: '重复点击公告',
          body: '正文',
          published: true,
          published_at: null,
          created_at: '2026-01-01T00:00:00Z',
        },
      ],
    })
    const vm = wrapper.vm as unknown as {
      announcements: Row[]
      onToggleAnnPublished: (a: Row) => Promise<void>
    }
    const row = vm.announcements[0]

    const p1 = vm.onToggleAnnPublished(row)
    const p2 = vm.onToggleAnnPublished(row)
    resolve({ id: 1 })
    await Promise.all([p1, p2])
    await flushPromises()

    expect(updateAnnouncement, '连点只应发出一次更新').toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })
})
describe('ContentView 审计 action 中文标签（t249）', () => {
  // 波次编辑/重建两条审计 action 是 t45 新加的服务端写入口，ACTION_LABEL
  // 一直没跟上：审计日志里它们显示英文原名，运营看不出这是哪两个操作。
  // 根 scripts/check-warnings.mjs 的 admin-config-drift 守卫会直接红。
  it('波次编辑与重建的审计 action 显示中文标签', async () => {
    const wrapper = await mountContent({
      logs: [
        {
          id: 11,
          username: 'admin',
          action: 'update_level_waves',
          target: '1',
          detail: null,
          created_at: '2026-01-01T00:00:00Z',
        },
        {
          id: 12,
          username: 'admin',
          action: 'rebuild_level_waves',
          target: '1',
          detail: null,
          created_at: '2026-01-01T00:00:00Z',
        },
      ],
    })
    await wrapper.findAll('.el-tabs__item').find((t) => t.text() === '审计日志')!.trigger('click')
    await flushPromises()

    // 必须用整棵树的 text：`.el-table` 只命中第一个（公告）表，审计行在第三个 tab 的表里
    const tableText = wrapper.text()
    expect(tableText, 'update_level_waves 必须显示中文').toContain('编辑关卡波次')
    expect(tableText, 'rebuild_level_waves 必须显示中文').toContain('从生成器重建波次')
    expect(tableText, '不得回退成英文原名').not.toContain('update_level_waves')
    expect(tableText).not.toContain('rebuild_level_waves')
    wrapper.unmount()
  })
})

describe('ContentView 兑换码奖励安全解析（t47）', () => {
  it('奖励数量必须是正的安全整数，重复货币不得静默覆盖（t47）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    expect(vm.parseReward('coin:1')).toEqual({ coin: 1 })
    expect(vm.parseReward('coin:0')).toBeNull()
    expect(vm.parseReward('coin:9007199254740992')).toBeNull() // Number.MAX_SAFE_INTEGER + 1
    expect(vm.parseReward('coin:9007199254740993')).toBeNull() // 解析后会丢精度
    expect(vm.parseReward('coin:1, coin:2')).toBeNull() // 不能被静默覆盖为 2
    wrapper.unmount()
  })

  it('奖励数量不安全时拦截创建，不发请求（t47）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    vm.codeForm = { code: 'LYP-UNSAFE', reward: 'coin:9007199254740993', max_uses: 1, expires_at: '' }
    await vm.submitCode()
    expect(createRedeemCode).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('奖励数值必须是正的安全整数：「coin:9007199254740993」不合法（最大 9007199254740991）')
    wrapper.unmount()
  })
})

describe('ContentView 兑换码货币键白名单（t54）', () => {
  it('货币键必须对齐服务端兑换发奖白名单，道具 payload 键不接受（t54）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    // 来自 service.go:1306-1308 walletColumns 与 :1348-1352 walletTokens。
    expect(vm.parseReward('coin:1, gem:2, energy:3, keys:4')).toEqual({ coin: 1, gem: 2, energy: 3, keys: 4 })
    expect(vm.parseReward('revive_token:1, mastery_reset:2, gem_wash_token:3')).toEqual({
      revive_token: 1, mastery_reset: 2, gem_wash_token: 3,
    })
    expect(vm.parseReward('cino:1')).toBeNull() // 打错字不能进到服务端才报 400
    expect(vm.parseReward('equipment_5:1')).toBeNull() // 商城 payload 键不是兑换码奖励键
    wrapper.unmount()
  })

  it('未知货币键在提交前拦截并给出可读提示（t54）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    vm.codeForm = { code: 'LYP-CINO', reward: 'cino:100', max_uses: 1, expires_at: '' }
    await vm.submitCode()
    expect(createRedeemCode, '未知货币键不得发请求').not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('未知货币键「cino」')
    expect(document.body.textContent).toContain('revive_token')
    wrapper.unmount()
  })
})

describe('ContentView 兑换码奖励错误分因提示（t64）', () => {
  const cases: Array<{ name: string; reward: string; message: string }> = [
    {
      name: '格式错误',
      reward: 'coin-100',
      message: '奖励格式错误，应为「coin:10000, gem:100」，货币键与数量用半角或全角冒号分隔',
    },
    {
      name: '数值不是正的安全整数',
      reward: 'coin:0',
      message: '奖励数值必须是正的安全整数：「coin:0」不合法（最大 9007199254740991）',
    },
    {
      name: '货币键重复',
      reward: 'coin:100, coin:200',
      message: '货币键「coin」重复：同一奖励只能配置一次，请合并为一个「coin:总数」',
    },
    {
      name: '未知货币键',
      reward: 'cino:100',
      message: '未知货币键「cino」：兑换码支持 coin / gem / energy / keys / revive_token / mastery_reset / gem_wash_token',
    },
  ]

  for (const c of cases) {
    it(`${c.name}：给出分因文案且不发请求（t64）`, async () => {
      const wrapper = await mountContent()
      const vm = wrapper.vm as unknown as Vm
      vm.codeForm = { code: 'LYP-T64', reward: c.reward, max_uses: 1, expires_at: '' }
      await vm.submitCode()
      expect(createRedeemCode, '错误奖励不得发请求').not.toHaveBeenCalled()
      expect(document.body.textContent).toContain(c.message)
      wrapper.unmount()
    })
  }

  it('合法输入保持兼容：半角/全角冒号、多币种、道具键、安全整数上界（t64）', async () => {
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    expect(vm.parseReward('coin:10000, gem:100')).toEqual({ coin: 10000, gem: 100 })
    expect(vm.parseReward('coin：10，gem：20')).toEqual({ coin: 10, gem: 20 })
    expect(vm.parseReward(' coin : 50 , energy:1 ')).toEqual({ coin: 50, energy: 1 })
    expect(vm.parseReward('revive_token:1, mastery_reset:2, gem_wash_token:3')).toEqual({
      revive_token: 1, mastery_reset: 2, gem_wash_token: 3,
    })
    expect(vm.parseReward('coin:9007199254740991')).toEqual({ coin: 9007199254740991 })
    expect(vm.parseReward('coin:007')).toEqual({ coin: 7 })
    wrapper.unmount()
  })
})

describe('ContentView 批量兑换码货币键守卫（t55 观察）', () => {
  it('批量生成遇到未知货币键也在提交前拦截并给出同一分因提示（t55）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as {
      codeForm: { code: string; reward: string; max_uses: number; expires_at: string }
      submitCodeBatch: () => Promise<void>
    }
    vm.codeForm.reward = 'cino:100'
    await vm.submitCodeBatch()
    expect(createRedeemCodesBatch, '未知货币键不得批量发请求').not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('未知货币键「cino」')
    wrapper.unmount()
  })
})

describe('ContentView 兑换码奖励只解析一次（t80）', () => {
  it('submitCode 对 reward 表单值只读取一次，避免重复解析（t65 观察④）', async () => {
    document.querySelectorAll('.el-message').forEach((el) => el.remove())
    const wrapper = await mountContent()
    const vm = wrapper.vm as unknown as Vm
    vm.codeForm = { code: 'LYP-T80', reward: 'coin:100', max_uses: 1, expires_at: '' }
    let reads = 0
    let raw = 'coin:100'
    let tracking = false
    Object.defineProperty(vm.codeForm, 'reward', {
      configurable: true,
      get() { if (tracking) reads++; return raw },
      set(v: string) { raw = v },
    })
    createRedeemCode.mockResolvedValue({ item: { id: 1 } })
    tracking = true
    const submit = vm.submitCode()
    tracking = false
    await submit
    expect(createRedeemCode).toHaveBeenCalledTimes(1)
    expect(createRedeemCode).toHaveBeenCalledWith({
      code: 'LYP-T80',
      reward: { coin: 100 },
      max_uses: 1,
    })
    expect(reads, 'reward 只应读取/解析一次').toBe(1)
    wrapper.unmount()
  })
})
