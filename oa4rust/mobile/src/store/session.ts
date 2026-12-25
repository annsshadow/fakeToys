// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 移动端会话存储（pinia）。
 * 与桌面端 @oa4rust/sdk 的 session 语义对齐：init 时拉取 /who 恢复会话，
 * 401 由传输层的 refresh + 认证失败回调驱动本地登出。
 */

import type { OAUser } from '@oa4rust/core'
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { authApi } from '@/services'
import { setAuthenticationFailureHandler } from '@/services/http'

function isAuthenticatedUser(user: OAUser | null | undefined): user is OAUser {
  return Boolean(user?.unique)
}

export const useSessionStore = defineStore('mobile-session', () => {
  const user = ref<OAUser | null>(null)
  const loading = ref(false)
  const initialized = ref(false)
  // 代际令牌：force init 发起新 /who 读取时递增，旧代响应晚到不得覆盖新身份（对齐桌面 R172）。
  let initTicket = 0

  setAuthenticationFailureHandler(() => {
    user.value = null
    initialized.value = true
  })

  async function restoreCurrentUser(ticket: number): Promise<void> {
    try {
      const resp = await authApi.who()
      const raw = resp.data as (OAUser & { roleList?: unknown; mail?: unknown }) | null
      const normalized = isAuthenticatedUser(raw)
        ? {
            ...raw,
            roles: Array.isArray(raw.roleList)
              ? raw.roleList.filter((role: unknown): role is string => typeof role === 'string')
              : [],
            // R127 后 who() 从 auth_person.email 真列返回 email；mail 仅用于兼容列（常见空串）。
            // 空串按缺失处理：真列优先，缺失时回退兼容列，两列皆空则 undefined（不把空串当有效邮箱）。
            email:
              typeof raw.email === 'string' && raw.email
                ? raw.email
                : typeof raw.mail === 'string' && raw.mail
                  ? raw.mail
                  : undefined,
          }
        : null
      // topUnitList（顶级单位）与 OAUser.groups（群组/部门）语义不等价，按 R16c 诚实降级不映射。
      if (ticket === initTicket) user.value = normalized
    } catch {
      if (ticket === initTicket) user.value = null
    }
  }

  // 在途普通 init 合并：多个页面 onShow 同时触发只打一次 /who。
  // force 不复用在途请求（身份已变，旧响应可能把新身份覆盖回去）。
  let pendingInit: Promise<void> | null = null

  async function init(force = false): Promise<void> {
    if (initialized.value && !force) return
    if (!force && pendingInit) return pendingInit
    const ticket = ++initTicket
    loading.value = true
    const task = restoreCurrentUser(ticket).finally(() => {
      // 只有当前代才收尾：被 force 取代的旧请求后完成不得提前解锁或覆盖状态。
      if (ticket === initTicket) {
        loading.value = false
        initialized.value = true
      }
      // force 发起的新代不会覆盖 pendingInit；旧代完成后自行清理。
      if (pendingInit === task) pendingInit = null
    })
    if (!force) pendingInit = task
    return task
  }

  /** 服务端登录错误 → 用户可读中文（未知错误原样透出，不吞）。与桌面 SDK 同口径。 */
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
    try {
      await authApi.login({ credential, password, captchaId, captchaAnswer })
    } catch (e) {
      // 错误信封已被 http.ts 拦截成 ApiError(message)；这里只做文案映射，
      // 网络/HTTP 错误保持原样，避免掩盖真实故障。
      if (e instanceof Error && e.message) throw new Error(loginErrorMessage(e.message))
      throw e
    }
    await init(true)
    if (!user.value) throw new Error('Login did not create a session')
    return user.value
  }

  async function logout(): Promise<void> {
    try {
      await authApi.logout()
    } catch {
      // 本地会话无论如何都会结束；服务端调用失败不阻塞清除本地用户。
    } finally {
      user.value = null
      initialized.value = true
    }
  }

  async function refresh(): Promise<void> {
    await authApi.refresh()
    await init(true)
  }

  const isAuthenticated = computed(() => isAuthenticatedUser(user.value))

  return {
    user,
    loading,
    initialized,
    isAuthenticated,
    init,
    login,
    logout,
    refresh,
  }
})

export function useSession(): ReturnType<typeof useSessionStore> {
  return useSessionStore()
}
