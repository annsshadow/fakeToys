// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R2 兼容层：桌面契约继续从此路径导入五领域任务模型；
 * 单一数据源下沉到 @oa4rust/ui，避免 ui 包反向依赖 desktop。
 */
export {
  PC_DOMAINS,
  STUDIO_SUBPAGES,
  TARGET_IA_ROUTES,
  pcPrimaryNavGroups,
  studioNav,
} from '../../../../packages/ui/src/components/pcPrimaryNav'
export type { PcNavItem, PcNavGroup } from '../../../../packages/ui/src/components/pcPrimaryNav'

