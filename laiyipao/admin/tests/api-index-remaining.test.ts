// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * api/index.ts 补测：第 96–100 轮新增的防线/公告/商城/重算/对账封装与 CSV 导出。
 *
 * 为什么值得测：这些封装是 2026-10 底 ~ 11 月初批量新增的，路径与 query 组装
 * 只写了一遍、没有对应用例（vitest.config.ts 的 2026-11-01 临时下调注释指的就是
 * 这批缺口）。路径拼错、三态布尔被丢、导出漏筛选参数都只有运营点到那个按钮
 * 才会暴露 —— 而那往往是事故之后。这里把「路径 + 参数 + 方法 + 透传」钉住。
 *
 * 覆盖要点（每条都是真实出过或易出的 bug 形态）：
 *   - 布尔三态：true→'1'、false→'0' 或缺省不出现（取决于服务端契约）
 *   - CSV 导出与列表同口径（筛了什么就导出什么）
 *   - 写操作 method 与 body 透传
 *   - getBlob 路径（CSV 专用通道，不能走 get）
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'

const apiMock = vi.hoisted(() => ({
  get: vi.fn(),
  getBlob: vi.fn(),
  post: vi.fn(),
  put: vi.fn(),
  del: vi.fn(),
}))

vi.mock('@/api/client', () => ({ api: apiMock }))

import {
  createAnnouncement,
  createRedeemCodesBatch,
  deleteAnnouncement,
  deleteDefense,
  exportAnnouncementsCsv,
  exportAuditLogsCsv,
  exportBattlesCsv,
  exportDefenseChallengesCsv,
  exportOrdersCsv,
  exportRecomputesCsv,
  exportRedeemCodesCsv,
  exportRedeemUsagesCsv,
  exportUserFlowsCsv,
  fetchAdminOrders,
  fetchAdminRedeemUsages,
  fetchAuditLogs,
  fetchReconcile,
  setRedeemCodeEnabled,
  updateAnnouncement,
  updateRedeemCode,
} from '@/api'

/** 让底层 mock 返回「收到的参数」本身：一条断言同时验证参数组装与返回值透传 */
function echoAll() {
  const f = vi.fn((...args: unknown[]) => Promise.resolve({ __args: args }))
  apiMock.get.mockImplementation(f as never)
  apiMock.getBlob.mockImplementation(f as never)
  apiMock.post.mockImplementation(f as never)
  apiMock.put.mockImplementation(f as never)
  apiMock.del.mockImplementation(f as never)
}

beforeEach(() => {
  apiMock.get.mockReset()
  apiMock.getBlob.mockReset()
  apiMock.post.mockReset()
  apiMock.put.mockReset()
  apiMock.del.mockReset()
})

describe('api/index 补测 · 公告（第 96–100 轮新增）', () => {
  it('updateAnnouncement：PUT /admin/announcements/:id，payload 原样透传', async () => {
    echoAll()
    const payload = { title: '公告', body: '正文', published: true }
    await expect(updateAnnouncement(12, payload)).resolves.toEqual({
      __args: ['/admin/announcements/12', payload],
    })
    expect(apiMock.put).toHaveBeenCalledTimes(1)
    expect(apiMock.post).not.toHaveBeenCalled()
  })

  it('deleteAnnouncement：DELETE /admin/announcements/:id，无 body', async () => {
    echoAll()
    await expect(deleteAnnouncement(9)).resolves.toEqual({
      __args: ['/admin/announcements/9'],
    })
    expect(apiMock.del).toHaveBeenCalledWith('/admin/announcements/9')
  })

  it('createAnnouncement：POST 创建，payload 透传（published 三态中的 false 必须保留）', async () => {
    echoAll()
    const payload = { title: '草稿', body: '内容', published: false }
    await expect(createAnnouncement(payload)).resolves.toEqual({
      __args: ['/admin/announcements', payload],
    })
    expect(apiMock.post).toHaveBeenCalledWith('/admin/announcements', payload)
  })

  it('exportAnnouncementsCsv：published 三态 false→0、true→1、缺省不出现；走 getBlob', async () => {
    echoAll()
    await exportAnnouncementsCsv({ published: false })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith('/admin/announcements/export?published=0')
    await exportAnnouncementsCsv({ published: true })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith('/admin/announcements/export?published=1')
    await exportAnnouncementsCsv({})
    expect(apiMock.getBlob).toHaveBeenLastCalledWith('/admin/announcements/export?')
    expect(apiMock.get).not.toHaveBeenCalled()
  })
})

describe('api/index 补测 · 兑换码（批量/启用/更新/导出）', () => {
  it('createRedeemCodesBatch：POST /admin/redeem-codes/batch，count+reward 透传', async () => {
    echoAll()
    const payload = { count: 20, reward: { coin: 100 }, max_uses: 1 }
    await expect(createRedeemCodesBatch(payload)).resolves.toEqual({
      __args: ['/admin/redeem-codes/batch', payload],
    })
    expect(apiMock.post).toHaveBeenCalledWith('/admin/redeem-codes/batch', payload)
  })

  it('setRedeemCodeEnabled：PUT /:id/enabled，enabled 布尔原样（false 不能被当缺省丢掉）', async () => {
    echoAll()
    await expect(setRedeemCodeEnabled(7, false)).resolves.toEqual({
      __args: ['/admin/redeem-codes/7/enabled', { enabled: false }],
    })
    await setRedeemCodeEnabled(7, true)
    expect(apiMock.put).toHaveBeenLastCalledWith('/admin/redeem-codes/7/enabled', { enabled: true })
  })

  it('updateRedeemCode：PUT /:id，reward/max_uses/expires_at 透传', async () => {
    echoAll()
    const payload = { reward: { gem: 5 }, max_uses: 3, expires_at: '2026-12-31T00:00:00Z' }
    await expect(updateRedeemCode(4, payload)).resolves.toEqual({
      __args: ['/admin/redeem-codes/4', payload],
    })
  })

  it('exportRedeemCodesCsv：keyword + enabled 三态 + expired 三态，缺省不拼', async () => {
    echoAll()
    await exportRedeemCodesCsv({ keyword: 'VIP', enabled: false, expired: true })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith(
      '/admin/redeem-codes/export?keyword=VIP&enabled=0&expired=1',
    )
    await exportRedeemCodesCsv({})
    expect(apiMock.getBlob).toHaveBeenLastCalledWith('/admin/redeem-codes/export?')
  })

  it('fetchAdminRedeemUsages：limit/offset 默认 50/0，code_keyword+user_id 拼接', async () => {
    echoAll()
    await expect(fetchAdminRedeemUsages(10, 20, { code_keyword: 'VIP', user_id: 3 })).resolves.toEqual({
      __args: ['/admin/redeem-usages?limit=10&offset=20&code_keyword=VIP&user_id=3'],
    })
    await fetchAdminRedeemUsages()
    expect(apiMock.get).toHaveBeenLastCalledWith('/admin/redeem-usages?limit=50&offset=0')
  })

  it('exportRedeemUsagesCsv：与列表同口径（code_keyword + user_id）走 getBlob', async () => {
    echoAll()
    await exportRedeemUsagesCsv({ code_keyword: 'A', user_id: 8 })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith(
      '/admin/redeem-usages/export?code_keyword=A&user_id=8',
    )
  })
})

describe('api/index 补测 · CSV 导出（与列表同口径，走 getBlob）', () => {
  it('exportUserFlowsCsv：路径按 userId 组装，无 query', async () => {
    echoAll()
    await expect(exportUserFlowsCsv(42)).resolves.toEqual({
      __args: ['/admin/users/42/flows/export'],
    })
  })

  it('exportBattlesCsv：user_id/level_id/only_mismatch/result/日期 全口径拼接，only_mismatch 只表达 true', async () => {
    echoAll()
    await exportBattlesCsv({
      user_id: 7,
      level_id: 3,
      only_mismatched: true,
      date_from: '2026-01-01',
      date_to: '2026-01-31',
      result: 'win',
    })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith(
      '/admin/battles/export?user_id=7&level_id=3&only_mismatched=1&date_from=2026-01-01&date_to=2026-01-31&result=win',
    )
    // only_mismatched=false 是缺省语义，不得拼出 =0（会把「只看不符」翻转成「只看符合」）
    await exportBattlesCsv({ only_mismatched: false })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith('/admin/battles/export?')
  })

  it('exportRecomputesCsv：only_mismatch + user_id + level_id 同口径', async () => {
    echoAll()
    await exportRecomputesCsv({ user_id: 2, level_id: 5, only_mismatch: true })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith(
      '/admin/recomputes/export?user_id=2&level_id=5&only_mismatch=1',
    )
  })

  it('exportDefenseChallengesCsv：defense_id/challenger_id/日期 拼接', async () => {
    echoAll()
    await exportDefenseChallengesCsv({
      defense_id: 11,
      challenger_id: 22,
      date_from: '2026-02-01',
      date_to: '2026-02-28',
    })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith(
      '/admin/defense-challenges/export?defense_id=11&challenger_id=22&date_from=2026-02-01&date_to=2026-02-28',
    )
  })

  it('exportOrdersCsv：status/provider/日期 拼接（订单对账全量快照）', async () => {
    echoAll()
    await exportOrdersCsv({
      status: 'paid',
      date_from: '2026-03-01',
      date_to: '2026-03-31',
      provider: 'alipay',
    })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith(
      '/admin/orders/export?status=paid&date_from=2026-03-01&date_to=2026-03-31&provider=alipay',
    )
  })

  it('exportAuditLogsCsv：action/admin_id/date/target 拼接，admin_id=0 视为未填', async () => {
    echoAll()
    await exportAuditLogsCsv({ action: 'ban', admin_id: 3, target: 'user:7' })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith(
      '/admin/audit-logs/export?action=ban&admin_id=3&target=user%3A7',
    )
    await exportAuditLogsCsv({ admin_id: 0 })
    expect(apiMock.getBlob).toHaveBeenLastCalledWith('/admin/audit-logs/export?')
  })
})

describe('api/index 补测 · 订单/防线/审计/对账读接口', () => {
  it('fetchAdminOrders：默认 limit=50/offset=0，status/provider/日期 拼接', async () => {
    echoAll()
    await expect(fetchAdminOrders(20, 40, { status: 'paid', provider: 'wechat' })).resolves.toEqual({
      __args: ['/admin/orders?limit=20&offset=40&status=paid&provider=wechat'],
    })
    await fetchAdminOrders()
    expect(apiMock.get).toHaveBeenLastCalledWith('/admin/orders?limit=50&offset=0')
  })

  it('deleteDefense：DELETE /admin/defenses/:id', async () => {
    echoAll()
    await expect(deleteDefense(15)).resolves.toEqual({ __args: ['/admin/defenses/15'] })
    expect(apiMock.del).toHaveBeenCalledWith('/admin/defenses/15')
  })

  it('fetchAuditLogs：默认 limit=100/offset=0，action/admin_id/target 拼接', async () => {
    echoAll()
    await expect(fetchAuditLogs(50, 100, { action: 'grant', admin_id: 2, target: 'user:9' })).resolves.toEqual({
      __args: ['/admin/audit-logs?limit=50&offset=100&action=grant&admin_id=2&target=user%3A9'],
    })
    await fetchAuditLogs()
    expect(apiMock.get).toHaveBeenLastCalledWith('/admin/audit-logs?limit=100&offset=0')
  })

  it('fetchReconcile：GET /admin/reconcile，返回值原样透传（九项不变量报告）', async () => {
    echoAll()
    await expect(fetchReconcile()).resolves.toEqual({ __args: ['/admin/reconcile'] })
    expect(apiMock.get).toHaveBeenCalledWith('/admin/reconcile')
  })
})
