// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 页面状态的 URL 镜像（深链 / 刷新 / 后退保持，t121）
 *
 * 为什么不是每页直接调 useSearchParams：本仓页面测试都是**不带 Router** 独立
 * 渲染页面组件的（数百个 render(<Page />)），直接调 useSearchParams 会在
 * Router 外抛错，等于为了一个可选的增强把所有旧测试装置都推翻。这里用
 * useInRouterContext 判一次：在路由里才接真 URL，路由外给空实现（读写皆
 * no-op），页面代码只认这份小接口，测试一行不用改。
 *
 * 约定：页面把 URL 当**唯一权威**之一来同步（后退/前进/手改地址栏都会回到
 * state），用户主动操作时 push 一条历史（dataset/page 这类可后退的视图切换），
 * 程序性纠正（首份文件自动选中、页码越界回 clamp）用 replace，不污染历史。
 *
 * Provider 在 components/UrlStateProvider.tsx（本文件只放 hook/类型/工具，
 * 满足 react-refresh 的「一个文件只导出组件或只导出非组件」）。
 */
import { createContext, useContext } from 'react'

export interface UrlStateApi {
  /** 是否真的连着 URL（路由外为 false，get 恒 null、set/back 是 no-op） */
  active: boolean
  get: (key: string) => string | null
  /**
   * 合并写：值为 null / '' 的键删掉；默认 push 一条历史，replace 时原地替换。
   * state 随历史条目保存（后退/前进会带回来），用于标记「这条是页面自己 push 的」。
   */
  set: (
    patch: Record<string, string | number | null>,
    options?: { replace?: boolean; state?: unknown },
  ) => void
  /** 退回上一条历史（弹窗关闭时消费自己刚 push 的那条）；路由外 no-op */
  back: () => void
  /** 当前历史条目的 state（路由外为 null） */
  state: unknown
}

export const DETACHED_URL_STATE: UrlStateApi = {
  active: false,
  get: () => null,
  set: () => {},
  back: () => {},
  state: null,
}

export const UrlStateContext = createContext<UrlStateApi>(DETACHED_URL_STATE)

export const useUrlState = (): UrlStateApi => useContext(UrlStateContext)

/** 解析页码参数：只认 ≥1 的整数，其余（垃圾串 / 0 / 负数 / 小数）一律回到 1。 */
export const parsePageParam = (raw: string | null): number => {
  if (!raw) return 1
  const value = Number(raw)
  return Number.isInteger(value) && value >= 1 ? value : 1
}
