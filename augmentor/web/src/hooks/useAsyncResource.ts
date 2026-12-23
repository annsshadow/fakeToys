// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 只读取数的结果信封（t241：A 模式）
 *
 * 面向「旧数据仍有意义」的只读汇总（Dashboard 四源、System 向量库 / 备份列表）：
 * - 首载失败：data 仍为 null，error 非空 ⇒ 页面渲染错误面 + 重试，绝不显示 0 或 '-'；
 * - 刷新失败：data 保留，error 非空，lastOkAt 停在上一次成功时刻 ⇒ 页面继续展示旧读数，
 *   但必须标明「显示的是上次读数」并给重试；
 * - 只有成功才更新 data 与 lastOkAt；并发请求只有最后一发能落地（序号守卫）。
 *
 * 动作面（B 模式：失败清空结果、结果与本次输入绑定）不走这个钩子。
 */
import { useCallback, useEffect, useRef, useState } from 'react'
import { apiErrorDetail } from '../services/api'

export interface AsyncResource<T> {
  /** 最近一次成功拿到的数据；从未成功过为 null */
  data: T | null
  /** 是否有请求在途（刷新时 data 仍保留） */
  loading: boolean
  /** 最近一次取数失败的错误文案（成功即清空）；非空且 data 非空即 stale */
  error: string | null
  /** 最近一次成功的时刻（毫秒时间戳）；从未成功过为 null */
  lastOkAt: number | null
  /** 旧读数仍在展示，但最近一次刷新失败 ⇒ 页面必须明标「上次读数」 */
  stale: boolean
  /** 重新取数；成功返回新数据，失败返回 null（错误已进 state 并可选回调） */
  run: () => Promise<T | null>
}

export interface UseAsyncResourceOptions {
  /** 取数失败时的兜底文案（apiErrorDetail 的第一段） */
  failText?: string
  /** 失败回调（例如保留原有 toast）；错误面只由页面渲染，不靠回调 */
  onError?: (detail: string) => void
  /** 挂载即取数，默认 true */
  autoLoad?: boolean
}

interface Envelope<T> {
  data: T | null
  loading: boolean
  error: string | null
  lastOkAt: number | null
}

export function useAsyncResource<T>(
  loader: () => Promise<T>,
  options: UseAsyncResourceOptions = {},
): AsyncResource<T> {
  const { failText = '加载失败', onError, autoLoad = true } = options
  // loader / 回调 / 文案进 ref：run 的身份保持稳定（它可作 effect 依赖、可传给事件处理）
  const loaderRef = useRef(loader)
  loaderRef.current = loader
  const failTextRef = useRef(failText)
  failTextRef.current = failText
  const onErrorRef = useRef(onError)
  onErrorRef.current = onError

  const [state, setState] = useState<Envelope<T>>({
    data: null,
    loading: autoLoad,
    error: null,
    lastOkAt: null,
  })
  const seqRef = useRef(0)

  const run = useCallback(async (): Promise<T | null> => {
    const seq = ++seqRef.current
    setState((prev) => ({ ...prev, loading: true }))
    try {
      const data = await loaderRef.current()
      if (seq !== seqRef.current) return null
      setState({ data, loading: false, error: null, lastOkAt: Date.now() })
      return data
    } catch (err) {
      if (seq !== seqRef.current) return null
      const detail = apiErrorDetail(err, failTextRef.current)
      setState((prev) => ({ ...prev, loading: false, error: detail }))
      onErrorRef.current?.(detail)
      return null
    }
  }, [])

  useEffect(() => {
    if (autoLoad) void run()
  }, [autoLoad, run])

  return {
    data: state.data,
    loading: state.loading,
    error: state.error,
    lastOkAt: state.lastOkAt,
    stale: state.data !== null && state.error !== null,
    run,
  }
}
