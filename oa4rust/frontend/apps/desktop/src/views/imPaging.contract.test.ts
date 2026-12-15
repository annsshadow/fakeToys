// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it, vi } from 'vitest'
import { buildMessageListPath, fetchMessagePage, IM_MESSAGE_PAGE_SIZE, mergeMessagePages } from './imPaging'

interface Item {
  id: string
  text?: string
}

describe('buildMessageListPath（页码进 URL 是假翻页核心回归点）', () => {
  it('默认尺寸 50，页码真实进 URL', () => {
    expect(IM_MESSAGE_PAGE_SIZE).toBe(50)
    expect(buildMessageListPath(3)).toBe('/message/assemble/communicate/im/msg/list/3/size/50')
  })

  it('自定义尺寸与向下取整', () => {
    expect(buildMessageListPath(2.8, 10.9)).toBe('/message/assemble/communicate/im/msg/list/2/size/10')
  })

  it('页码/尺寸最小钳制到 1', () => {
    expect(buildMessageListPath(-2, 0)).toBe('/message/assemble/communicate/im/msg/list/1/size/1')
  })
})

describe('mergeMessagePages（按 id 去重、保留顺序）', () => {
  it('追加新页并跳过重复 id', () => {
    const merged = mergeMessagePages<Item>([{ id: 'a' }, { id: 'b' }], [{ id: 'b' }, { id: 'c' }])
    expect(merged.map((m) => m.id)).toEqual(['a', 'b', 'c'])
  })

  it('保留已有顺序，新页追加在末尾（更旧消息）', () => {
    const merged = mergeMessagePages<Item>([{ id: '1' }, { id: '2' }], [{ id: '3' }, { id: '1' }, { id: '4' }])
    expect(merged.map((m) => m.id)).toEqual(['1', '2', '3', '4'])
  })

  it('跳过空 id 或缺 id 的条目', () => {
    const merged = mergeMessagePages<Item>([], [
      { id: '' },
      { id: 'valid' },
    ] as Item[])
    expect(merged.map((m) => m.id)).toEqual(['valid'])
  })

  it('空 incoming 原样保留当前页', () => {
    const current = [{ id: 'x' }]
    expect(mergeMessagePages<Item>(current, [])).toEqual([{ id: 'x' }])
  })
})

describe('fetchMessagePage', () => {
  it('把页码拼进请求并把 conversationId 放进 body', async () => {
    const post = vi.fn().mockResolvedValue({ data: [{ id: 'm1' }, { id: 'm2' }] })
    const result = await fetchMessagePage<Item>(post, 'conv-1', 4, 2)
    expect(post).toHaveBeenCalledWith('/message/assemble/communicate/im/msg/list/4/size/2', {
      conversationId: 'conv-1',
    })
    expect(result.items.map((i) => i.id)).toEqual(['m1', 'm2'])
    expect(result.page).toBe(4)
    expect(result.size).toBe(2)
  })

  it('满页 hasMore=true，空/非数组响应 hasMore=false', async () => {
    const full = await fetchMessagePage<Item>(
      vi.fn().mockResolvedValue({ data: [{ id: '1' }, { id: '2' }] }),
      'c',
      1,
      2,
    )
    expect(full.hasMore).toBe(true)
    const empty = await fetchMessagePage<Item>(vi.fn().mockResolvedValue({ data: 'bad' }), 'c', 1, 2)
    expect(empty.items).toEqual([])
    expect(empty.hasMore).toBe(false)
    const noResp = await fetchMessagePage<Item>(vi.fn().mockResolvedValue(undefined), 'c', 1, 2)
    expect(noResp.items).toEqual([])
    expect(noResp.hasMore).toBe(false)
  })
})
