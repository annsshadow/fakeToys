// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it, vi } from 'vitest'
import {
  buildImPagingPath,
  fetchImPagingPage,
  IM_PAGING_PAGE_SIZE,
  normalizePagingRows,
} from './imMessagePaging'

describe('buildImPagingPath（页码/尺寸必须进 URL）', () => {
  it('默认尺寸为 20', () => {
    expect(IM_PAGING_PAGE_SIZE).toBe(20)
    expect(buildImPagingPath(3)).toBe('/message/assemble/communicate/message/list/paging/3/size/20')
  })

  it('自定义尺寸进入 URL', () => {
    expect(buildImPagingPath(2, 35)).toBe('/message/assemble/communicate/message/list/paging/2/size/35')
  })

  it('页码/尺寸向下取整', () => {
    expect(buildImPagingPath(2.9, 10.8)).toBe('/message/assemble/communicate/message/list/paging/2/size/10')
  })

  it('页码/尺寸最小值钳制到 1', () => {
    expect(buildImPagingPath(0, -5)).toBe('/message/assemble/communicate/message/list/paging/1/size/1')
  })
})

describe('normalizePagingRows（多形态响应归一化）', () => {
  it('data 直接是数组', () => {
    const rows = normalizePagingRows({
      data: [{ id: 'a', content: '你好', sender: '张三', createTime: '2026-01-01' }],
    })
    expect(rows).toEqual([{ id: 'a', content: '你好', sender: '张三', createTime: '2026-01-01' }])
  })

  it('data.list 嵌套数组', () => {
    const rows = normalizePagingRows({ data: { list: [{ id: 'b', content: 'x' }] } })
    expect(rows).toEqual([{ id: 'b', content: 'x', sender: '', createTime: '' }])
  })

  it('data.data 嵌套数组', () => {
    const rows = normalizePagingRows({ data: { data: [{ id: 'c', sender: '李四' }] } })
    expect(rows[0].id).toBe('c')
    expect(rows[0].sender).toBe('李四')
  })

  it('兼容 create_time 蛇形字段', () => {
    const rows = normalizePagingRows({ data: [{ id: 'd', create_time: '2026-02-02' }] })
    expect(rows[0].createTime).toBe('2026-02-02')
  })

  it('createTime 优先于 create_time', () => {
    const rows = normalizePagingRows({ data: [{ id: 'e', createTime: 'A', create_time: 'B' }] })
    expect(rows[0].createTime).toBe('A')
  })

  it('非字符串字段归一为空串', () => {
    const rows = normalizePagingRows({ data: [{ id: 'f', content: 123, sender: null }] })
    expect(rows[0]).toEqual({ id: 'f', content: '', sender: '', createTime: '' })
  })

  it('无 id 的行被丢弃', () => {
    const rows = normalizePagingRows({ data: [{ content: '无 id' }, { id: '', content: '空 id' }, { id: 'g' }] })
    expect(rows.map((r) => r.id)).toEqual(['g'])
  })

  it('null/undefined 行被安全跳过', () => {
    const rows = normalizePagingRows({ data: [null, undefined, { id: 'h' }] })
    expect(rows.map((r) => r.id)).toEqual(['h'])
  })

  it('非对象响应或未知形态返回空数组', () => {
    expect(normalizePagingRows(undefined)).toEqual([])
    expect(normalizePagingRows(null)).toEqual([])
    expect(normalizePagingRows({ data: {} })).toEqual([])
    expect(normalizePagingRows({ data: 'not-array' })).toEqual([])
    expect(normalizePagingRows({})).toEqual([])
  })
})

describe('fetchImPagingPage（整页判定）', () => {
  it('真实把归一化后的页码/尺寸拼进请求路径', async () => {
    const fetchPage = vi.fn().mockResolvedValue({ data: [{ id: 'a' }] })
    const page = await fetchImPagingPage(fetchPage, 2.7, 5)
    expect(fetchPage).toHaveBeenCalledWith('/message/assemble/communicate/message/list/paging/2/size/5')
    expect(page.page).toBe(2)
    expect(page.size).toBe(5)
    expect(page.rows.map((r) => r.id)).toEqual(['a'])
  })

  it('满页时 hasNext=true，不足一页时 false', async () => {
    const full = await fetchImPagingPage(
      vi.fn().mockResolvedValue({ data: [{ id: '1' }, { id: '2' }] }),
      1,
      2,
    )
    expect(full.hasNext).toBe(true)
    const partial = await fetchImPagingPage(vi.fn().mockResolvedValue({ data: [{ id: '1' }] }), 1, 2)
    expect(partial.hasNext).toBe(false)
  })

  it('默认参数与空响应', async () => {
    const fetchPage = vi.fn().mockResolvedValue({})
    const page = await fetchImPagingPage(fetchPage, 1)
    expect(fetchPage).toHaveBeenCalledWith('/message/assemble/communicate/message/list/paging/1/size/20')
    expect(page.rows).toEqual([])
    expect(page.hasNext).toBe(false)
  })
})
