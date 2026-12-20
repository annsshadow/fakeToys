// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 页面源码位置（t539）。
 *
 * 分包迁移后页面不再都在 `src/pages/`。测试如果硬编码 `pages/<name>/<name>.vue`，
 * 迁移时要逐个文件改；集中在这里后，后续批次只维护 MOVED_PAGES 一处。
 */
export const MOVED_PAGES = new Set([
  'mail',
  'rank',
  'skins',
  'verify',
  'endgame',
  'signin',
  'mastery',
  'shop',
  'announcements',
  'gems',
  'enemies',
  'skills',
])

/** t881：share 已从 extra 拆到独立分包（外部分享落地，不该拖着整个 extra 下载）。 */
const INDEPENDENT_PAGES = new Set(['share'])

/** 相对 `src` 的页面源码路径，例如 `pages/rank/rank.vue`。 */
export function pageSourcePath(name: string): string {
  if (INDEPENDENT_PAGES.has(name)) return `subPackages/share/pages/${name}/${name}.vue`
  return MOVED_PAGES.has(name)
    ? `subPackages/extra/pages/${name}/${name}.vue`
    : `pages/${name}/${name}.vue`
}
