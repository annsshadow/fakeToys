// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const root = resolve(__dirname, '..')

describe('C15 邮件闭环与每日/周常复用', () => {
  it('注册终局与邮件页，且不改首页既有菜单', () => {
    const pages = readFileSync(resolve(root, 'pages.json'), 'utf8')
    expect(pages).toContain('"path": "pages/endgame/endgame"')
    expect(pages).toContain('"path": "pages/mail/mail"')

    const index = readFileSync(resolve(root, 'pages/index/index.vue'), 'utf8')
    // 首页 9+6 入口由 a11y 契约守卫；C15 不改它们。
    expect(index).toContain("path: '/subPackages/extra/pages/verify/verify', label: '验真'")
    expect(index).not.toContain("path: '/subPackages/extra/pages/mail/mail'")
  })

  it('邮件页在分包里，且首页 preloadRule 预载该分包', () => {
    // t537：mail 移入 subPackages/extra；首页预载避免首进邮件页白屏。
    // 没有 preloadRule 时分包仍可打开，只是首次进入要等下载——这里断言的是意图。
    const pages = JSON.parse(readFileSync(resolve(root, 'pages.json'), 'utf8'))
    const extra = (pages.subPackages ?? []).find((p: { root: string }) => p.root === 'subPackages/extra')
    expect(extra).toBeTruthy()
    expect(extra.pages.map((p: { path: string }) => p.path)).toContain('pages/mail/mail')
    const rule = pages.preloadRule?.['pages/index/index']
    expect(rule).toBeTruthy()
    expect(rule.packages).toContain('subPackages/extra')
  })

  it('客户端只有一条邮件 API 出口且都带用户鉴权上下文', () => {
    const client = readFileSync(resolve(root, 'api/client.ts'), 'utf8')
    expect(client).toContain("export function fetchMails()")
    expect(client).toContain("request<{ items: MailItem[] }>('/mail')")
    expect(client).toContain("export function claimMail(mailId: number)")
    expect(client).toContain("`/mail/${mailId}/claim`, { method: 'POST' }")
  })

  it('邮件页使用 C13 事件白名单上报，失败只记录原因供重试、不额外上报', () => {
    const mail = readFileSync(resolve(root, 'subPackages/extra/pages/mail/mail.vue'), 'utf8')
    expect(mail).toContain("track('page_view', { page: 'mail' })")
    expect(mail).toContain("track('signin', {")
    // t971：失败分支保留原因给错误卡重试，但不得新增 track 上报（C13 白名单）。
    expect(mail).toContain('} catch (e) {')
    expect(mail).toContain("loadError.value = (e as Error)?.message")
    expect(mail.match(/track\(/g)).toHaveLength(2)
  })

  it('服务端不新增 scope，复用 periodStart 的日/周机制', () => {
    const game = readFileSync(resolve(root, '../../server/internal/service/game.go'), 'utf8')
    expect(game).toContain('func periodStart')
    expect(game).toContain('case "weekly":')
    expect(game).toContain('case "achievement":')
    expect(game).toContain('businessLocation')
  })
})
