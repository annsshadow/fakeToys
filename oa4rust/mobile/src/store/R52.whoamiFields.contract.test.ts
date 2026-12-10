// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R52（t189）行为级契约：whoami 字段错配修复。
 * 后端 GET /authentication/who 返回 roleList/mail/mobile/unique/id/name；
 * R127 后 whoami 亦从 DDL 001_create_auth_tables.sql:9 email 真列返回 email 真值，
 * mobile session.restoreCurrentUser 以 email 真列为先、空串按缺失，缺失才回退 mail 兼容列，两列皆空为 undefined。
 * roles/groups 仍需归一化映射以恢复被 roles 恒空吞掉的管理员只读系统概览。
 * topUnitList→groups 语义不等价，按 R16c 诚实降级不映射、禁造假。
 * mock 不含 email/roles/groups（保持 mobile 由 mail 降级的运行时断言有效）；运行时活断言；
 * 字段按名；只读边界；反向变异必红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const SESSION = readFileSync(resolve(import.meta.dirname, './session.ts'), 'utf8')
const MINE = readFileSync(resolve(import.meta.dirname, '../pages/mine/mine.vue'), 'utf8')
const AUTH_LIB = readFileSync(resolve(import.meta.dirname, '../../../backend/crates/auth/src/lib.rs'), 'utf8')

const mocked = vi.hoisted(() => ({
  who: vi.fn(),
  authFailureHandler: null as (() => void) | null,
}))

vi.mock('@/services', () => ({
  authApi: {
    who: (...args: unknown[]) => mocked.who(...args),
    login: vi.fn(),
    logout: vi.fn(),
    refresh: vi.fn(),
  },
}))

vi.mock('@/services/http', () => ({
  setAuthenticationFailureHandler: (fn: (() => void) | null) => {
    mocked.authFailureHandler = fn
  },
}))

import { useSession } from './session'

/** 与后端 auth/lib.rs who() 返回列名严格一致；禁塞 email/roles/groups 自证。 */
function realWhoPayload(overrides: Record<string, unknown> = {}) {
  return {
    id: 'p-1',
    unique: 'admin-user',
    name: '管理员',
    mobile: '13800000000',
    mail: 'admin@example.test',
    roleList: ['admin', 'reviewer'],
    topUnitList: [],
    tokenType: 'user',
    ...overrides,
  }
}

function ok<T>(data: T) {
  return Promise.resolve({ success: true, data })
}

beforeEach(() => {
  setActivePinia(createPinia())
  mocked.who.mockReset()
  mocked.authFailureHandler = null
})

describe('R52 whoami 字段错配修复（运行时活断言）', () => {
  it('mock 对齐真实 who() 形状：只塞 roleList/mail，禁塞 email/roles/groups 自证', () => {
    const payload = realWhoPayload()
    expect(payload).toHaveProperty('roleList')
    expect(payload).toHaveProperty('mail')
    expect(payload).not.toHaveProperty('email')
    expect(payload).not.toHaveProperty('roles')
    expect(payload).not.toHaveProperty('groups')
    // 后端确实返回这些列；R127 后 whoami 亦从 DDL 001:9 email 真列注入 email 真值
    expect(AUTH_LIB).toContain('"roleList"')
    expect(AUTH_LIB).toContain('"mail"')
    expect(AUTH_LIB).toContain('"topUnitList"')
    // email 来自 DDL 001_create_auth_tables.sql:9 auth_person.email 真列（对照 login :229/:243）
    // mail 空串保留用于 O2OA 对齐；mobile 真列优先、空串按缺失回退 mail（t87）
    expect(AUTH_LIB).toMatch(/map\.insert\(\s*"email"/)
  })

  it('映射后 O2User.roles/email 真恢复，mobile/unique/name 原样保留', async () => {
    mocked.who.mockReturnValue(ok(realWhoPayload()))
    const session = useSession()
    await session.init()
    expect(session.user).not.toBeNull()
    expect(session.user?.unique).toBe('admin-user')
    expect(session.user?.name).toBe('管理员')
    expect(session.user?.mobile).toBe('13800000000')
    expect(session.user?.email).toBe('admin@example.test')
    expect(session.user?.roles).toEqual(['admin', 'reviewer'])
  })

  it('管理员角色恢复后 systemOverview 判定成立，且只读边界不破', async () => {
    mocked.who.mockReturnValue(ok(realWhoPayload()))
    const session = useSession()
    await session.init()
    const roles: string[] = Array.isArray(session.user?.roles) ? session.user.roles : []
    expect(roles.some((r: string) => typeof r === 'string' && r.toLowerCase() === 'admin')).toBe(true)
    // mine 概览只读边界：仅展开/收起 + 只读提示；无写操作/设计器跳转
    const c = MINE.indexOf('aria-label="系统概览"')
    expect(c).toBeGreaterThanOrEqual(0)
    const overview = MINE.slice(c, MINE.indexOf('</template>'))
    expect(overview).toContain('overviewOpen = !overviewOpen')
    expect(overview).toContain('只读概览')
    expect(overview).not.toMatch(/navigateTo|reLaunch|redirectTo/)
    expect(overview).not.toContain('@tap="go')
  })

  it('topUnitList→groups 语义不等价：诚实降级不映射，禁从顶级单位伪造群组', async () => {
    mocked.who.mockReturnValue(ok(realWhoPayload({ topUnitList: [{ id: 'u1', name: '顶级单位' }] })))
    const session = useSession()
    await session.init()
    expect(session.user?.groups).toBeUndefined()
  })

  it('mail 恒空且无 email 真列时 email 为 undefined 非空串（空串按缺失），roleList 非数组时 roles 安全降级为空数组', async () => {
    mocked.who.mockReturnValue(ok(realWhoPayload({ mail: '', roleList: null })))
    const session = useSession()
    await session.init()
    expect(session.user?.email).toBeUndefined()
    expect(session.user?.roles).toEqual([])
  })

  it('字段按名取值守卫：session 归一映射锚点 + R12 字段名守卫不破', () => {
    expect(SESSION).toContain('roleList')
    expect(SESSION).toContain('mail')
    expect(SESSION).not.toMatch(/\.split\(' · '\)/)
    expect(SESSION).not.toContain('parts[0]')
    expect(SESSION).not.toContain('parts[1]')
    expect(MINE).toContain('session.user?.email')
    expect(MINE).toContain('session.user?.mobile')
    expect(MINE).toContain('groups.join')
  })
})
