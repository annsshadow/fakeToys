// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * apis 路径参数编码的行为断言（t831 / t833）。
 *
 * 取代 index.test.ts 里对 index.ts 源码字符串的断言：直接调用导出的门面方法，
 * 看真实的 api 调用参数是否被编码。
 */

import { api } from '@oa4rust/sdk'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { baseApi, empowerApi, query_serviceApi, realtimeApi } from './index'

const HOSTILE = 'value /?#'
const ENCODED = 'value%20%2F%3F%23'

describe('apis 路径参数编码（真调用）', () => {
  afterEach(() => vi.restoreAllMocks())

  it('empowerApi/getid 对路径参数做 encodeURIComponent', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await empowerApi.getid(HOSTILE)
    expect(get).toHaveBeenCalledWith(`/person/empower/${ENCODED}`)
  })

  it('empowerApi/postenable 对路径参数做 encodeURIComponent', async () => {
    const post = vi.spyOn(api, 'post').mockResolvedValue({ data: {} } as never)
    await empowerApi.postenable(HOSTILE, {})
    expect(post).toHaveBeenCalledWith(`/person/empower/${ENCODED}/enable`, {})
  })

  it('realtimeApi/getrealtime 走后端真实路由，无双斜杠/旧前缀', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await realtimeApi.getrealtime()
    expect(get).toHaveBeenCalledWith('/ws/realtime')
  })

  it('query_serviceApi/postmodelflag 对 model_flag 做 encodeURIComponent', async () => {
    const post = vi.spyOn(api, 'post').mockResolvedValue({ data: {} } as never)
    await query_serviceApi.postmodelflag(HOSTILE, { body: 1 })
    expect(post).toHaveBeenCalledWith(`/query/service/neural/generate/${ENCODED}`, { body: 1 })
  })

  it('empowerApi/getenable 对路径参数做 encodeURIComponent', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await empowerApi.getenable(HOSTILE)
    expect(get).toHaveBeenCalledWith(`/person/empower/${ENCODED}/enable`)
  })

  it('empowerApi/getdisable 对路径参数做 encodeURIComponent', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await empowerApi.getdisable(HOSTILE)
    expect(get).toHaveBeenCalledWith(`/person/empower/${ENCODED}/disable`)
  })

  it('empowerApi/postdisable 对路径参数做 encodeURIComponent', async () => {
    const post = vi.spyOn(api, 'post').mockResolvedValue({ data: {} } as never)
    await empowerApi.postdisable(HOSTILE, {})
    expect(post).toHaveBeenCalledWith(`/person/empower/${ENCODED}/disable`, {})
  })

  it('empowerApi/postsize 对 page 与 size 都做 encodeURIComponent', async () => {
    const post = vi.spyOn(api, 'post').mockResolvedValue({ data: {} } as never)
    await empowerApi.postsize(HOSTILE, HOSTILE, {})
    expect(post).toHaveBeenCalledWith(
      `/person/empower/manager/list/paging/${ENCODED}/size/${ENCODED}`,
      {},
    )
  })

  it('realtimeApi/getroomid 对 room_id 做 encodeURIComponent', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await realtimeApi.getroomid(HOSTILE)
    expect(get).toHaveBeenCalledWith(`/ws/realtime/room/${ENCODED}`)
  })

  it('realtimeApi/getstats 对 room_id 做 encodeURIComponent', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await realtimeApi.getstats(HOSTILE)
    expect(get).toHaveBeenCalledWith(`/ws/realtime/room/${ENCODED}/stats`)
  })

  it('baseApi/getfilePath 对 filePath 做 encodeURIComponent', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await baseApi.getfilePath(HOSTILE)
    expect(get).toHaveBeenCalledWith(`/base/sysresource/filePath/${ENCODED}`)
  })

  it('baseApi/getclassName 对 className 做 encodeURIComponent', async () => {
    const get = vi.spyOn(api, 'get').mockResolvedValue({ data: {} } as never)
    await baseApi.getclassName(HOSTILE)
    expect(get).toHaveBeenCalledWith(`/base/fireschedule/classname/${ENCODED}`)
  })
})
