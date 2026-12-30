// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 共享 GLASS 满档特效按需加载器（ES2020，零依赖，外链资源仅限同包 CSS）。
 * 用法：import { loadPctFx } from '@shared-pc/theme/fx/loader.js'; loadPctFx();
 * 注入 pct-fx.css + pct-ui.css，启用唯一 #pct-atmos 极光粒子 Canvas、
 * 指针聚光/3D tilt/入场揭示；尊重系统 prefers-reduced-motion 与 data-pct-paused 总闸，
 * 隐藏/离屏即停，并暴露 setPctFxPaused() 供主壳 fluidityGuard 停帧。
 */
import { createPctAtmos } from './atmos.js';

const FX_CSS = new URL('./pct-fx.css', import.meta.url).href;
const UI_CSS = new URL('./pct-ui.css', import.meta.url).href;

let behaviorAttached = false;
let revealObserver = null;
let atmos = null;
let onPointerMove = null;
let onPointerLeave = null;
let onScrollOrResize = null;

function injectCss(doc, href, key) {
  if (!doc || doc.querySelector(`link[data-pct-fx="${key}"]`)) return Promise.resolve();
  return new Promise(resolve => {
    const link = doc.createElement('link');
    link.rel = 'stylesheet';
    link.href = href;
    link.setAttribute('data-pct-fx', key);
    link.onload = () => resolve();
    link.onerror = () => resolve();
    (doc.head || doc.documentElement).appendChild(link);
  });
}

function isPaused(doc) {
  const root = doc.documentElement;
  return !!(root && root.getAttribute('data-pct-paused') === 'true');
}

function attachBehavior(doc) {
  if (behaviorAttached || !doc || !doc.documentElement) return;
  behaviorAttached = true;
  if (!atmos) atmos = createPctAtmos(doc, { h5: false });
  // qa-verifier: 确保 .pct-aurora 装饰层存在（噪点 CSS 依赖该元素），PC/H5 全端一致
  if (!doc.querySelector('.pct-aurora')) {
    const aurora = doc.createElement('div');
    aurora.className = 'pct-aurora';
    aurora.setAttribute('aria-hidden', 'true');
    const host = doc.body || doc.documentElement;
    host.insertBefore(aurora, host.firstChild);
  }
  const reduced = typeof window !== 'undefined' && window.matchMedia &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const fine = typeof window !== 'undefined' && window.matchMedia &&
    window.matchMedia('(hover: hover) and (pointer: fine)').matches;
  if (reduced) return;

  if (fine) {
    onPointerMove = event => {
      if (isPaused(doc)) return;
      const target = event.target && event.target.closest && event.target.closest('.pct-spotlight,.pct-tilt');
      if (!target || !doc.documentElement.contains(target)) return;
      const rect = target.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      const x = event.clientX - rect.left;
      const y = event.clientY - rect.top;
      if (target.classList.contains('pct-spotlight')) {
        target.style.setProperty('--pct-mx', `${Math.round(x)}px`);
        target.style.setProperty('--pct-my', `${Math.round(y)}px`);
      }
      if (target.classList.contains('pct-tilt')) {
        const rx = Math.max(-4, Math.min(4, ((y / rect.height) - 0.5) * -8));
        const ry = Math.max(-4, Math.min(4, ((x / rect.width) - 0.5) * 8));
        target.style.setProperty('--pct-rx', `${rx.toFixed(2)}deg`);
        target.style.setProperty('--pct-ry', `${ry.toFixed(2)}deg`);
      }
    };
    onPointerLeave = event => {
      const target = event.target && event.target.closest && event.target.closest('.pct-tilt');
      if (target) {
        target.style.setProperty('--pct-rx', '0deg');
        target.style.setProperty('--pct-ry', '0deg');
      }
    };
    doc.addEventListener('pointermove', onPointerMove, { passive: true });
    doc.addEventListener('pointerout', onPointerLeave, { passive: true });
  }

  if (typeof IntersectionObserver !== 'undefined') {
    revealObserver = new IntersectionObserver(entries => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        entry.target.classList.add('is-visible');
        revealObserver.unobserve(entry.target);
      }
    }, { threshold: 0.12, rootMargin: '0px 0px -24px 0px' });
    const arm = () => {
      if (isPaused(doc)) return;
      const nodes = doc.querySelectorAll('.pct-reveal:not(.pct-armed):not(.is-visible)');
      for (const node of nodes) {
        node.classList.add('pct-armed');
        revealObserver.observe(node);
      }
    };
    onScrollOrResize = arm;
    if (doc.readyState === 'loading') doc.addEventListener('DOMContentLoaded', arm, { once: true });
    else arm();
    window.addEventListener('scroll', onScrollOrResize, { passive: true });
    window.addEventListener('resize', onScrollOrResize, { passive: true });
  }
}

/** 注入满档特效与统一皮肤；返回 CSS 加载完成的 Promise。 */
export function loadPctFx(options) {
  const opts = options || {};
  const doc = opts.document || (typeof document !== 'undefined' ? document : null);
  if (!doc) return Promise.resolve(false);
  const run = () => {
    attachBehavior(doc);
    return Promise.all([
      injectCss(doc, opts.fxCss || FX_CSS, 'fx'),
      injectCss(doc, opts.uiCss || UI_CSS, 'ui'),
    ]).then(() => true);
  };
  if (opts.eager || typeof requestIdleCallback === 'undefined') return run();
  return new Promise(resolve => requestIdleCallback(() => resolve(run()), { timeout: 1200 }));
}

/** 主壳 fluidityGuard 等性能守卫停帧/恢复；与 data-pct-paused 总闸叠加生效。 */
export function setPctFxPaused(paused) {
  if (atmos) atmos.setPaused(!!paused);
  return !!paused;
}

/** 卸载指针/观察器/Canvas 监听，便于单页卸载或测试隔离。 */
export function disposePctFx() {
  if (typeof document !== 'undefined') {
    if (onPointerMove) document.removeEventListener('pointermove', onPointerMove);
    if (onPointerLeave) document.removeEventListener('pointerout', onPointerLeave);
    if (onScrollOrResize) {
      window.removeEventListener('scroll', onScrollOrResize);
      window.removeEventListener('resize', onScrollOrResize);
    }
  }
  if (revealObserver) revealObserver.disconnect();
  if (atmos) atmos.dispose();
  atmos = null;
  revealObserver = null;
  onPointerMove = null;
  onPointerLeave = null;
  onScrollOrResize = null;
  behaviorAttached = false;
}

export default loadPctFx;
