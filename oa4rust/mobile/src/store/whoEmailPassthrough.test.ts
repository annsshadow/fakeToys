// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * who() 邮箱列透传契约（t87）。
 * 后端 GET /authentication/who 同时返回 auth_person.email 真列（R127 起）与 O2OA 兼容列 mail。
 * 映射规则：真列优先、空串按缺失处理、真列缺失时回退 mail、两列皆空为 undefined。
 * 反证：映射若退回 raw.mail 单源，第一条「真列优先」必须失守；静态守卫同步锁住取值顺序。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const SESSION = readFileSync(resolve(import.meta.dirname, './session.ts'), 'utf8')

const mocked = vi.hoisted(() => ({ who: vi.fn() }))

vi.mock('@/services', () => ({
  authApi: {
    who: (...args: unknown[]) => mocked.who(...args),
    login: vi.fn(),
    logout: vi.fn(),
    refresh: vi.fn(),
  },
}))

vi.mock('@/services/http', () => ({
  setAuthenticationFailureHandler: () => {},
}))

import { useSession } from './session'

/** 与后端 who() 真实列名一致；email 为真列，mail 为 O2OA 兼容列。 */
function whoPayload(overrides: Record<string, unknown> = {}) {
  return {
    id: 'person-admin',
    unique: 'admin',
    name: 'admin',
    mobile: '13900000123',
    ...overrides,
  }
}

function ok<T>(data: T) {
  return Promise.resolve({ success: true, data })
}

beforeEach(() => {
  setActivePinia(createPinia())
  mocked.who.mockReset()
})

describe('who() 邮箱列映射（真列优先、回退兼容列）', () => {
  it('email 真列有值、mail 为空串 → 取真列', async () => {
    mocked.who.mockReturnValue(ok(whoPayload({ email: 't83@example.com', mail: '' })))
    const session = useSession()
    await session.init()
    expect(session.user?.email).toBe('t83@example.com')
  })

  it('email 为空串、mail 有值 → 回退取 mail', async () => {
    mocked.who.mockReturnValue(ok(whoPayload({ email: '', mail: 'admin@example.test' })))
    const session = useSession()
    await session.init()
    expect(session.user?.email).toBe('admin@example.test')
  })

  it('两列都空 → undefined（不是空串），非字符串同样按缺失处理', async () => {
    mocked.who.mockReturnValue(ok(whoPayload({ email: '', mail: '' })))
    const session = useSession()
    await session.init()
    expect(session.user?.email).toBeUndefined()

    mocked.who.mockReturnValue(ok(whoPayload({ email: null, mail: 42 })))
    await session.init(true)
    expect(session.user?.email).toBeUndefined()
  })

  it('反证：映射必须读取 raw.email 且先于 raw.mail，不得退回 mail 单源', () => {
    const start = SESSION.indexOf('email:')
    expect(start).toBeGreaterThanOrEqual(0)
    const mapping = SESSION.slice(start, start + 400)
    expect(mapping).toContain('raw.email')
    expect(mapping.indexOf('raw.email')).toBeLessThan(mapping.indexOf('raw.mail'))
    // 旧单源写法若回归，本断言与其上第一条运行时用例同时失守。
    expect(mapping).not.toMatch(/email:\s*typeof raw\.mail === 'string' \? raw\.mail : undefined/)
  })
})
