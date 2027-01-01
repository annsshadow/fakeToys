// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 共享 GLASS H5 轻量满档特效加载器（ES2020，零依赖）。
 * 仅注入 H5 安全子集 CSS 与 ≤36 粒子极光 Canvas + 入场揭示；
 * 无 PC 专属 hover tilt / spotlight / 重玻璃，尊重 data-pct-paused 与减动效。
 */
import { createPctAtmos } from './atmos.js';

const H5_FX_CSS = new URL('./pct-h5-fx.css', import.meta.url).href;

let attached = false;
let atmos = null;
let revealObserver = null;
let onScrollOrResize = null;

function injectCss(doc, href) {
  if (doc.querySelector('link[data-pct-fx="h5"]')) return Promise.resolve();
  return new Promise(resolve => {
    const link = doc.createElement('link');
    link.rel = 'stylesheet';
    link.href = href;
    link.setAttribute('data-pct-fx', 'h5');
    link.onload = () => resolve();
    link.onerror = () => resolve();
    (doc.head || doc.documentElement).appendChild(link);
  });
}

function isPaused(doc) {
  return doc.documentElement.getAttribute('data-pct-paused') === 'true';
}

function attachBehavior(doc) {
  if (attached || !doc.documentElement) return;
  attached = true;
  if (!atmos) atmos = createPctAtmos(doc, { h5: true });
  // qa-verifier: 确保 .pct-h5-aurora 装饰层存在（H5 噪点 CSS 依赖该元素）
  if (!doc.querySelector('.pct-h5-aurora')) {
    const aurora = doc.createElement('div');
    aurora.className = 'pct-h5-aurora';
    aurora.setAttribute('aria-hidden', 'true');
    const host = doc.body || doc.documentElement;
    host.insertBefore(aurora, host.firstChild);
  }
  const reduced = typeof window !== 'undefined' && window.matchMedia &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (reduced || typeof IntersectionObserver === 'undefined') return;
  revealObserver = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add('is-visible');
      revealObserver.unobserve(entry.target);
    }
  }, { threshold: 0.1, rootMargin: '0px 0px -16px 0px' });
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

/** H5 入口无参调用；返回 CSS 加载完成的 Promise。 */
export function loadPctH5Fx(options) {
  const opts = options || {};
  const doc = opts.document || (typeof document !== 'undefined' ? document : null);
  if (!doc) return Promise.resolve(false);
  const run = () => {
    attachBehavior(doc);
    return injectCss(doc, opts.fxCss || H5_FX_CSS).then(() => true);
  };
  if (opts.eager || typeof requestIdleCallback === 'undefined') return run();
  return new Promise(resolve => requestIdleCallback(() => resolve(run()), { timeout: 1200 }));
}

/** H5 性能守卫停帧/恢复。 */
export function setPctH5FxPaused(paused) {
  if (atmos) atmos.setPaused(!!paused);
  return !!paused;
}

export function disposePctH5Fx() {
  if (typeof document !== 'undefined' && onScrollOrResize) {
    window.removeEventListener('scroll', onScrollOrResize);
    window.removeEventListener('resize', onScrollOrResize);
  }
  if (revealObserver) revealObserver.disconnect();
  if (atmos) atmos.dispose();
  atmos = null;
  revealObserver = null;
  onScrollOrResize = null;
  attached = false;
}

export default loadPctH5Fx;
