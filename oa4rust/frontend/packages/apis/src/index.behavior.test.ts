// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * apis 路径参数编码的行为断言（t831）。
 *
 * 取代 index.test.ts 里对 index.ts 源码字符串的断言：直接调用导出的门面方法，
 * 看真实的 api 调用参数是否被编码。
 */

import { api } from '@oa4rust/sdk'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { empowerApi, realtimeApi } from './index'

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
})
