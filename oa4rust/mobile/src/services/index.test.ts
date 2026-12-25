// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 移动端业务 API 层单测：纯函数语义钉死。
 * （端点路径本身由 tests/contracts/mobile-endpoints.test.ts 的契约守卫覆盖，
 * 这里不重复钉 URL，只钉数据解析与请求体形状。）
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { getApiBase, setApiBase } from './http'
import {
  collectApi,
  fileApi,
  orgApi,
  processApi,
  queryviewApi,
  statisticsApi,
} from './index'

/** 捕获 uni.request 的最小 stub（服务方法本身只关心 method/url/data/options）。 */
function installRequestCapture() {
  const calls: Array<{ method: string; url: string; data?: unknown }> = []
  vi.stubGlobal('uni', {
    request: (opts: { method: string; url: string; data?: unknown; success: (r: unknown) => void }) => {
      calls.push({ method: opts.method, url: opts.url, data: opts.data })
      opts.success({ statusCode: 200, data: { success: true } })
    },
    uploadFile: () => {},
  })
  return calls
}

describe('processApi approval bodies (真实审批引擎 /task/{id}/complete|reject)', () => {
  it('completeTask 仅提交 opinion（后端 task_complete 只读 opinion；approve/reject 由端点区分）', async () => {
    // 契约核实：后端 task_complete/task_reject 只从请求体读取 opinion，
    // 不读 data（表单数据经 data/work/{id} 落库）也不读 action（动作由 URL 端点表达）。
    const calls = installRequestCapture()
    await processApi.completeTask('t-1', { opinion: '同意', data: { x: 1 } })
    const call = calls[0]
    expect(call.method).toBe('POST')
    expect(call.url).toBe('/task/t-1/complete')
    expect(call.data).toEqual({ opinion: '同意' })
  })

  it('completeTask 无 payload 时提交空 opinion', async () => {
    const calls = installRequestCapture()
    await processApi.completeTask('t-2')
    expect(calls[0].data).toEqual({ opinion: '' })
  })

  it('rejectTask 打在 reject 端点上，仅提交 opinion', async () => {
    const calls = installRequestCapture()
    await processApi.rejectTask('t-3', { opinion: '材料不全' })
    expect(calls[0].url).toBe('/task/t-3/reject')
    expect(calls[0].data).toEqual({ opinion: '材料不全' })
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })
})

describe('fileApi download URLs (原生 App / 小程序绝对地址)', () => {
  it('joins the configured apiBase so offline targets reach the backend', () => {
    setApiBase('http://192.0.2.8:5432/')
    expect(fileApi.fileDownloadUrl('f-1')).toBe('http://192.0.2.8:5432/file/assemble/control/file/f-1/download')
    expect(fileApi.attachmentDownloadUrl('a-1')).toBe('http://192.0.2.8:5432/attachment/a-1/download')
    setApiBase('')
    expect(fileApi.fileDownloadUrl('f-2')).toBe('/file/assemble/control/file/f-2/download')
    expect(getApiBase()).toBe('')
  })
})

describe('collectApi 我的收藏（program collect 族）', () => {
  it('list 走 GET collect/list，remove 走 DELETE collect/delete/{id}', async () => {
    const calls = installRequestCapture()
    await collectApi.list()
    await collectApi.remove('c-1')
    expect(calls[0]).toEqual({ method: 'GET', url: '/program/collect/list' })
    expect(calls[1]).toEqual({
      method: 'DELETE',
      url: '/program/collect/delete/c-1',
    })
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })
})

describe('statisticsApi 个人月度统计（用户可读读端点）', () => {
  it('attendancePersonMonth 打 dingdingstatistic 读端点（原错指 require_admin 触发端点必 403）', async () => {
    const calls = installRequestCapture()
    await statisticsApi.attendancePersonMonth('u-1', 2026, 10)
    expect(calls[0]).toEqual({
      method: 'GET',
      url: '/attendance/assemble/control/dingdingstatistic/person/u-1/2026/10',
    })
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })
})

describe('queryviewApi bundleV2（后端仅 POST /queryview/bundle/v2/{view}，body 可带 id）', () => {
  it('POST 到单段 v2 路径，有 id 时放 body，无 id 时提交空对象', async () => {
    const calls = installRequestCapture()
    await queryviewApi.bundleV2('v-1', 'row-1')
    await queryviewApi.bundleV2('v-2')
    expect(calls[0]).toEqual({
      method: 'POST',
      url: '/queryview/bundle/v2/v-1',
      data: { id: 'row-1' },
    })
    expect(calls[1]).toEqual({
      method: 'POST',
      url: '/queryview/bundle/v2/v-2',
      data: {},
    })
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })
})

describe('orgApi 团队写路由（后端 u2_router：members POST/DELETE、leader PUT）', () => {
  it('加成员：POST /org/team/members，personList 归一为数组并透传可选字段', async () => {
    const calls = installRequestCapture()
    await orgApi.teamAddMembers('p-1')
    await orgApi.teamAddMembers(['p-2', 'p-3'], { teamName: '研发一组', leaderId: 'leader-1' })
    expect(calls[0]).toEqual({ method: 'POST', url: '/org/team/members', data: { personList: ['p-1'] } })
    expect(calls[1]).toEqual({
      method: 'POST',
      url: '/org/team/members',
      data: { personList: ['p-2', 'p-3'], teamName: '研发一组', leaderId: 'leader-1' },
    })
  })

  it('移成员：DELETE /org/team/members 必须带 JSON body（后端 Json<Value> 提取器）', async () => {
    const calls = installRequestCapture()
    await orgApi.teamRemoveMembers('p-1')
    expect(calls[0]).toEqual({ method: 'DELETE', url: '/org/team/members', data: { personList: ['p-1'] } })
  })

  it('转移负责人：PUT /org/team/leader，body.newLeaderId 必填', async () => {
    const calls = installRequestCapture()
    await orgApi.teamSetLeader('p-2')
    expect(calls[0]).toEqual({ method: 'PUT', url: '/org/team/leader', data: { newLeaderId: 'p-2' } })
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })
})
