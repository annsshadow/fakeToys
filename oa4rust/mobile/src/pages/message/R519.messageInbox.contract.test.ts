// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t125 / R519 消息收件箱契约：H5 消息页改接 t123 的收件箱读面。
 * 收件箱是「我是会话成员的消息」（x_message），已读态是 per-person 水位
 * last_read_time 算出的 isRead 字段；标记已读按 conversationId 推进水位，
 * 一次覆盖同会话多行。反向守卫：不得回到读空表的 instant/list/currentperson、
 * 不得用 xconsumed 判已读、页面不得再按消息 id 标记。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const services = readFileSync(resolve(import.meta.dirname, '../../services/index.ts'), 'utf8')
const page = readFileSync(resolve(import.meta.dirname, './message.vue'), 'utf8')

const INBOX_LIST = '/message/assemble/communicate/message/inbox/paging/${page}/size/${count}'
const INBOX_UNREAD = '/message/assemble/communicate/message/inbox/unread/count'
const INBOX_READ = '/message/assemble/communicate/message/inbox/read'

function hasLegacySource(source: string): boolean {
  return /instant\/list\/currentperson/.test(source)
}
function readsXconsumed(source: string): boolean {
  return /xconsumed/.test(source)
}
function marksByMessageId(source: string): boolean {
  return /messageApi\.markRead\(/.test(source)
}

describe('t125 R519 消息收件箱契约', () => {
  it('① 三个收件箱端点逐字接入，listMine 走 page/size 分页参数', () => {
    expect(services).toContain(INBOX_LIST)
    expect(services).toContain(INBOX_UNREAD)
    expect(services).toContain(INBOX_READ)
    expect(services).toContain('listMine: (count = 20, page = 1) =>')
    expect(services).toContain('unreadCount: (_consume?: string) =>')
    expect(services).toContain('markConversationRead: (conversationId: string) =>')
    expect(services).toContain('{ conversationId },')
  })

  it('② 不再请求旧的 currentperson 列表，也不再传 consume 当身份', () => {
    expect(hasLegacySource(services)).toBe(false)
    expect(hasLegacySource(page)).toBe(false)
    expect(services).not.toMatch(/\/message\/unread\/count\/[A-Za-z0-9_-]+['"]/)
  })

  it('③ 行已读判定消费后端 isRead，不使用 xconsumed', () => {
    expect(page).toContain("typeof row.isRead === 'boolean'")
    expect(page).toContain('return !row.isRead')
    expect(readsXconsumed(page)).toBe(false)
    expect(readsXconsumed(services)).toBe(false)
  })

  it('④ 标记已读按 conversationId 推进并覆盖会话多行', () => {
    expect(page).toContain('const conversationId = conversationIdOf(row)')
    expect(page).toContain('await messageApi.markConversationRead(conversationId)')
    expect(page).toContain('readIds.value = new Set([...readIds.value, conversationId])')
    expect(marksByMessageId(page)).toBe(false)
  })

  it('⑤ 本地乐观态与后端字段合并不互相覆盖：isRead 权威、重拉清空 readIds、-1 与打码约定保留', () => {
    expect(page).toContain('if (readIds.value.has(conversationIdOf(row))) return false')
    expect(page).toContain('readIds.value = new Set()')
    expect(page).toContain('const unreadTotal = ref(-1)')
    expect(page).toContain('unreadTotal.value = -1')
    expect(page).toContain('maskPii(row.sender)')
    expect(page).toContain('row.title ?? row.subject ?? row.content ?? row.id')
    expect(page).toContain('parseServerDate(raw)')
  })

  it('反证①：把旧 currentperson 端点塞回去，② 的守卫必须失守', () => {
    const mutated = services.replace(INBOX_LIST, '/message/assemble/communicate/instant/list/currentperson/count/')
    expect(mutated).not.toBe(services)
    expect(hasLegacySource(mutated)).toBe(true)
  })

  it('反证②：用 xconsumed 判已读时，③ 的守卫必须失守', () => {
    const mutated = page.replace("typeof row.isRead === 'boolean'", "row.xconsumed === false")
    expect(mutated).not.toBe(page)
    expect(readsXconsumed(mutated)).toBe(true)
  })

  it('反证③：页面改回按消息 id 标记时，④ 的守卫必须失守', () => {
    const mutated = page.replace('markConversationRead(conversationId)', 'markRead(id)')
    expect(mutated).not.toBe(page)
    expect(marksByMessageId(mutated)).toBe(true)
  })
})
