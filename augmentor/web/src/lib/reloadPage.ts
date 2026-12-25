// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 整页重载（t121）
 *
 * 单独成模块只为可测：jsdom 的 location 是 unforgeable 的，测试里没法替身
 * window.location.reload；把这一行抽出来，测试用 vi.mock 换掉本模块即可断言
 * 「重试按钮确实走了整页重载这条路」。真实重载行为由浏览器手测覆盖。
 */
export const reloadPage = (): void => {
  window.location.reload()
}
