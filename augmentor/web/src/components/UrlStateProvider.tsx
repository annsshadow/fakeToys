// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 把子树接到当前 URL 的查询串上（t121）。
 *
 * 不在 <Router> 下时原样透传：页面单测都是无 Router 渲染，零改动。
 * 在路由里时提供 hooks/useUrlState.ts 定义的小接口（读写查询参数、
 * 后退、读历史条目 state）。
 */
import { useCallback, useMemo, type ReactNode } from 'react'
import { useLocation, useNavigate, useSearchParams } from 'react-router-dom'
import { UrlStateContext, type UrlStateApi } from '../hooks/useUrlState'

export function UrlStateProvider({ children }: { children: ReactNode }) {
  const [params, setParams] = useSearchParams()
  const navigate = useNavigate()
  const location = useLocation()

  const get = useCallback((key: string) => params.get(key), [params])
  const back = useCallback(() => navigate(-1), [navigate])
  const set = useCallback(
    (
      patch: Record<string, string | number | null>,
      options?: { replace?: boolean; state?: unknown },
    ) => {
      setParams(
        (prev) => {
          const next = new URLSearchParams(prev)
          for (const [key, value] of Object.entries(patch)) {
            if (value === null || value === '') next.delete(key)
            else next.set(key, String(value))
          }
          return next
        },
        {
          replace: options?.replace,
          ...(options && 'state' in options ? { state: options.state } : {}),
        },
      )
    },
    [setParams],
  )
  const api = useMemo<UrlStateApi>(
    () => ({ active: true, get, set, back, state: location.state }),
    [get, set, back, location.state],
  )
  return <UrlStateContext.Provider value={api}>{children}</UrlStateContext.Provider>
}
