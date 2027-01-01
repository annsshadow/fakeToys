// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/** 共享 GLASS 满档特效按需加载器的零依赖 JS 类型声明。 */
declare module '*shared-pc-theme/fx/loader.js' {
  export interface LoadPctFxOptions {
    document?: Document
    fxCss?: string
    uiCss?: string
    eager?: boolean
  }
  export function loadPctFx(options?: LoadPctFxOptions): Promise<boolean>
  export function disposePctFx(): void
  export default loadPctFx
}
