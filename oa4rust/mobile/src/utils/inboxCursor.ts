// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t102：收件箱自包含复合游标 c1_<base64url_nopad(create_time + "\0" + id)>。
 * 与后端 message_assemble_communicate::encode_inbox_cursor / decode_inbox_cursor 互操作；
 * 游标自带排序键，上一页末行被硬删时仍能续页不跳条。
 * 纯 TS UTF-8/base64url 编解码，不依赖 btoa/atob（uni-app 多端运行时）。
 */
export const INBOX_CURSOR_PREFIX = 'c1_'

const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_'

function utf8Encode(text: string): number[] {
  const out: number[] = []
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i)
    if (c < 0x80) {
      out.push(c)
    } else if (c < 0x800) {
      out.push(0xc0 | (c >> 6), 0x80 | (c & 0x3f))
    } else if (c >= 0xd800 && c <= 0xdbff && i + 1 < text.length) {
      const lo = text.charCodeAt(++i)
      const cp = 0x10000 + ((c - 0xd800) << 10) + (lo - 0xdc00)
      out.push(
        0xf0 | (cp >> 18),
        0x80 | ((cp >> 12) & 0x3f),
        0x80 | ((cp >> 6) & 0x3f),
        0x80 | (cp & 0x3f),
      )
    } else {
      out.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 0x3f), 0x80 | (c & 0x3f))
    }
  }
  return out
}

function utf8Decode(bytes: number[]): string {
  let text = ''
  for (let i = 0; i < bytes.length; i++) {
    const b = bytes[i]
    if (b < 0x80) {
      text += String.fromCharCode(b)
    } else if ((b & 0xe0) === 0xc0 && i + 1 < bytes.length) {
      text += String.fromCharCode(((b & 0x1f) << 6) | (bytes[++i] & 0x3f))
    } else if ((b & 0xf0) === 0xe0 && i + 2 < bytes.length) {
      text += String.fromCharCode(
        ((b & 0x0f) << 12) | ((bytes[++i] & 0x3f) << 6) | (bytes[++i] & 0x3f),
      )
    } else if ((b & 0xf8) === 0xf0 && i + 3 < bytes.length) {
      const cp =
        ((b & 0x07) << 18) |
        ((bytes[++i] & 0x3f) << 12) |
        ((bytes[++i] & 0x3f) << 6) |
        (bytes[++i] & 0x3f)
      const v = cp - 0x10000
      text += String.fromCharCode(0xd800 + (v >> 10), 0xdc00 + (v & 0x3ff))
    } else {
      return ''
    }
  }
  return text
}

function base64UrlEncode(bytes: number[]): string {
  let out = ''
  for (let i = 0; i < bytes.length; i += 3) {
    const b0 = bytes[i]
    const b1 = i + 1 < bytes.length ? bytes[i + 1] : 0
    const b2 = i + 2 < bytes.length ? bytes[i + 2] : 0
    out += B64[b0 >> 2]
    out += B64[((b0 & 3) << 4) | (b1 >> 4)]
    if (i + 1 < bytes.length) out += B64[((b1 & 15) << 2) | (b2 >> 6)]
    if (i + 2 < bytes.length) out += B64[b2 & 63]
  }
  return out
}

function base64UrlDecode(input: string): number[] | null {
  const out: number[] = []
  let acc = 0
  let bits = 0
  for (const ch of input) {
    const v = B64.indexOf(ch)
    if (v < 0) return null
    acc = (acc << 6) | v
    bits += 6
    if (bits >= 8) {
      bits -= 8
      out.push((acc >> bits) & 0xff)
    }
  }
  if (bits >= 6 || (acc & ((1 << bits) - 1)) !== 0) return null
  return out
}

export function encodeInboxCursor(createTime: string, id: string): string {
  return INBOX_CURSOR_PREFIX + base64UrlEncode(utf8Encode(createTime + '\0' + id))
}

export function decodeInboxCursor(
  cursor: string,
): { createTime: string; id: string } | null {
  if (!cursor.startsWith(INBOX_CURSOR_PREFIX)) return null
  const bytes = base64UrlDecode(cursor.slice(INBOX_CURSOR_PREFIX.length))
  if (!bytes) return null
  const text = utf8Decode(bytes)
  const sep = text.indexOf('\0')
  if (sep <= 0 || sep === text.length - 1 || text.includes('\0', sep + 1)) return null
  const createTime = text.slice(0, sep)
  const id = text.slice(sep + 1)
  if (createTime.length > 64 || id.length > 128) return null
  return { createTime, id }
}

/** 从收件箱行生成自包含游标；缺 createTime/id 时返回空串（不推进游标）。 */
export function inboxCursorOf(row: { createTime?: unknown; id?: unknown } | null | undefined): string {
  const createTime = typeof row?.createTime === 'string' ? row.createTime : ''
  const id = typeof row?.id === 'string' ? row.id : ''
  return createTime && id ? encodeInboxCursor(createTime, id) : ''
}
