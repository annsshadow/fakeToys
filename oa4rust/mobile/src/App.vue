<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
// uni-app 应用级生命周期组件（无渲染内容）。
import { onLaunch } from '@dcloudio/uni-app'

const THEME_KEY = 'oa_theme'
const THEME_EVENT = 'oa-theme-change'
let currentTheme: 'dark' | 'light' = 'light'

/** uni 规范：frontColor 只接受小写六位 '#ffffff' / '#000000'。 */
const NAV_BAR_COLORS = {
  light: { frontColor: '#000000', backgroundColor: '#ffffff' },
  dark: { frontColor: '#ffffff', backgroundColor: '#080b12' },
}
/** 目标背景的 computed 形态：判断同一个 head 的内联样式是否又被重置。 */
const NAV_BAR_BACKGROUND = { light: 'rgb(255, 255, 255)', dark: 'rgb(8, 11, 18)' }

let lastNavTheme: 'dark' | 'light' | null = null
let lastNavHead: Element | null = null
// 同一个 head 最多补救一次：平台不支持时调用会静默无效，若无上限地按「背景不一致」重试，
// MutationObserver 会随 DOM 变更无限重入。
let navRetryBudget = 0

/**
 * 主题只挂全局容器：<html> 与每个 uni-page-body（page 选择器声明所在元素）。
 * 旧别名在 page 选择器上已做值替换，必须由同层的 [data-theme='dark'] 覆写才能生效。
 */
function applyTheme(theme: unknown): void {
  if (typeof document === 'undefined') return
  currentTheme = theme === 'dark' ? 'dark' : 'light'
  document.documentElement.dataset.theme = currentTheme
  document.querySelectorAll('uni-page-body').forEach((el) => {
    if ((el as HTMLElement).dataset.theme !== currentTheme) (el as HTMLElement).dataset.theme = currentTheme
  })
  // H5 把 pages.json 的导航条两项渲染成 uni-page-head 的内联样式（内联优先级最高，CSS 压不过）：
  // 主题变化或新页面重建 head 后必须重设；不支持的平台吞掉异常，不影响 data-theme 的主题切换。
  let head: Element | null = null
  try {
    head = document.querySelector('.uni-page-head')
    const changed = lastNavTheme !== currentTheme || lastNavHead !== head
    if (changed) navRetryBudget = 0
    const stale = head ? window.getComputedStyle(head).backgroundColor !== NAV_BAR_BACKGROUND[currentTheme] : false
    if (!stale) navRetryBudget = 0
    if (head && (changed || (stale && navRetryBudget < 1))) {
      navRetryBudget += 1
      if (typeof uni.setNavigationBarColor === 'function') {
        // H5 运行时该 API 可能返回 rejected Promise；同步 try/catch 接不住，需显式吞掉，
        // 避免每次页面切换产生未处理 Promise 拒绝（导航条样式仍由下方内联覆写兜底）。
        Promise.resolve(uni.setNavigationBarColor({ ...NAV_BAR_COLORS[currentTheme] })).catch(() => {})
      }
      // H5 运行时没有实现 setNavigationBarColor（globalThis.uni 上不存在该方法）：
      // 调用无效时直接写 uni-page-head 的内联样式，暗色下不再出现白底黑字。
      if (head instanceof HTMLElement && window.getComputedStyle(head).backgroundColor !== NAV_BAR_BACKGROUND[currentTheme]) {
        head.style.backgroundColor = NAV_BAR_COLORS[currentTheme].backgroundColor
        head.style.color = NAV_BAR_COLORS[currentTheme].frontColor
      }
    }
  } catch {
    // 部分平台不支持动态改导航条：保持原有 data-theme 行为即可。
  } finally {
    lastNavTheme = currentTheme
    lastNavHead = head
  }
}

onLaunch(() => {
  applyTheme(uni.getStorageSync(THEME_KEY))
  uni.$on(THEME_EVENT, applyTheme)
  const body = document.body
  if (body) {
    // H5 每个页面有自己的 uni-page-body：新增时补挂主题，各页不再复制 data-theme。
    new MutationObserver(() => applyTheme(currentTheme)).observe(body, { childList: true, subtree: true })
  }
})
</script>

<template></template>

<style>
/* 移动端共享展示层（列表行/状态胶囊/CTA/详情KV 等），令牌取自本文件 page{}。 */
@import './theme/mobile-components.css';

/* 全局基础样式（uni-app）——与桌面端 packages/ui/src/theme/tokens.css 统一设计标准。
 * 分层原则：色彩令牌是本端唯一来源（浅色主题，值经 WCAG 契约测试守护）；
 * 间距/字号/圆角/阴影/动效/层级/触控等增补令牌与桌面 tokens.css 同名同值，
 * 命名对齐后两端组件可共享 var(--token) 写法，不引入运行时 JS 或新依赖。 */
page {
  /* ── 色彩令牌（权威：本块；不得改动色值，contract 测试钉死）───────────── */
  --color-bg-page: #f5f7fa;
  --color-primary: #4f46e5;
  --color-text-primary: #263238;
  /* WCAG 2.1 AA 1.4.3：正文对比度≥4.5:1（实算对页面底/卡片白分别 secondary 4.80/5.16、muted 4.61/4.95） */
  --color-text-secondary: #646e7e;
  --color-text-muted: #67717f;
  --color-error: #c0392b;
  --color-error-bg: #fdecea;
  --color-surface: #ffffff;
  --color-border: #e3e6eb;
  --color-divider: #f0f2f5;
  --color-primary-soft: #f0f7ff;
  --color-error-tint: #fdf2f0;
  --color-border-strong: #dcdfe6;
  --color-warning: #ff9900;
  --color-success: #67c23a;
  --color-warning-bg: #fff4e5;
  --color-warning-text: #8a5200;
  --color-text-body: #5b6572;
  /* WCAG 2.1 AA 1.4.3：状态文字色与填充色分离，填充色仅用于背景/按钮。 */
  --color-success-text: #1e7e34;
  --color-placeholder: #c0c4cc;

  /* ── t4 统一设计语义层：兼容旧令牌，不替换契约色值 ──────────────────── */
  --surface: var(--color-surface);
  --surface-2: var(--color-bg-page);
  --canvas: var(--color-bg-page);
  --ink: var(--color-text-primary);
  --ink-secondary: var(--color-text-secondary);
  --ink-muted: var(--color-text-muted);
  --hairline: var(--color-divider);
  --brand: var(--color-primary);
  --brand-strong: var(--ai-indigo);
  --brand-soft: var(--color-primary-soft);
  --success: #1e7e34;
  --warning: #b26a00;
  --danger: var(--color-error);
  --info: var(--color-primary);
  --overlay: rgba(15, 23, 42, 0.48);
  --elev-1: 0 1px 2px rgba(15, 23, 42, 0.06);
  --elev-2: 0 4px 16px rgba(15, 23, 42, 0.08);
  --elev-3: 0 16px 48px rgba(15, 23, 42, 0.14);
  --wot-color-theme: var(--color-primary);
  --wot-color-primary: var(--color-primary);
  --wot-color-success: var(--success);
  --wot-color-warning: var(--warning);
  --wot-color-danger: var(--danger);
  --wot-color-info: var(--info);
  --wot-color-text: var(--color-text-primary);
  --wot-color-secondary: var(--color-text-secondary);
  --wot-color-border-light: var(--color-divider);
  --wot-radius-md: var(--radius-md);
  --wot-radius-lg: var(--radius-lg);

  /* ── R300 AI 视觉令牌（与桌面 packages/ui/src/theme/ai-tokens.css light 同值）──
   * 色彩权威仍是上方 --color-*；AI 渐变/玻璃/shimmer 独立命名空间，只做增强。 */
  --ai-grid-unit: 8px;
  --ai-grid-1: 8px;
  --ai-grid-2: 16px;
  --ai-grid-3: 24px;
  --ai-grid-4: 32px;
  --ai-grid-5: 40px;
  --ai-grid-6: 48px;
  --ai-grid-8: 64px;
  --ai-indigo: #4f46e5;
  --ai-cyan: #0891b2;
  /* 亮端 #5b5ee8：白字对比度 4.99:1（WCAG AA 正文需 4.5:1）；原 #6366f1 仅 4.47:1。暗端 #4f46e5 为 6.29:1。 */
  --ai-gradient-brand: linear-gradient(135deg, #5b5ee8 0%, #4f46e5 100%);
  --ai-gradient-surface: linear-gradient(160deg, rgba(79, 70, 229, 0.06) 0%, rgba(99, 102, 241, 0.02) 100%);
  --ai-gradient-text: linear-gradient(120deg, #4338ca 0%, #6366f1 100%);
  --ai-glass-bg: rgba(255, 255, 255, 0.72);
  --ai-glass-border: rgba(15, 23, 42, 0.1);
  --ai-glass-blur: blur(12px);
  --ai-glass-shadow: 0 8px 24px rgba(15, 23, 42, 0.08), inset 0 1px 0 rgba(255, 255, 255, 0.6);
  --ai-shadow-1: 0 1px 2px rgba(15, 23, 42, 0.08);
  --ai-shadow-2: 0 4px 16px rgba(15, 23, 42, 0.1);
  --ai-shadow-3: 0 16px 48px rgba(15, 23, 42, 0.14);
  --ai-ease-spring: cubic-bezier(0.16, 1, 0.3, 1);
  --ai-motion-fast: 140ms;
  --ai-motion-normal: 220ms;
  --ai-skeleton-base: var(--color-divider);
  --ai-skeleton-shine: rgba(15, 23, 42, 0.08);
  --ai-cmd-width: 640px;
  --ai-cmd-item-height: 44px;
  --ai-cmd-backdrop: rgba(240, 244, 248, 0.7);
  --ai-cmd-radius: 16px;

  /* ── 增补令牌：与桌面端 tokens.css 一一对应 ─────────────────────────── */
  /* 断点（文档与媒体查询共用） */
  --breakpoint-xs: 0px;
  --breakpoint-sm: 576px;
  --breakpoint-md: 768px;
  --breakpoint-lg: 992px;
  --breakpoint-xl: 1200px;
  --breakpoint-2xl: 1536px;
  /* 间距：4px 栅格 */
  --space-0: 0;
  --space-1: 4px;
  --space-2: 8px;
  --space-3: 12px;
  --space-4: 16px;
  --space-5: 20px;
  --space-6: 24px;
  --space-8: 32px;
  --space-10: 40px;
  --space-12: 48px;
  --space-16: 64px;
  --space-card-padding: var(--space-4);
  --space-section-gap: var(--space-6);
  --space-page-gutter: var(--space-4);
  /* 字号与行高 */
  --font-size-xs: 12px;
  --font-size-sm: 13px;
  --font-size-base: 14px;
  --font-size-md: 16px;
  --font-size-lg: 18px;
  --font-size-xl: 20px;
  --font-size-2xl: 24px;
  --font-size-3xl: 30px;
  --line-height-tight: 1.25;
  --line-height-normal: 1.5;
  --line-height-relaxed: 1.75;
  --font-weight-normal: 400;
  --font-weight-medium: 500;
  --font-weight-semibold: 600;
  --font-weight-bold: 700;
  /* 圆角（移动端完整集合，不依赖桌面 dark.css） */
  --radius-none: 0;
  --radius-sm: 6px;
  --radius-md: 10px;
  --radius-lg: 16px;
  --radius-xl: 24px;
  --radius-full: 9999px;
  /* 阴影（移动端轻卡片为主，避免桌面霓虹辉光在浅色下发灰） */
  --shadow-card: 0 2px 12px rgba(45, 140, 240, 0.08);
  --shadow-card-mobile: 0 1px 4px rgba(0, 0, 0, 0.1);
  --shadow-panel: 0 8px 32px rgba(0, 0, 0, 0.12);
  --shadow-inset: inset 0 1px 0 rgba(255, 255, 255, 0.06);
  --shadow-dropdown: 0 4px 16px rgba(0, 0, 0, 0.28);
  /* 动效与缓动 */
  --transition-fast: 150ms;
  --transition-normal: 250ms;
  --transition-slow: 400ms;
  --duration-instant: 100ms;
  --duration-fast: 150ms;
  --duration-normal: 250ms;
  --duration-slow: 400ms;
  --ease-out: cubic-bezier(0.16, 1, 0.3, 1);
  --ease-in-out: cubic-bezier(0.4, 0, 0.2, 1);
  /* 层级标尺（避免各页面散写 999/9999） */
  --z-base: 0;
  --z-dropdown: 100;
  --z-sticky: 200;
  --z-modal: 1000;
  --z-toast: 1100;
  --z-skiplink: 1200;
  /* 控件尺寸与触控目标（WCAG 2.5.5 ≥44px） */
  --control-height-sm: 32px;
  --control-height-md: 40px;
  --control-height-lg: 48px;
  --touch-target-min: 44px;

  /* ── P1-2 暗色主题令牌：与桌面 dark.css 同源语义，切换由页面显式设置 theme 属性 ── */
  --dark-canvas: #080b12;
  --dark-surface: #111623;
  --dark-surface-2: #171e2e;
  --dark-ink: #f7f9fc;
  --dark-ink-secondary: #cbd5e1;
  --dark-ink-muted: #94a3b8;
  --dark-hairline: rgba(255, 255, 255, 0.1);
  --dark-overlay: rgba(0, 0, 0, 0.68);
  --dark-brand: #818cf8;
  --dark-error: #f87171;
  /* 暗色下的成功文字：亮底 success-text 在 #111623 上仅 3.52:1，此值实测 10.36:1。 */
  --dark-success: #4ade80;
  --dark-glass-bg: rgba(23, 30, 46, 0.72);
  --dark-elev-1: 0 1px 2px rgba(0, 0, 0, 0.4);
  --dark-elev-2: 0 4px 16px rgba(0, 0, 0, 0.5);
  --dark-elev-3: 0 16px 48px rgba(0, 0, 0, 0.62);

  /* 全局原生控件配色跟随浅色主题；禁止系统深色覆盖导致割裂。 */
  color-scheme: light;
  background-color: var(--color-bg-page);
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;
}

/* ── 响应式页面边距（小程序忽略媒体查询，退回 var(--space-4)）──────────── */
@media (min-width: 576px) { page { --space-page-gutter: var(--space-5); } }
@media (min-width: 992px) { page { --space-page-gutter: var(--space-6); } }

/* ── 全局无障碍守卫（与桌面 dark.css 同口径）───────────────────────────── */
/* 键盘焦点环：仅键盘可见，不打扰鼠标/触控。 */
:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}
/* 触控目标下限：按钮与可点击列表行至少 44px（WCAG 2.5.5）。 */
button, .o2-btn, .o2-list-item {
  min-height: var(--touch-target-min);
}
/* 动效收敛：尊重系统 reduced-motion 偏好。 */
@media (prefers-reduced-motion: reduce) {
  page, page * {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }
}

/* ── t4 全局现代组件层：统一面板、页头、标记、bento 入口 ─────────────────── */
.o2-panel {
  background: var(--surface);
  border: 1rpx solid var(--hairline);
  border-radius: var(--radius-lg);
  box-shadow: var(--elev-1);
}
/* 仅首页 hero 使用横排页头；通用页头布局归 mobile-components.css（纵向、左对齐）。 */
.o2-page-head.hero {
  display: flex;
  flex-direction: row;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-5);
}
.o2-eyebrow {
  display: inline-flex;
  align-items: center;
  min-height: 40rpx;
  padding: 0 var(--space-2);
  border-radius: var(--radius-full);
  background: var(--brand-soft);
  color: var(--brand);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.06em;
}
.o2-title {
  margin-top: var(--space-2);
  font-size: 48rpx;
  line-height: var(--line-height-tight);
  font-weight: var(--font-weight-bold);
  letter-spacing: -0.02em;
  color: var(--ink);
}
.o2-subtitle {
  margin-top: var(--space-1);
  font-size: var(--font-size-sm);
  color: var(--ink-secondary);
}
.o2-bento {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-3);
  margin-bottom: var(--space-5);
}
.o2-bento-item {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  min-height: 176rpx;
  padding: var(--space-4);
  border: 1rpx solid var(--hairline);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--elev-1);
  transition: transform var(--duration-fast) var(--ease-out), box-shadow var(--duration-fast) var(--ease-out);
}
.o2-bento-item.primary {
  grid-column: span 2;
  min-height: 192rpx;
  background: linear-gradient(135deg, var(--brand) 0%, var(--brand-strong) 100%);
  border-color: transparent;
  color: var(--surface);
  box-shadow: var(--elev-2);
}
.o2-bento-item:active {
  transform: translateY(2rpx);
  box-shadow: var(--elev-2);
}
.o2-bento-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 64rpx;
  height: 64rpx;
  border-radius: var(--radius-md);
  background: var(--brand-soft);
  color: var(--brand);
}
.o2-bento-item.primary .o2-bento-icon {
  background: rgba(255, 255, 255, 0.18);
  color: var(--surface);
}
.o2-bento-icon svg {
  width: 36rpx;
  height: 36rpx;
  fill: none;
  stroke: currentColor;
  stroke-width: 2;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.o2-bento-label {
  margin-top: var(--space-3);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--ink);
}
.o2-bento-item.primary .o2-bento-label { color: var(--surface); }
.o2-bento-note {
  margin-top: var(--space-1);
  font-size: var(--font-size-xs);
  color: var(--ink-muted);
}
.o2-bento-item.primary .o2-bento-note { color: rgba(255, 255, 255, 0.8); }
.o2-stat-strip {
  display: flex;
  gap: var(--space-3);
  margin-bottom: var(--space-5);
  overflow-x: auto;
  padding-bottom: var(--space-1);
}
.o2-stat-card {
  flex: 0 0 auto;
  min-width: 240rpx;
  padding: var(--space-4);
  border: 1rpx solid var(--hairline);
  border-radius: var(--radius-lg);
  background: var(--surface);
  box-shadow: var(--elev-1);
}
.o2-stat-value {
  font-size: 56rpx;
  line-height: var(--line-height-tight);
  font-weight: var(--font-weight-bold);
  color: var(--ink);
  font-variant-numeric: tabular-nums;
}
.o2-stat-caption {
  margin-top: var(--space-1);
  font-size: var(--font-size-xs);
  color: var(--ink-secondary);
}

/* ── 基础组件：统一 .o2-* 类名契约（与桌面 UnoCSS shortcut 同名）───────── */
/* R293 触控打磨：去除 WebView 默认点击高亮，按压反馈统一交给 :active 与按钮态。 */
page,
view,
button,
input,
textarea {
  -webkit-tap-highlight-color: transparent;
}

.o2-card {
  background: var(--color-surface);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-card-mobile);
  padding: var(--space-card-padding);
}
.o2-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: var(--control-height-md);
  padding: 0 var(--space-4);
  border-radius: var(--radius-md);
  background: var(--color-primary);
  color: var(--color-surface);
  font-size: var(--font-size-md);
  line-height: var(--line-height-normal);
  transition: opacity var(--transition-fast) var(--ease-out);
}
.o2-btn[disabled] { opacity: 0.6; }
.o2-btn:active:not([disabled]) {
  opacity: 0.85;
  transform: scale(0.98);
}
.o2-input {
  min-height: var(--control-height-md);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-surface);
  color: var(--color-text-primary);
  font-size: var(--font-size-base);
}
.o2-input:focus { border-color: var(--color-primary); }
.o2-tag {
  display: inline-flex;
  align-items: center;
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-full);
  background: var(--color-primary-soft);
  color: var(--color-primary);
  font-size: var(--font-size-xs);
}
.o2-divider {
  height: 1px;
  background: var(--color-divider);
}
/* 长列表渲染优化：仅渲染可视区布局，跳过离屏绘制。
 * contain-intrinsic-size 提供占位高度，避免滚动条跳动。 */
.o2-list-item {
  content-visibility: auto;
  contain-intrinsic-size: auto 72px;
  transition: background-color var(--transition-fast) var(--ease-out);
}
.o2-list-item:active {
  background: var(--color-primary-soft);
}
.o2-skeleton {
  border-radius: var(--radius-sm);
  background: linear-gradient(90deg, var(--color-divider) 25%, var(--color-surface) 50%, var(--color-divider) 75%);
  background-size: 200% 100%;
  animation: o2-shimmer 1.4s ease-in-out infinite;
}
@keyframes o2-shimmer {
  0% { background-position: 200% 0; }
  100% { background-position: -200% 0; }
}
/* 统一空状态：图标 + 主文案，替代单行灰字提示。 */
.o2-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  padding: var(--space-16) var(--space-4);
  text-align: center;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
}
.o2-empty-icon {
  position: relative;
  width: 96rpx;
  height: 96rpx;
  border-radius: var(--radius-full);
  background: var(--color-primary-soft);
}
.o2-empty-icon::before {
  content: '';
  position: absolute;
  inset: 26rpx 22rpx;
  border: 3rpx solid var(--color-primary);
  border-radius: var(--radius-sm);
  opacity: 0.5;
}
.o2-empty-icon::after {
  content: '';
  position: absolute;
  top: 40rpx;
  left: 22rpx;
  right: 22rpx;
  height: 3rpx;
  background: var(--color-primary);
  opacity: 0.5;
}
.o2-empty-text {
  color: var(--color-text-muted);
}

/* ── R300 AI 组件类（只消费令牌，不改既有 o2-* 合同）────────────────── */
.ai-brand-fill {
  background: var(--ai-gradient-brand);
}
/* H5 实测：scoped 规则 .x[data-v] 特异性 (0,2,0)；容器前缀+重复类 (0,2,1) 才能稳定压过。 */
uni-page-body .ai-brand-fill.ai-brand-fill,
body .ai-brand-fill.ai-brand-fill {
  background: var(--ai-gradient-brand);
}
.ai-panel {
  background: var(--ai-glass-bg);
  border: 1px solid var(--ai-glass-border);
  border-radius: var(--radius-lg);
  box-shadow: var(--ai-glass-shadow);
  backdrop-filter: var(--ai-glass-blur);
  -webkit-backdrop-filter: var(--ai-glass-blur);
}
.ai-gradient-text {
  background: var(--ai-gradient-text);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
}
.ai-surface-gradient {
  background: var(--ai-gradient-surface);
}
/* R452 H5 实测：scoped 规则 .page[data-v] (0,2,0) 覆盖全局类致 bgImage=none；
   仿 brand-fill 用容器前缀+重复类 (0,2,1) 压过，恢复根容器柔和渐变。 */
uni-page-body .ai-surface-gradient.ai-surface-gradient,
body .ai-surface-gradient.ai-surface-gradient {
  background: var(--ai-gradient-surface);
}
.ai-skeleton-line {
  height: 12px;
  border-radius: var(--radius-sm);
  background: linear-gradient(90deg, var(--ai-skeleton-base) 25%, var(--ai-skeleton-shine) 50%, var(--ai-skeleton-base) 75%);
  background-size: 200% 100%;
  animation: ai-shimmer 1.6s var(--ai-ease-spring) infinite;
}
@keyframes ai-shimmer {
  0% { background-position: 200% 0; }
  100% { background-position: -200% 0; }
}
/* R301 结构化骨架屏：列表占位替代裸「加载中」灰字，仅占位不伪造业务数据。 */
.ai-skeleton-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px 0;
}
.ai-skeleton-line.short {
  width: 58%;
}
/* R301 按压微交互：触控即刻反馈，减弱动效偏好下自动关闭。 */
.ai-pressable {
  transition: transform var(--ai-motion-fast) var(--ai-ease-spring), opacity var(--ai-motion-fast) var(--ai-ease-spring);
}
.ai-pressable:active {
  transform: scale(0.97);
  opacity: 0.82;
}
@media (prefers-reduced-motion: reduce) {
  .ai-pressable, .ai-pressable:active {
    transition: none;
    transform: none;
  }
}

/* ── P1-2 暗色主题：页面根节点设置 data-theme="dark" 即可整体切换 ─────── */
[data-theme='dark'] {
  color-scheme: dark;
  --color-bg-page: var(--dark-canvas);
  --color-surface: var(--dark-surface);
  --color-primary: var(--dark-brand);
  --color-text-primary: var(--dark-ink);
  --color-text-secondary: var(--dark-ink-secondary);
  --color-text-muted: var(--dark-ink-muted);
  --color-text-body: var(--dark-ink-secondary);
  --color-border: var(--dark-hairline);
  --color-border-strong: var(--dark-hairline);
  --color-divider: var(--dark-hairline);
  --color-primary-soft: var(--dark-surface-2);
  --color-error-tint: var(--dark-surface-2);
  --color-error: var(--dark-error);
  --color-error-bg: rgba(248, 113, 113, 0.12);
  --surface-2: var(--dark-surface-2);
  --canvas: var(--dark-canvas);
  --hairline: var(--dark-hairline);
  --overlay: var(--dark-overlay);
  --ai-glass-bg: var(--dark-glass-bg);
  --ai-glass-border: rgba(255, 255, 255, 0.12);
  --brand: var(--dark-brand);
  --ink: var(--dark-ink);
  --ink-secondary: var(--dark-ink-secondary);
  --ink-muted: var(--dark-ink-muted);
  --surface: var(--dark-surface);
  --brand-soft: var(--dark-surface-2);
  --elev-1: var(--dark-elev-1);
  --elev-2: var(--dark-elev-2);
  --elev-3: var(--dark-elev-3);
  --wot-color-theme: var(--dark-brand);
  --wot-color-primary: var(--dark-brand);
  --wot-color-text: var(--dark-ink);
  --wot-color-secondary: var(--dark-ink-secondary);
  --wot-color-border-light: var(--dark-hairline);
  /* 占位符：:110 的 #c0c4cc 是亮底值，暗色下提亮到 --dark-ink-muted（配合下方 .uni-input-placeholder 覆写）。 */
  --color-placeholder: var(--dark-ink-muted);
}
[data-theme='dark'].ai-surface-gradient,
[data-theme='dark'] .ai-surface-gradient {
  background: var(--dark-surface) !important;
}
[data-theme='dark'] .ai-brand-fill {
  background: var(--dark-brand) !important;
}
/* H5 实测（390 宽 headless Chromium）：暗色实心 .o2-cta-btn 的文字是 --surface #111623，
   落在 --brand→--brand-strong 渐变深端 #4f46e5 上仅 2.87:1（浅端 6.05:1）。
   暗色下按钮改用深一档渐变 + 白字（#4f46e5 6.29:1、#3730a3 9.93:1），
   只影响实心 CTA 按钮，不动 --color-primary 语义（仍 #818cf8）。 */
[data-theme='dark'] uni-page-body .o2-cta-btn.o2-cta-btn:not(.is-ghost):not(.is-danger):not(.is-muted) {
  background: linear-gradient(135deg, #4f46e5 0%, #3730a3 100%);
  color: #ffffff;
}
/* uni-app H5 的占位符是 div.uni-input-placeholder（不是 input::placeholder），
   默认 #808080 在暗色卡上仅 4.57:1；暗色统一到提亮后的 --color-placeholder（7.04:1，考勤页底 7.68:1）。 */
[data-theme='dark'] .uni-input-placeholder {
  color: var(--color-placeholder);
}
/* #ifdef H5 */
/* t2 §4.2：桌面视口下 H5 内容收束为 480px 居中列，移动端小屏仍占满宽度。 */
.page {
  width: 100%;
  max-width: 480px;
  margin: 0 auto;
}
/* #endif */
</style>
