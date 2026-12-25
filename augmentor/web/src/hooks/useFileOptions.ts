// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 数据集文件列表的三态取数（t235）
 *
 * 6 个页面曾各抄一份 `getDataFiles().then(setX).catch(toast)`：没有 loading、
 * 没有持久错误、没有空态指引，首载失败时列表仍是 []，与「真的没有数据集」不可区分。
 * 这里统一成一份：loading / error / files 三态 + reload，页面只负责渲染。
 *
 * 约定：
 * - 挂起时不渲染空态也不渲染错误（由 FileOptionsStatus 保证）；
 * - 失败保留上一次成功拿到的列表（刷新失败不该把已选项清空），error 非空即表示
 *   最近一次取数失败；
 * - 序号守卫：并发 reload 只有最后一发的响应能落地（与 DataList / Export 同一口径）。
 */
import { useCallback, useEffect, useRef, useState } from 'react'
import { apiErrorDetail, getDataFiles } from '../services/api'
import type { DataFileInfo } from '../types/api'

export interface UseFileOptionsResult {
  /** 原始列表（带 size 等字段），DataManagement 一类需要用整条记录 */
  files: DataFileInfo[]
  /** 只要名字的下拉框直接用它 */
  names: string[]
  loading: boolean
  /** 最近一次取数的错误文案（成功即清空）；非空时页面必须显示持久错误而不是空态 */
  error: string | null
  reload: () => Promise<DataFileInfo[] | null>
}

export interface UseFileOptionsOptions {
  /** 取数失败时的兜底文案（apiErrorDetail 的第一段） */
  failText?: string
  /** 成功拿到一次列表后回调（DataManagement 用它维护默认选中 / 失效选中） */
  onLoaded?: (files: DataFileInfo[]) => void
  /** 挂载即取数，默认 true */
  autoLoad?: boolean
}

export function useFileOptions(options: UseFileOptionsOptions = {}): UseFileOptionsResult {
  const { failText = '加载文件列表失败', onLoaded, autoLoad = true } = options
  // 回调与文案进 ref：reload 的身份必须稳定（它进页面 effect 的依赖数组），
  // 而每次渲染传进来的都是新的箭头函数。
  const failTextRef = useRef(failText)
  failTextRef.current = failText
  const onLoadedRef = useRef(onLoaded)
  onLoadedRef.current = onLoaded

  const [files, setFiles] = useState<DataFileInfo[]>([])
  const [loading, setLoading] = useState(autoLoad)
  const [error, setError] = useState<string | null>(null)
  const seqRef = useRef(0)

  const reload = useCallback(async () => {
    const seq = ++seqRef.current
    setLoading(true)
    try {
      const result = await getDataFiles()
      if (seq !== seqRef.current) return null
      setFiles(result.files)
      setError(null)
      onLoadedRef.current?.(result.files)
      return result.files
    } catch (err) {
      if (seq === seqRef.current) setError(apiErrorDetail(err, failTextRef.current))
      return null
    } finally {
      if (seq === seqRef.current) setLoading(false)
    }
  }, [])

  useEffect(() => {
    if (autoLoad) void reload()
  }, [autoLoad, reload])

  return { files, names: files.map((f) => f.name), loading, error, reload }
}
