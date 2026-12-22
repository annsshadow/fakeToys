// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { OAUser, SessionState } from '@oa4rust/core'
import { AuthenticationError, api, extractErrorMessage } from '@oa4rust/core'
import { defineStore } from 'pinia'
import { computed, readonly, ref } from 'vue'

const LEGACY_STORAGE_KEYS = ['oa4rust_session']
let initPromise: Promise<void> | null = null
let initTicket = 0
let legacyStorageCleared = false

function clearLegacyStorage(): void {
  if (legacyStorageCleared) return
  legacyStorageCleared = true
  for (const name of ['localStorage', 'sessionStorage'] as const) {
    let storage: Storage | undefined
    try {
      storage = globalThis[name]
    } catch {
      continue
    }
    for (const key of LEGACY_STORAGE_KEYS) storage?.removeItem(key)
  }
}

function isAuthenticatedUser(user: OAUser | null | undefined): user is OAUser {
  return Boolean(user?.unique)
}

// whoami 的 roleList 可能是字符串数组，也可能是 {name} 对象数组；统一成 string[]。
// 只映射真实角色名，空值/异常形状一律收敛为空数组（fail-closed）。
function normalizeRoles(roleList: unknown): string[] {
  if (!Array.isArray(roleList)) return []
  return roleList
    .map((role) => (typeof role === 'string' ? role : (role as { name?: unknown })?.name))
    .filter((name): name is string => typeof name === 'string')
}

export const useSessionStore = defineStore('session', () => {
  const state = ref<SessionState>({
    user: null,
    loading: false,
    initialized: false,
    systemUninitialized: false,
  })
  api.setAuthenticationFailureHandler(() => {
    state.value.user = null
    state.value.initialized = true
  })

  async function restoreCurrentUser(ticket: number): Promise<void> {
    try {
      const resp = await api.get<OAUser & { roleList?: unknown }>('/authentication/who', {
        requireAuth: false,
      })
      // 旧请求（被 force 取代）即使后返回，也不得覆盖新身份。
      if (ticket === initTicket) {
        const user = isAuthenticatedUser(resp.data) ? resp.data : null
        if (user) user.roles = normalizeRoles(resp.data.roleList)
        state.value.user = user
      }
    } catch {
      if (ticket === initTicket) state.value.user = null
    }
  }

  async function init(force = false): Promise<void> {
    clearLegacyStorage()
    if (state.value.initialized && !force && !initPromise) return
    // force 表示身份已变（登录/SSO/OAuth/切用户/刷新）：必须发起新的 who 读取，
    // 不能复用身份变更前发起的 in-flight 普通 init()，否则会拿到旧身份。
    if (initPromise && !force) return await initPromise
    const ticket = ++initTicket
    state.value.loading = true
    const current = restoreCurrentUser(ticket).finally(() => {
      // 只有当前这次才收尾：被 force 取代的旧请求后完成时既不能覆盖身份，
      // 也不能提前解锁 loading 或清掉新的强制请求。
      if (ticket === initTicket) {
        state.value.loading = false
        state.value.initialized = true
        initPromise = null
      }
    })
    initPromise = current
    await current
  }

  /** 服务端登录错误 → 用户可读中文（未知错误原样透出，不吞）。 */
  function loginErrorMessage(serverError: string): string {
    const e = serverError.toLowerCase()
    if (e.includes('invalid credentials')) return '账号或密码错误'
    if (e.includes('captcha')) return '验证码错误或已过期'
    return serverError
  }

  async function login(
    credential: string,
    password: string,
    captchaId?: string,
    captchaAnswer?: string,
  ): Promise<OAUser> {
    const resp = await api.post<any>(
      '/authentication/login',
      { credential, password, captchaId, captchaAnswer },
      { requireAuth: false },
    )
    // 错误信封可能是 ActionResult 错误信封（type:'error' + message，无 error 字段）
    // 或旧后端的顶层 error/data.error，故两者都读；message 优先。
    const envelopeError = extractErrorMessage(resp) || extractErrorMessage(resp?.data)
    const legacyError = String((resp as any)?.error ?? resp?.data?.error ?? '').trim()
    const serverError = envelopeError || legacyError
    if (serverError) throw new AuthenticationError(loginErrorMessage(serverError))
    await init(true)
    if (!state.value.user) throw new AuthenticationError('Login did not create a session')
    return state.value.user
  }

  async function logout(): Promise<void> {
    try {
      await api.post('/authentication/logout', null, {
        requireAuth: false,
        discardResponse: true,
      })
    } catch {
      // The local session is ending regardless; a failed server-side call must not
      // block clearing the local user or surface an error to the caller.
    } finally {
      state.value.user = null
      state.value.initialized = true
    }
  }

  async function refresh(): Promise<void> {
    await api.refreshSession()
    await init(true)
  }

  async function switchUser(targetUnique: string): Promise<OAUser> {
    await api.post('/authentication/switchuser', { targetUnique }, { discardResponse: true })
    await init(true)
    if (!state.value.user) throw new AuthenticationError('User switch did not create a session')
    return state.value.user
  }

  // Pinia setup stores snapshot object-literal getters at setup time; a computed
  // ref stays live so the router guard and views see current auth state.
  const isAuthenticated = computed(() => isAuthenticatedUser(state.value.user))

  return {
    state: readonly(state),
    isAuthenticated,
    init,
    login,
    logout,
    refresh,
    switchUser,
  }
})

export function useSession() {
  return useSessionStore()
}
