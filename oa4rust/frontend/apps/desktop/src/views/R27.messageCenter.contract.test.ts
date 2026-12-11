// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R27 PC 消息中心视图契约：/workbench/messages 权威 component。
 * 两分区叙事：待阅概览 → 消息列表；去即时通讯分区已裁撤；门面真消费、字段按名、四态诚实。
 * R6-F1 禁死控件、R11-F1 禁位置拆分、R15/R16c 禁错域伪造、R24-F1 四态链严格相邻。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'MessageCenterView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const FACADE_SRC = readFileSync(FACADE, 'utf8')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')
const tpl = () => {
  const text = src()
  return text.slice(text.indexOf('<template>'), text.lastIndexOf('</template>'))
}

const A_OPEN = '<section class="o2-card unread-section" role="region" aria-label="待阅概览">'
const B_OPEN = '<section class="o2-card list-section" role="region" aria-label="消息列表">'

function between(start: string, end: string): string {
  const text = tpl()
  const i = text.indexOf(start)
  const j = text.indexOf(end, i + start.length)
  if (i < 0) throw new Error('missing start anchor: ' + start)
  if (j < 0) throw new Error('missing end anchor: ' + end)
  if (j <= i) throw new Error('anchor order wrong: ' + start + ' / ' + end)
  return text.slice(i, j)
}
const overview = () => between(A_OPEN, B_OPEN)
const listing = () => tpl().slice(tpl().indexOf(B_OPEN))

const calls: Array<{ verb: string; path: string }> = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string, _b?: unknown) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string, _b?: unknown) => { calls.push({ verb: 'put', path }); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
  },
  useSession: () => ({ state: { value: { user: { unique: 'current-user' } } } }),
}))
beforeEach(() => { calls.length = 0 })

describe('R27 PC 消息中心视图：两分区 + 门面真消费 + 字段按名 + 四态诚实', () => {
  it('1 两区块 role=region+aria-label 顺序正确（待阅概览→消息列表），去即时通讯分区已裁撤', () => {
    expect(has(), '消息中心视图必须存在').toBe(true)
    const text = tpl()
    const i = text.indexOf(A_OPEN)
    const j = text.indexOf(B_OPEN)
    expect(i, '待阅概览分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(j, '消息列表分区缺 role=region/aria-label 或 class 不符').toBeGreaterThanOrEqual(0)
    expect(i).toBeLessThan(j)
    expect(text, '视图根 testid 缺失').toContain('data-testid="message-center-view"')
    expect(text, '去即时通讯分区已裁撤').not.toContain('im-section')
    expect(text, 'IM 路由入口已裁撤').not.toContain('to="/im"')
    expect(src(), '完整会话入口文案已裁撤').not.toContain('去即时通讯')
  })

  it('2 待阅概览按名消费未读数与近期消息，字段按名无位置拆分（R11-F1）', () => {
    expect(has()).toBe(true)
    const text = src()
    const a = overview()
    expect(a, '概览未展示未读数').toContain('unreadValue')
    expect(a, '无值须诚实占位').toContain('—')
    expect(a, '概览未渲染通知摘要').toContain('noticeItems')
    expect(text, '未定义按名 noticeText').toMatch(/function noticeText\(item: unknown\): string/)
    expect(text, '字段未按名 title/content/text/subject/id 取值').toMatch(/row\.title\s*\?\?\s*row\.content\s*\?\?\s*row\.text\s*\?\?\s*row\.subject\s*\?\?\s*String\(row\.id/)
    expect(text, '禁 split 位置拆分').not.toMatch(/\.split\(/)
    expect(text, '禁 parts[n] 位置拆分').not.toMatch(/parts\[\d+\]/)
  })

  it('3 main.ts 路由权威 component，裁撤页与旧别名彻底删除，login 兜底保留', () => {
    expect(MAIN_TS, 'messages 路由未改 component').toMatch(/path: '\/workbench\/messages',\s*name: 'MessageCenterView',\s*component: \(\) => import\('\.\/views\/MessageCenterView\.vue'\),\s*meta: \{ title: '消息与通知' \}/)
    expect(MAIN_TS, 'messages 路由仍为 redirect').not.toMatch(/path: '\/workbench\/messages',\s*redirect:/)
    expect(MAIN_TS, 'IMChat 非 OA 路由已裁撤').not.toContain('IMChat')
    expect(existsSync(resolve(VDIR, 'IMChat.vue')), 'IMChat 视图已删').toBe(false)
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '仅 AppShellHome 与 login 兜底两处合法 redirect').toEqual(['/login', '/workbench/today'])
  })

  it('4 门面真消费：unreadCount/listRecentMessages 命中已注册端点，size 真消费禁字面与伪造', async () => {
    expect(has()).toBe(true)
    const text = src()
    expect(text, '未导入 workbenchService').toContain('workbenchService')
    expect(text, '未调用 unreadCount').toMatch(/workbenchService\.unreadCount\(\)/)
    expect(text, '未以 size.value 调 listRecentMessages').toMatch(/workbenchService\.listRecentMessages\(size\.value\)/)
    expect(tpl(), '条数选择器未 v-model 绑定 size').toMatch(/v-model\.number="size"/)
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
    expect(text, '禁伪造消息 id').not.toMatch(/msg-\d+|view-\d+|im-\d+/)
    expect(FACADE_SRC, '门面 unreadCount 必须保留且走动态当前人').toMatch(/unreadCount:\s*\(consume\??:\s*string\)/)
    expect(FACADE_SRC, '未读数不得硬编码消费组 im').not.toContain("count/${im}")
    expect(FACADE_SRC, '门面 listRecentMessages 被改').toContain('listRecentMessages: (count =')
    expect(FACADE_SRC, '门面不得新增字面 message 端点').not.toMatch(/api\.(get|post)\('\/api\/message/)
    const facade = await import(FACADE)
    const svc = facade.workbenchService as any
    await svc.unreadCount()
    expect(calls[0], '未读数接收件箱未读端点').toEqual({ verb: 'get', path: '/message/assemble/communicate/message/inbox/unread/count' })
    await svc.listRecentMessages(20)
    expect(calls[1]).toEqual({ verb: 'get', path: '/message/assemble/communicate/message/inbox/paging/1/size/20' })
  })

  it('5 消息列表四态严格相邻链 + 错误态重试 + 正常态 v-for（R24-F1）', () => {
    expect(has()).toBe(true)
    const text = src()
    const b = listing()
    const openings: Array<{ line: string; idx: number }> = []
    b.split('\n').forEach((line, idx) => {
      if (/v-if=|v-else-if=|v-else/.test(line)) openings.push({ line, idx })
    })
    expect(openings.length, '四态链条数不足').toBeGreaterThanOrEqual(4)
    expect(openings[0].line, '首态须 loading v-if').toContain('v-if=')
    expect(openings[0].line, 'loading 须 role=status').toContain('role="status"')
    expect(openings[1].line, '第二态须 error v-else-if').toContain('v-else-if=')
    expect(openings[1].line, 'error 须 role=alert').toContain('role="alert"')
    expect(openings[2].line, '第三态须 empty v-else-if').toContain('v-else-if=')
    expect(openings[2].line, 'empty 须 role=status').toContain('role="status"')
    expect(openings[3].line, '第四态须正常 v-else').toContain('v-else')
    expect(openings[1].idx, 'error 未紧随 loading').toBe(openings[0].idx + 1)
    expect(openings[2].idx, 'empty 未紧随 error').toBe(openings[1].idx + 1)
    expect(openings[3].idx, '正常态未紧随 empty').toBe(openings[2].idx + 1)
    expect(b, '缺加载态文案').toContain('加载中')
    expect(b, '缺空态文案').toMatch(/暂无/)
    expect(b, '正常态缺列表渲染').toContain('v-for')
    const errStart = b.indexOf('role="alert"')
    const errBlock = b.slice(errStart, b.indexOf('</div>', errStart))
    expect(errBlock, '错误态缺重试按钮').toMatch(/@click="reload"/)
    expect(text, 'reload 未真调用 invalidateQueries').toMatch(/function reload\(\)[^}]*invalidateQueries/)
    expect(text, '不得造假成功').not.toMatch(/操作成功|保存成功/)
  })

  it('6 门面导出与今日锚点零回归；刷新交互真消费', () => {
    expect(has()).toBe(true)
    const text = src()
    expect(text, '刷新未绑定 reload').toMatch(/@click="reload"/)
    expect(MAIN_TS, '今日概览卡片路由被破坏').toMatch(/path: '\/workbench\/today',\s*name: 'WorkbenchToday'/)
    expect(FACADE_SRC, '门面导出被破坏').toContain('export const workbenchService')
  })

  it('7 F-01 已读闭环：门面走真实 mark_read 端点，查看就地展开且无坏路由 href', async () => {
    expect(FACADE_SRC, '门面缺 markMessageRead').toMatch(/markMessageRead:\s*\(id:\s*string\)/)
    expect(FACADE_SRC, 'inbox/read 端点错').toContain("'/message/assemble/communicate/message/inbox/read'")
    const text = src()
    expect(text, '未调用门面 markMessageRead').toMatch(/workbenchService\.markMessageRead\(/)
    expect(text, '查看不得指向未注册详情路由').not.toMatch(/markReadPath|workbench\/messages\//)
    expect(tpl(), '查看应为就地按钮').toMatch(/<button[^>]*@click="openDetail\(row\)"/)
    expect(tpl(), '失败须 role=alert 真实错误').toMatch(/v-if="markReadError"[^>]*role="alert"/)
    const facade = await import(FACADE)
    await (facade.workbenchService as any).markMessageRead('m-7')
    expect(calls[0]).toEqual({ verb: 'post', path: '/message/assemble/communicate/message/inbox/read' })
  })
})
