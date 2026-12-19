// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * C10 U8：requestInit.ts 的直接契约测试。
 *
 * 为什么要单测这两只纯函数：拆分时实测「去掉 GET 不写 body 的守卫」没有任何既有用例变红
 * （api.test.ts 只覆盖 PUT 的 JSON body）。纯函数拆出来之后，边界应当由它自己的用例钉住，
 * 而不是靠上层偶然覆盖。
 */
import { describe, expect, it } from 'vitest'
import { applyQueryParams, buildRequestInit } from './requestInit'

function headersOf(init: RequestInit): Record<string, string> {
  return init.headers as Record<string, string>
}

describe('requestInit', () => {
  it('GET 不带 body，即使调用方传了', () => {
    const init = buildRequestInit('GET', { body: { a: 1 } }, 'include')
    expect(init.body).toBeUndefined()
    expect(init.method).toBe('GET')
  })

  it('POST / PUT 的 body 一律 JSON.stringify', () => {
    expect(buildRequestInit('POST', { body: { a: 1 } }, 'include').body).toBe('{"a":1}')
    expect(buildRequestInit('PUT', { body: [1, 2] }, 'include').body).toBe('[1,2]')
  })

  it('body 为 null / undefined 时不写', () => {
    expect(buildRequestInit('POST', { body: null }, 'include').body).toBeUndefined()
    expect(buildRequestInit('POST', {}, 'include').body).toBeUndefined()
    expect(buildRequestInit('POST', undefined, 'include').body).toBeUndefined()
  })

  it('默认 Content-Type 是 application/json，调用方同名头覆盖它，credentials 原样带上', () => {
    expect(headersOf(buildRequestInit('GET', undefined, 'include'))['Content-Type']).toBe(
      'application/json',
    )
    const init = buildRequestInit(
      'POST',
      { headers: { 'Content-Type': 'text/plain', 'X-A': '1' } },
      'omit',
    )
    expect(headersOf(init)['Content-Type']).toBe('text/plain')
    expect(headersOf(init)['X-A']).toBe('1')
    expect(init.credentials).toBe('omit')
  })

  it('applyQueryParams 写入并替换同名参数；params 缺省时不动 URL', () => {
    const url = new URL('http://x/a?k=old')
    applyQueryParams(url, { k: 'new', b: '2' })
    expect(url.searchParams.get('k')).toBe('new')
    expect(url.searchParams.get('b')).toBe('2')
    applyQueryParams(url, undefined)
    expect(url.searchParams.get('b')).toBe('2')
  })
})
