// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 共享 GLASS 满档氛围 Canvas 微内核（零依赖 ES2020）。
 * 单文档仅 1 个 #pct-atmos Canvas，DPR≤2，PC≤68 / H5≤36 粒子；
 * 色板只从 --pct-* CSS 令牌读取，禁用任何硬编码色值。
 * 隐藏 / 离屏 / 减动效 / data-pct-paused 时停帧并输出静态极光帧。
 */
export const MAX_DPR = 2;
export const MAX_PARTICLES_PC = 68;
export const MAX_PARTICLES_H5 = 36;

const ORBS = [
  { cx: .18, cy: .26, r: .46, sx: .00011, sy: .00016, ph: 0, idx: 0 },
  { cx: .82, cy: .22, r: .40, sx: .00014, sy: .00010, ph: 1.7, idx: 1 },
  { cx: .64, cy: .82, r: .44, sx: .00009, sy: .00013, ph: 3.1, idx: 2 },
];
const TOKEN_NAMES = [
  '--pct-accent-fill', '--pct-accent-2', '--pct-spectrum-cyan',
  '--pct-spectrum-violet', '--pct-spectrum-pink', '--pct-spectrum-blue',
  '--pct-spectrum-amber',
];

function parseCssColor(value) {
  if (!value) return null;
  const raw = String(value).trim();
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(raw);
  if (hex) {
    const s = hex[1];
    const full = s.length === 3 ? s[0] + s[0] + s[1] + s[1] + s[2] + s[2] : s;
    const n = parseInt(full, 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
  const rgb = /^rgba?\(\s*(\d+)\s*[,\s]\s*(\d+)\s*[,\s]\s*(\d+)/i.exec(raw);
  if (rgb) return [Number(rgb[1]), Number(rgb[2]), Number(rgb[3])];
  return null;
}

function rgba(c, a) {
  return `rgba(${c[0]},${c[1]},${c[2]},${a})`;
}

function ensureCanvas(doc, h5) {
  const nodes = doc.querySelectorAll('#pct-atmos, .pct-atmos');
  let canvas = nodes.length ? nodes[0] : null;
  for (let i = 1; i < nodes.length; i++) nodes[i].remove();
  if (!canvas || canvas.tagName !== 'CANVAS') {
    if (canvas) canvas.remove();
    canvas = doc.createElement('canvas');
    canvas.id = 'pct-atmos';
    canvas.className = h5 ? 'pct-atmos pct-atmos-h5' : 'pct-atmos';
    canvas.setAttribute('aria-hidden', 'true');
    const host = doc.body || doc.documentElement;
    host.insertBefore(canvas, host.firstChild);
  }
  return canvas;
}

/**
 * 创建氛围层；返回 { sync, setPaused, dispose, canvas }。
 * options: { h5?: boolean, document?: Document }
 */
export function createPctAtmos(doc, options) {
  const opts = options || {};
  const h5 = !!opts.h5;
  const maxParticles = h5 ? MAX_PARTICLES_H5 : MAX_PARTICLES_PC;
  const root = doc.documentElement;
  if (!root) return null;
  const canvas = ensureCanvas(doc, h5);
  if (!canvas || typeof canvas.getContext !== 'function') return null;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;

  const view = { W: 0, H: 0, DPR: 1 };
  const pointer = { x: -9999, y: -9999, active: false };
  let particles = [];
  let palette = [];
  let light = false;
  let baseA = .9;
  let rafId = 0;
  let lastTs = 0;
  let disposed = false;
  let forcePaused = false;
  let onScreen = true;
  let reduced = false;
  let fine = false;

  const mqReduce = typeof window !== 'undefined' && window.matchMedia
    ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;
  const mqFine = typeof window !== 'undefined' && window.matchMedia
    ? window.matchMedia('(hover: hover) and (pointer: fine)') : null;
  reduced = !!(mqReduce && mqReduce.matches);
  fine = !!(mqFine && mqFine.matches);

  function isPaused() {
    return forcePaused || root.getAttribute('data-pct-paused') === 'true';
  }

  function refreshPalette() {
    light = root.getAttribute('data-pct-theme') === 'light';
    const scene = root.getAttribute('data-pct-scene') || 'oa';
    const styles = typeof window !== 'undefined' && window.getComputedStyle
      ? window.getComputedStyle(root) : null;
    const colors = [];
    if (styles) {
      for (const name of TOKEN_NAMES) {
        const c = parseCssColor(styles.getPropertyValue(name));
        if (c) colors.push(c);
      }
    }
    palette = colors;
    let boost = 1.45;
    if (styles) {
      const parsedBoost = parseFloat(styles.getPropertyValue('--pct-aurora-boost'));
      if (parsedBoost > 0) boost = parsedBoost;
    }
    boost = Math.max(.8, Math.min(1.35, boost / 1.6));
    baseA = (light ? .55 : 1) * (scene === 'game' ? 1.1 : .9) * boost;
    if (particles.length) {
      for (let i = 0; i < particles.length; i++) {
        particles[i].c = palette.length ? palette[i % palette.length] : null;
      }
    }
  }

  function seedParticles() {
    particles = Array.from({ length: maxParticles }, (_, i) => ({
      x: Math.random() * view.W,
      y: Math.random() * view.H,
      r: .7 + Math.random() * 2.1,
      vx: (Math.random() - .5) * .16,
      vy: -(0.06 + Math.random() * .24),
      a: .22 + Math.random() * .5,
      tw: Math.random() * Math.PI * 2,
      tws: .004 + Math.random() * .01,
      c: palette.length ? palette[i % palette.length] : null,
    }));
  }

  function resize() {
    if (disposed) return;
    view.DPR = Math.min((typeof window !== 'undefined' && window.devicePixelRatio) || 1, MAX_DPR);
    view.W = window.innerWidth || 0;
    view.H = window.innerHeight || 0;
    canvas.width = Math.round(view.W * view.DPR);
    canvas.height = Math.round(view.H * view.DPR);
    ctx.setTransform(view.DPR, 0, 0, view.DPR, 0, 0);
    refreshPalette();
    seedParticles();
    if (!shouldAnimate()) draw(performance.now(), true);
  }

  function stepParticles(dt) {
    const k = dt / 16.67;
    for (const p of particles) {
      p.x += p.vx * k;
      p.y += p.vy * k;
      p.tw += p.tws * k;
      if (p.y < -12) { p.y = view.H + 12; p.x = Math.random() * view.W; }
      if (p.x < -12) p.x = view.W + 12;
      if (p.x > view.W + 12) p.x = -12;
    }
  }

  function draw(ts, staticFrame) {
    const { W, H } = view;
    if (!W || !H || !palette.length) return;
    const scene = root.getAttribute('data-pct-scene') || 'oa';
    const t = staticFrame ? 0 : ts;
    ctx.clearRect(0, 0, W, H);
    ctx.save();

    // 1) 缓慢呼吸的极光软团
    for (const o of ORBS) {
      const cx = (o.cx + Math.sin(t * o.sx + o.ph) * .06) * W;
      const cy = (o.cy + Math.cos(t * o.sy + o.ph * 1.3) * .05) * H;
      const rad = o.r * Math.min(W, H) * (1 + Math.sin(t * .0002 + o.ph) * .08);
      const col = palette[o.idx % palette.length];
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, rad);
      g.addColorStop(0, rgba(col, (light ? .07 : .13) * baseA));
      g.addColorStop(.55, rgba(col, (light ? .025 : .05) * baseA));
      g.addColorStop(1, rgba(col, 0));
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, W, H);
    }

    // 2) 流动光带
    ctx.globalCompositeOperation = light ? 'source-over' : 'lighter';
    const ribbonCount = !h5 && scene === 'game' ? 3 : 2;
    for (let r = 0; r < ribbonCount; r++) {
      const col = palette[r % palette.length];
      const yBase = H * (.28 + r * .22);
      const amp = H * (!h5 && scene === 'game' ? .075 : .045);
      const grad = ctx.createLinearGradient(0, 0, W, 0);
      grad.addColorStop(0, rgba(col, 0));
      grad.addColorStop(.3, rgba(col, (light ? .06 : .14) * baseA));
      grad.addColorStop(.7, rgba(col, (light ? .05 : .12) * baseA));
      grad.addColorStop(1, rgba(col, 0));
      ctx.strokeStyle = grad;
      ctx.lineWidth = 1.4 + r * .6;
      ctx.beginPath();
      for (let x = -40; x <= W + 40; x += 36) {
        const y = yBase + Math.sin(x * .0042 + t * .00028 + r * 1.9) * amp +
          Math.sin(x * .0091 - t * .00017 + r) * amp * .35;
        if (x === -40) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    // 3) 光尘粒子 + 近距离连线
    const linkDist = h5 ? 80 : 108;
    for (let i = 0; i < particles.length; i++) {
      const p = particles[i];
      if (!p.c) continue;
      const tw = staticFrame ? 1 : (.62 + .38 * Math.sin(p.tw));
      const alpha = p.a * baseA * tw;
      ctx.fillStyle = rgba(p.c, Math.min(.85, alpha));
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx.fill();
      if (!light && p.r > 1.8) {
        ctx.fillStyle = rgba(p.c, alpha * .16);
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r * 3.4, 0, Math.PI * 2);
        ctx.fill();
      }
      for (let j = i + 1; j < particles.length; j++) {
        const q = particles[j];
        if (!q.c) continue;
        const dx = p.x - q.x, dy = p.y - q.y;
        const d2 = dx * dx + dy * dy;
        if (d2 < linkDist * linkDist) {
          const a = (1 - Math.sqrt(d2) / linkDist) * (light ? .07 : .12) * baseA;
          ctx.strokeStyle = rgba(palette[0], a);
          ctx.lineWidth = 1;
          ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); ctx.stroke();
        }
      }
    }

    // 4) 指针光丝（仅 PC 精细指针）
    if (!h5 && fine && pointer.active && !reduced && !isPaused()) {
      const R = 180;
      const col = palette[1 % palette.length];
      for (const p of particles) {
        if (!p.c) continue;
        const dx = p.x - pointer.x, dy = p.y - pointer.y;
        const d = Math.hypot(dx, dy);
        if (d < R) {
          const a = (1 - d / R) * (light ? .22 : .38);
          ctx.strokeStyle = rgba(col, a);
          ctx.lineWidth = 1;
          ctx.beginPath(); ctx.moveTo(pointer.x, pointer.y); ctx.lineTo(p.x, p.y); ctx.stroke();
        }
      }
      const pg = ctx.createRadialGradient(pointer.x, pointer.y, 0, pointer.x, pointer.y, 120);
      pg.addColorStop(0, rgba(palette[0], light ? .10 : .16));
      pg.addColorStop(1, rgba(palette[0], 0));
      ctx.fillStyle = pg;
      ctx.beginPath(); ctx.arc(pointer.x, pointer.y, 120, 0, Math.PI * 2); ctx.fill();
    }
    ctx.restore();
  }

  function shouldAnimate() {
    return !disposed && !reduced && !isPaused() && !doc.hidden && onScreen &&
      view.W > 0 && view.H > 0 && particles.length > 0;
  }

  function frame(now) {
    rafId = 0;
    if (!shouldAnimate()) return;
    const dt = Math.min(48, Math.max(1, now - lastTs));
    lastTs = now;
    stepParticles(dt);
    draw(now, false);
    rafId = requestAnimationFrame(frame);
  }

  function sync() {
    if (disposed) return;
    if (shouldAnimate()) {
      if (!rafId) { lastTs = performance.now(); rafId = requestAnimationFrame(frame); }
    } else {
      if (rafId) cancelAnimationFrame(rafId);
      rafId = 0;
      draw(performance.now(), true);
    }
  }

  let onPointerMove = null;
  let onPointerOut = null;
  if (!h5 && fine) {
    onPointerMove = event => {
      pointer.x = event.clientX;
      pointer.y = event.clientY;
      pointer.active = true;
    };
    onPointerOut = () => { pointer.active = false; };
    doc.addEventListener('pointermove', onPointerMove, { passive: true });
    doc.addEventListener('pointerout', onPointerOut, { passive: true });
  }

  const onResize = () => resize();
  const onVisibility = () => sync();
  const onReduceChange = event => { reduced = !!event.matches; sync(); };
  window.addEventListener('resize', onResize, { passive: true });
  doc.addEventListener('visibilitychange', onVisibility);
  if (mqReduce && mqReduce.addEventListener) mqReduce.addEventListener('change', onReduceChange);

  let observer = null;
  if (typeof IntersectionObserver !== 'undefined') {
    observer = new IntersectionObserver(entries => {
      for (const entry of entries) {
        onScreen = entry.isIntersecting;
      }
      sync();
    }, { threshold: 0 });
    observer.observe(doc.body || canvas);
  }

  let mutations = null;
  if (typeof MutationObserver !== 'undefined') {
    mutations = new MutationObserver(records => {
      let themeChanged = false;
      let pausedChanged = false;
      for (const record of records) {
        if (record.attributeName === 'data-pct-paused') pausedChanged = true;
        else themeChanged = true;
      }
      if (themeChanged) refreshPalette();
      if (pausedChanged || themeChanged) sync();
    });
    mutations.observe(root, {
      attributes: true,
      attributeFilter: ['data-pct-paused', 'data-pct-theme', 'data-pct-scene'],
    });
  }

  resize();
  if (shouldAnimate()) sync();

  return {
    canvas,
    sync,
    setPaused(value) { forcePaused = !!value; sync(); },
    dispose() {
      if (disposed) return;
      disposed = true;
      if (rafId) cancelAnimationFrame(rafId);
      rafId = 0;
      if (onPointerMove) doc.removeEventListener('pointermove', onPointerMove);
      if (onPointerOut) doc.removeEventListener('pointerout', onPointerOut);
      window.removeEventListener('resize', onResize);
      doc.removeEventListener('visibilitychange', onVisibility);
      if (mqReduce && mqReduce.removeEventListener) mqReduce.removeEventListener('change', onReduceChange);
      if (observer) observer.disconnect();
      if (mutations) mutations.disconnect();
      ctx.clearRect(0, 0, view.W, view.H);
    },
  };
}
