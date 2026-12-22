// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 收件箱自包含游标 c1_<base64url_nopad> 的编解码边界：
 * ASCII / 2 字节 / 3 字节 / 4 字节（代理对）UTF-8、非规范尾比特、非法 UTF-8、
 * 分隔符与长度上限、inboxCursorOf 的缺失字段回落。
 */
import { describe, expect, it } from 'vitest'
import { decodeInboxCursor, encodeInboxCursor, INBOX_CURSOR_PREFIX, inboxCursorOf } from './inboxCursor'

function rawCursor(bytes: number[]): string {
  return INBOX_CURSOR_PREFIX + Buffer.from(bytes).toString('base64url')
}

describe('inboxCursor 编解码', () => {
  it('ASCII 往返', () => {
    const cursor = encodeInboxCursor('2026-12-22 12:00:00', 'msg-1')
    expect(cursor.startsWith(INBOX_CURSOR_PREFIX)).toBe(true)
    expect(decodeInboxCursor(cursor)).toEqual({ createTime: '2026-12-22 12:00:00', id: 'msg-1' })
  })

  it('多字节 UTF-8 往返：2 字节 / 3 字节 / 4 字节代理对', () => {
    const samples: Array<[string, string]> = [
      ['caf\u00e9', 'id-\u00e9'],
      ['2026-12-22 12:00:00', '消息-中文-\u4e2d\u6587'],
      ['2026-12-22 12:00:00', 'emoji-\ud83d\ude00-\ud83d\ude80'],
      ['\ud83c\udf1f', '\u00e9\u4e2d\ud83d\ude00'],
    ]
    for (const [createTime, id] of samples) {
      expect(decodeInboxCursor(encodeInboxCursor(createTime, id))).toEqual({ createTime, id })
    }
  })

  it('decode 拒绝：前缀不符 / 非法 base64 字符 / 非规范尾比特', () => {
    expect(decodeInboxCursor('x1_' + Buffer.from('t\0i').toString('base64url'))).toBeNull()
    expect(decodeInboxCursor(INBOX_CURSOR_PREFIX + 'YWJj!')).toBeNull()
    // 单字符仅 6 bit（不足 1 字节）
    expect(decodeInboxCursor(INBOX_CURSOR_PREFIX + 'A')).toBeNull()
    // 2 字符 12 bit → 1 字节 + 4 bit 非零尾巴
    expect(decodeInboxCursor(INBOX_CURSOR_PREFIX + 'YR')).toBeNull()
    // 规范编码的 'a' 恰好尾比特为 0，可正常解出
    expect(decodeInboxCursor(INBOX_CURSOR_PREFIX + Buffer.from('a\0b').toString('base64url'))).toEqual({ createTime: 'a', id: 'b' })
  })

  it('decode 拒绝：非法或截断的 UTF-8 字节序列', () => {
    expect(decodeInboxCursor(rawCursor([0xff]))).toBeNull()
    expect(decodeInboxCursor(rawCursor([0xc3]))).toBeNull()
    expect(decodeInboxCursor(rawCursor([0x74, 0x00, 0x69, 0xe4, 0xb8]))).toBeNull()
    expect(decodeInboxCursor(rawCursor([0x74, 0x00, 0x69, 0xf0, 0x9f, 0x98]))).toBeNull()
    expect(decodeInboxCursor(rawCursor([0x74, 0x00, 0x69, 0x80]))).toBeNull()
  })

  it('decode 拒绝：缺失/首尾/重复分隔符与超长字段', () => {
    expect(decodeInboxCursor(rawCursor(Array.from(Buffer.from('no-separator'))))).toBeNull()
    expect(decodeInboxCursor(encodeInboxCursor('', 'id'))).toBeNull()
    expect(decodeInboxCursor(encodeInboxCursor('t', ''))).toBeNull()
    expect(decodeInboxCursor(encodeInboxCursor('a\0b', 'id'))).toBeNull()
    expect(decodeInboxCursor(encodeInboxCursor('a'.repeat(65), 'id'))).toBeNull()
    expect(decodeInboxCursor(encodeInboxCursor('t', 'i'.repeat(129)))).toBeNull()
    expect(decodeInboxCursor(encodeInboxCursor('a'.repeat(64), 'i'.repeat(128)))).toEqual({
      createTime: 'a'.repeat(64),
      id: 'i'.repeat(128),
    })
  })

  it('inboxCursorOf：缺失或非字符串 createTime/id 返回空串，合法行生成游标', () => {
    expect(inboxCursorOf(null)).toBe('')
    expect(inboxCursorOf(undefined)).toBe('')
    expect(inboxCursorOf({})).toBe('')
    expect(inboxCursorOf({ createTime: 123, id: 'm1' })).toBe('')
    expect(inboxCursorOf({ createTime: '2026-12-22', id: 42 })).toBe('')
    expect(inboxCursorOf({ createTime: '', id: 'm1' })).toBe('')
    expect(inboxCursorOf({ createTime: '2026-12-22', id: '' })).toBe('')
    const cursor = inboxCursorOf({ createTime: '2026-12-22 12:00:00', id: 'm1' })
    expect(cursor).toBe(encodeInboxCursor('2026-12-22 12:00:00', 'm1'))
    expect(decodeInboxCursor(cursor)).toEqual({ createTime: '2026-12-22 12:00:00', id: 'm1' })
  })
})
