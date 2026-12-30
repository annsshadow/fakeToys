// SPDX-License-Identifier: AGPL-3.0-or-later
/* Aurora Fluidity × Quiet Glass — 本地示例交互运行时
   仅服务 docs/design/preview；公共包落地时拆分为 runtime.ts / effects 适配器 */
(() => {
  'use strict';

  const root = document.documentElement;
  const $ = (sel, el = document) => el.querySelector(sel);
  const $$ = (sel, el = document) => Array.from(el.querySelectorAll(sel));
  const mqReduce = window.matchMedia('(prefers-reduced-motion: reduce)');
  const mqFine = window.matchMedia('(hover: hover) and (pointer: fine)');
  const fmt = new Intl.NumberFormat('en-US');

  const DEGRADES = ['none', 'reduce-motion', 'reduce-transparency', 'no-backdrop', 'no-property', 'no-canvas'];
  const DEGRADE_LABEL = { none: '无', 'reduce-motion': '减弱动效', 'reduce-transparency': '降低透明', 'no-backdrop': '无背景滤镜', 'no-property': '无 @property', 'no-canvas': '禁用 Canvas' };
  const SCENE_ZONE = { oa: 'oa', game: 'game', ai: 'ai' };
  const SCENE_TITLE = { oa: 'oa4rust · 工作台', game: 'laiyipao · 数据看板', ai: 'augmentor · 编辑台' };
  const LEVEL_LABEL = ['L0 · 静态', 'L1 · 克制', 'L2 · 平衡', 'L3 · 沉浸'];

  const state = { scene: 'oa', mode: 'dark', motion: 3, material: 'aurora', paused: false, degrade: 'none', boost: false, inspect: false };

  /* ======================================================================
     派生状态
     ====================================================================== */
  function effectiveMotion() {
    if (mqReduce.matches || state.degrade === 'reduce-motion') return 0;
    return state.motion;
  }
  function shouldAnimate() {
    return effectiveMotion() >= 2 && !state.paused && state.degrade !== 'no-canvas' && !document.hidden;
  }

  /* ======================================================================
     Canvas 氛围层：极光软团 + 光尘粒子 + 指针光丝 + 流动光带（全站仅此 1 个）
     ====================================================================== */
  const canvas = $('#pct-atmos');
  const ctx = canvas.getContext('2d');
  const PALETTES = {
    dark: {
      oa: ['#818CF8', '#A78BFA', '#60A5FA', '#22D3EE'],
      game: ['#FF6B35', '#FFD33D', '#FF8659', '#22D3EE', '#F472B6'],
      ai: ['#1677FF', '#40A7FF', '#22D3EE', '#818CF8', '#60A5FA']
    },
    light: {
      oa: ['#4F46E5', '#7C3AED', '#2563EB', '#0891B2'],
      game: ['#C2410C', '#D97706', '#EA580C', '#0891B2', '#DB2777'],
      ai: ['#0958D9', '#1677FF', '#0891B2', '#4F46E5', '#2563EB']
    }
  };
  const ORBS = [
    { cx: .18, cy: .26, r: .46, sx: .00011, sy: .00016, ph: 0, idx: 0 },
    { cx: .82, cy: .22, r: .40, sx: .00014, sy: .00010, ph: 1.7, idx: 1 },
    { cx: .64, cy: .82, r: .44, sx: .00009, sy: .00013, ph: 3.1, idx: 2 }
  ];
  const view = { W: 0, H: 0, DPR: 1 };
  const pointer = { x: -9999, y: -9999, active: false };
  const stats = { fps: 60, frames: 0, ft: 0, particles: 0 };
  let particles = [];
  let rafId = 0;
  let lastTs = 0;

  function hexToRgba(hex, a) {
    const n = parseInt(hex.slice(1), 16);
    return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`;
  }
  function palette() { return (PALETTES[state.mode] || PALETTES.dark)[state.scene] || PALETTES.dark.oa; }
  function particleTarget() {
    const eff = effectiveMotion();
    if (eff >= 3) return state.scene === 'game' ? 88 : 68;
    if (eff === 2) return 48;
    return 36;
  }
  function resizeCanvas() {
    view.DPR = Math.min(window.devicePixelRatio || 1, 2);
    view.W = window.innerWidth;
    view.H = window.innerHeight;
    canvas.width = Math.round(view.W * view.DPR);
    canvas.height = Math.round(view.H * view.DPR);
    ctx.setTransform(view.DPR, 0, 0, view.DPR, 0, 0);
  }
  function seedParticles(force) {
    const n = particleTarget();
    if (!force && particles.length === n) { particles.forEach((p, i) => { p.c = palette()[i % palette().length]; }); return; }
    const pal = palette();
    particles = Array.from({ length: n }, (_, i) => ({
      x: Math.random() * view.W,
      y: Math.random() * view.H,
      r: .7 + Math.random() * 2.1,
      vx: (Math.random() - .5) * .16,
      vy: -(0.06 + Math.random() * .24),
      a: .22 + Math.random() * .5,
      tw: Math.random() * Math.PI * 2,
      tws: .004 + Math.random() * .01,
      c: pal[i % pal.length]
    }));
    stats.particles = n;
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
    if (!W || !H) return;
    const pal = palette();
    const light = state.mode === 'light';
    const boost = state.boost ? 1.35 : 1;
    const baseA = (light ? .55 : 1) * (state.scene === 'game' ? 1.1 : .9);
    ctx.clearRect(0, 0, W, H);
    ctx.save();

    // 1) 缓慢呼吸的极光软团
    for (const o of ORBS) {
      const t = staticFrame ? 0 : ts;
      const cx = (o.cx + Math.sin(t * o.sx + o.ph) * .06) * W;
      const cy = (o.cy + Math.cos(t * o.sy + o.ph * 1.3) * .05) * H;
      const rad = o.r * Math.min(W, H) * (1 + Math.sin(t * .0002 + o.ph) * .08);
      const col = pal[o.idx % pal.length];
      const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, rad);
      g.addColorStop(0, hexToRgba(col, (light ? .07 : .13) * baseA * boost));
      g.addColorStop(.55, hexToRgba(col, (light ? .025 : .05) * baseA * boost));
      g.addColorStop(1, hexToRgba(col, 0));
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, W, H);
    }

    // 2) 流动光带（game 场景最明显，其余克制）
    ctx.globalCompositeOperation = light ? 'source-over' : 'lighter';
    const ribbonCount = state.scene === 'game' ? 3 : 2;
    for (let r = 0; r < ribbonCount; r++) {
      const col = pal[r % pal.length];
      const yBase = H * (.28 + r * .22);
      const amp = H * (state.scene === 'game' ? .075 : .045);
      const grad = ctx.createLinearGradient(0, 0, W, 0);
      grad.addColorStop(0, hexToRgba(col, 0));
      grad.addColorStop(.3, hexToRgba(col, (light ? .06 : .14) * baseA));
      grad.addColorStop(.7, hexToRgba(col, (light ? .05 : .12) * baseA));
      grad.addColorStop(1, hexToRgba(col, 0));
      ctx.strokeStyle = grad;
      ctx.lineWidth = 1.4 + r * .6;
      ctx.beginPath();
      const t = staticFrame ? 0 : ts;
      for (let x = -40; x <= W + 40; x += 36) {
        const y = yBase + Math.sin(x * .0042 + t * .00028 + r * 1.9) * amp + Math.sin(x * .0091 - t * .00017 + r) * amp * .35;
        if (x === -40) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }

    // 3) 光尘粒子 + 近距离连线
    const linkDist = 108;
    for (let i = 0; i < particles.length; i++) {
      const p = particles[i];
      const tw = staticFrame ? 1 : (.62 + .38 * Math.sin(p.tw));
      const alpha = p.a * baseA * tw;
      ctx.fillStyle = hexToRgba(p.c, Math.min(.85, alpha));
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx.fill();
      if (!light && p.r > 1.8) {
        ctx.fillStyle = hexToRgba(p.c, alpha * .16);
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r * 3.4, 0, Math.PI * 2);
        ctx.fill();
      }
      for (let j = i + 1; j < particles.length; j++) {
        const q = particles[j];
        const dx = p.x - q.x, dy = p.y - q.y;
        const d2 = dx * dx + dy * dy;
        if (d2 < linkDist * linkDist) {
          const a = (1 - Math.sqrt(d2) / linkDist) * (light ? .07 : .12) * baseA;
          ctx.strokeStyle = hexToRgba(pal[0], a);
          ctx.lineWidth = 1;
          ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); ctx.stroke();
        }
      }
    }

    // 4) 指针光丝（仅精确指针且 L2+ 点亮）
    if (pointer.active && effectiveMotion() >= 2 && mqFine.matches) {
      const R = 180;
      for (const p of particles) {
        const dx = p.x - pointer.x, dy = p.y - pointer.y;
        const d = Math.hypot(dx, dy);
        if (d < R) {
          const a = (1 - d / R) * (light ? .22 : .38);
          ctx.strokeStyle = hexToRgba(pal[1 % pal.length], a);
          ctx.lineWidth = 1;
          ctx.beginPath(); ctx.moveTo(pointer.x, pointer.y); ctx.lineTo(p.x, p.y); ctx.stroke();
        }
      }
      const pg = ctx.createRadialGradient(pointer.x, pointer.y, 0, pointer.x, pointer.y, 120);
      pg.addColorStop(0, hexToRgba(pal[0], light ? .10 : .16));
      pg.addColorStop(1, hexToRgba(pal[0], 0));
      ctx.fillStyle = pg;
      ctx.beginPath(); ctx.arc(pointer.x, pointer.y, 120, 0, Math.PI * 2); ctx.fill();
    }
    ctx.restore();
  }
  function frame(now) {
    rafId = 0;
    if (!shouldAnimate()) return;
    const dt = Math.min(48, Math.max(1, now - lastTs));
    lastTs = now;
    stepParticles(dt);
    draw(now, false);
    stats.frames++;
    stats.ft += dt;
    if (stats.ft >= 500) {
      stats.fps = Math.round((stats.frames * 1000) / stats.ft);
      stats.frames = 0;
      stats.ft = 0;
      if (state.inspect) refreshInspect();
    }
    rafId = requestAnimationFrame(frame);
  }
  function syncCanvas(forceSeed) {
    const noCanvas = state.degrade === 'no-canvas';
    canvas.style.display = noCanvas ? 'none' : '';
    if (noCanvas) {
      if (rafId) cancelAnimationFrame(rafId);
      rafId = 0;
      stats.fps = 0;
      if (state.inspect) refreshInspect();
      return;
    }
    if (forceSeed) seedParticles(true);
    if (shouldAnimate()) {
      if (!rafId) { lastTs = performance.now(); rafId = requestAnimationFrame(frame); }
    } else {
      if (rafId) cancelAnimationFrame(rafId);
      rafId = 0;
      stats.fps = 0;
      draw(performance.now(), true);
    }
  }
  window.addEventListener('resize', () => {
    resizeCanvas();
    seedParticles(true);
    if (!shouldAnimate()) draw(performance.now(), true);
  }, { passive: true });
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden && shouldAnimate() && !rafId) { lastTs = performance.now(); rafId = requestAnimationFrame(frame); }
  });

  /* ======================================================================
     应用状态
     ====================================================================== */
  let revealObserver = null;
  let sceneEnterTimer = 0;
  let activeTransition = null;
  const counterRafs = new WeakMap();

  /* FX-20：过渡期间任何新输入先跳过在途过渡，避免伪元素命中锁吞掉点击 */
  function finishViewTransition() {
    if (!activeTransition) return;
    const vt = activeTransition;
    activeTransition = null;
    try { vt.skipTransition(); } catch (_) { /* 过渡已结束 */ }
  }
  document.addEventListener('pointerdown', finishViewTransition, true);
  document.addEventListener('keydown', finishViewTransition, true);

  function apply(opts = {}) {
    const eff = effectiveMotion();
    root.dataset.pctTheme = state.mode;
    root.dataset.pctMode = state.mode;
    root.dataset.pctScene = state.scene;
    root.dataset.pctZone = SCENE_ZONE[state.scene];
    root.dataset.pctMotion = String(eff);
    root.dataset.pctMaterial = state.material;
    root.dataset.pctPaused = String(state.paused);
    root.dataset.pctDegrade = state.degrade;
    root.dataset.pctBoost = String(state.boost);
    /* 品牌时刻只叠加倍率；基础亮度由 effects.css 按场景/主题调音，二者相乘 */
    root.style.setProperty('--pct-boost-mult', state.boost ? '1.55' : '1');
    root.style.setProperty('--pct-canvas-opacity', state.degrade === 'no-canvas' ? '0' : '1');

    // 导航与场景
    $$('.pct-nav-item').forEach(b => {
      if (b.dataset.goScene === state.scene) b.setAttribute('aria-current', 'page');
      else b.removeAttribute('aria-current');
    });
    $$('.pct-scene-view').forEach(sec => {
      const on = sec.dataset.scene === state.scene;
      sec.classList.toggle('is-active', on);
      sec.setAttribute('aria-hidden', String(!on));
    });
    if (opts.entrance) {
      const sec = $(`.pct-scene-view[data-scene="${state.scene}"]`);
      if (sec) {
        sec.classList.remove('is-entering');
        void sec.offsetWidth;
        if (eff >= 2) sec.classList.add('is-entering');
        clearTimeout(sceneEnterTimer);
        sceneEnterTimer = setTimeout(() => sec.classList.remove('is-entering'), 320);
      }
    }
    document.title = `${SCENE_TITLE[state.scene]} · Aurora Glass 2026`;

    // 控制条状态
    $$('[data-set-scene]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.setScene === state.scene)));
    $$('[data-set-mode]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.setMode === state.mode)));
    const pauseBtn = $('#pct-pause-btn');
    pauseBtn.setAttribute('aria-pressed', String(state.paused));
    pauseBtn.textContent = state.paused ? '▶' : '⏸';
    pauseBtn.setAttribute('aria-label', state.paused ? '继续环境动效' : '暂停环境动效');
    pauseBtn.title = state.paused ? '继续 A 层环境动效（P）' : '暂停 A 层环境动效（P）';
    const themeBtn = $('#pct-theme-toggle');
    themeBtn.textContent = state.mode === 'dark' ? '☾' : '☀';
    themeBtn.setAttribute('aria-label', state.mode === 'dark' ? '切换为亮色主题' : '切换为暗色主题');
    themeBtn.title = state.mode === 'dark' ? '切换为亮色主题' : '切换为暗色主题';
    const boostBtn = $('[data-fx="boost"]');
    if (boostBtn) {
      boostBtn.setAttribute('aria-pressed', String(state.boost));
      boostBtn.textContent = state.boost ? '✦ 品牌时刻已点亮' : '✦ 点亮品牌时刻';
    }

    syncCanvas(opts.reseed);
    if (opts.entrance) {
      runCounters();
      animateProgress();
      armReveals();
    }
    if (state.inspect) refreshInspect();
  }

  /* ---------- 数字滚动（L2+，尊重暂停/减弱） ---------- */
  function formatCount(val, decimals) {
    return fmt.format(Number(val.toFixed(decimals)));
  }
  function stopCounter(el) {
    const raf = counterRafs.get(el);
    if (raf) cancelAnimationFrame(raf);
    counterRafs.delete(el);
    el.dataset.animating = 'false';
  }
  function runCounters(scope) {
    const eff = effectiveMotion();
    const els = $$('[data-count]', scope || document);
    for (const el of els) {
      stopCounter(el);
      const target = () => parseFloat(el.dataset.count);
      const decimals = parseInt(el.dataset.decimals || '0', 10);
      const unit = el.querySelector('.pct-kpi-unit');
      const unitHtml = unit ? unit.outerHTML : '';
      if (eff < 2) { el.innerHTML = formatCount(target(), decimals) + unitHtml; continue; }
      const start = performance.now();
      const dur = 720;
      el.dataset.animating = 'true';
      const tick = (now) => {
        const p = Math.min(1, (now - start) / dur);
        const eased = 1 - Math.pow(1 - p, 3);
        const cur = target();
        el.innerHTML = formatCount(cur * eased, decimals) + unitHtml;
        if (p < 1) counterRafs.set(el, requestAnimationFrame(tick));
        else { counterRafs.delete(el); el.dataset.animating = 'false'; el.innerHTML = formatCount(cur, decimals) + unitHtml; }
      };
      counterRafs.set(el, requestAnimationFrame(tick));
    }
  }
  function animateProgress() {
    const eff = effectiveMotion();
    const bars = $$('.pct-scene-view.is-active .pct-progress-glow');
    for (const bar of bars) {
      const target = bar.style.getPropertyValue('--pct-progress') || '0%';
      const fill = bar.querySelector('.pct-progress-fill');
      if (!fill) continue;
      if (eff < 2) { fill.style.width = target; continue; }
      fill.style.transition = 'none';
      fill.style.width = '0%';
      void fill.offsetWidth;
      fill.style.transition = '';
      requestAnimationFrame(() => { fill.style.width = target; });
    }
  }

  /* ---------- 一次性入场（IntersectionObserver） ---------- */
  function armReveals() {
    const eff = effectiveMotion();
    const items = $$('.pct-reveal');
    if (!revealObserver) {
      revealObserver = new IntersectionObserver((entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add('is-visible');
            revealObserver.unobserve(entry.target);
          }
        }
      }, { rootMargin: '0px 0px -6% 0px', threshold: .05 });
    }
    for (const el of items) {
      const inActive = !!el.closest('.pct-scene-view.is-active');
      if (eff >= 2 && inActive) {
        if (!el.classList.contains('is-visible')) {
          el.classList.add('pct-armed');
          el.classList.remove('is-visible');
          revealObserver.observe(el);
          // 已在视口内立即显示，避免空白等待
          const r = el.getBoundingClientRect();
          if (r.top < window.innerHeight && r.bottom > 0) {
            requestAnimationFrame(() => requestAnimationFrame(() => el.classList.add('is-visible')));
          }
        }
      } else {
        el.classList.remove('pct-armed', 'is-visible');
      }
    }
  }

  /* ---------- 场景 / 模式 / 档位操作 ---------- */
  function switchScene(scene, origin) {
    if (!(scene in SCENE_TITLE) || scene === state.scene) return;
    const commit = () => { state.scene = scene; apply({ entrance: true, reseed: true }); };
    const eff = effectiveMotion();
    /* Dock 为连续控制区，跳过 FX-20 避免 320ms 命中锁；顶栏/快捷键/命令面板保留圆形扩散 */
    const eventLike = origin && typeof origin.clientX === 'number' ? origin : (origin && origin.target);
    const el = origin instanceof Element ? origin : (eventLike && eventLike.target instanceof Element ? eventLike.target : null);
    const fromDock = Boolean(el && el.closest('#pct-dock'));
    finishViewTransition();
    if (typeof document.startViewTransition === 'function' && eff >= 2 && !mqReduce.matches && !fromDock) {
      const rect = el ? el.getBoundingClientRect() : null;
      const x = eventLike && eventLike.clientX > 0 ? eventLike.clientX : (rect ? rect.left + rect.width / 2 : window.innerWidth / 2);
      const y = eventLike && eventLike.clientY > 0 ? eventLike.clientY : (rect ? rect.top + rect.height / 2 : 40);
      root.style.setProperty('--pct-vt-x', `${Math.round(x)}px`);
      root.style.setProperty('--pct-vt-y', `${Math.round(y)}px`);
      try {
        const vt = document.startViewTransition(commit);
        activeTransition = vt;
        vt.finished.then(() => { if (activeTransition === vt) activeTransition = null; },
                         () => { if (activeTransition === vt) activeTransition = null; });
      } catch (_) { commit(); }
    } else {
      commit();
    }
  }
  function setMode(mode) {
    if (mode !== 'dark' && mode !== 'light') return;
    state.mode = mode;
    apply({ reseed: true });
  }
  function setMotion(level) {
    const n = Math.max(0, Math.min(3, Number(level) || 0));
    state.motion = n;
    if (n >= 2) state.paused = false;
    apply({ reseed: true, entrance: n >= 2 });
  }
  function setMaterial(material) {
    state.material = material === 'solid' ? 'solid' : 'aurora';
    apply();
  }
  function togglePause() {
    state.paused = !state.paused;
    apply();
    toast(state.paused ? '已暂停 A 层环境动效；按钮、命令面板等 B/C 层交互照常' : '已继续环境动效', 'info');
  }
  function cycleDegrade() {
    const i = DEGRADES.indexOf(state.degrade);
    state.degrade = DEGRADES[(i + 1) % DEGRADES.length];
    apply({ reseed: true });
    toast(`降级模拟：${DEGRADE_LABEL[state.degrade]}（生效档位 L${effectiveMotion()}）`, 'info');
  }
  function toggleBoost() {
    state.boost = !state.boost;
    apply();
    toast(state.boost ? '品牌时刻已点亮：极光亮度与光晕增强（FX-04）' : '已恢复日常极光强度', 'success');
  }
  function resetAll() {
    state.scene = 'oa'; state.mode = 'dark'; state.motion = 3; state.material = 'aurora';
    state.paused = false; state.degrade = 'none'; state.boost = false;
    apply({ entrance: true, reseed: true });
    toast('已重置为默认体验：OA · 暗色 · 极光玻璃', 'success');
  }

  /* ======================================================================
     检查面板
     ====================================================================== */
  function refreshInspect() {
    const panel = $('#pct-inspect');
    if (!state.inspect) return;
    const cs = getComputedStyle(root);
    const eff = effectiveMotion();
    const anims = typeof document.getAnimations === 'function'
      ? document.getAnimations().filter(a => a.playState === 'running').length : 'n/a';
    const rows = [
      ['场景', `${state.scene} · ${SCENE_TITLE[state.scene]}`],
      ['明暗', state.mode === 'dark' ? '暗色' : '亮色'],
      ['氛围', '极光玻璃 · 满档'],
      ['backdrop-filter', CSS.supports('backdrop-filter', 'blur(1px)') ? '支持' : '不支持（已回退实底）'],
      ['Canvas 粒子', `${stats.particles} 个`],
      ['估算 FPS', shouldAnimate() ? `${stats.fps}` : '静止帧'],
      ['运行中动画', String(anims)],
      ['运行中过渡', String(document.getAnimations ? document.getAnimations().filter(a => a instanceof CSSTransition && a.playState === 'running').length : 'n/a')],
      ['--pct-accent-fill', cs.getPropertyValue('--pct-accent-fill').trim()],
      ['--pct-glow-strength', cs.getPropertyValue('--pct-glow-strength').trim()],
      ['--pct-aurora-opacity', cs.getPropertyValue('--pct-aurora-opacity').trim()],
      ['--pct-dur-ambient', cs.getPropertyValue('--pct-dur-ambient').trim()],
      ['--pct-motion-scale', cs.getPropertyValue('--pct-motion-scale').trim()]
    ];
    const dl = $('#pct-inspect-kv');
    dl.replaceChildren();
    for (const [k, v] of rows) {
      const dt = document.createElement('dt'); dt.textContent = k;
      const dd = document.createElement('dd'); dd.textContent = v;
      dl.append(dt, dd);
    }
    const sw = $('#pct-inspect-swatches');
    sw.replaceChildren();
    for (const name of ['--pct-accent-fill', '--pct-accent-ink', '--pct-on-accent', '--pct-bg-base', '--pct-surface', '--pct-text-primary', '--pct-border-hairline', '--pct-rarity-legendary']) {
      const s = document.createElement('span');
      s.className = 'pct-swatch';
      s.style.background = `var(${name})`;
      s.title = `${name}: ${cs.getPropertyValue(name).trim()}`;
      sw.append(s);
    }
  }
  function toggleInspect(force) {
    state.inspect = typeof force === 'boolean' ? force : !state.inspect;
    const panel = $('#pct-inspect');
    panel.classList.toggle('is-open', state.inspect);
    panel.setAttribute('aria-hidden', String(!state.inspect));
    $('#pct-inspect-toggle').setAttribute('aria-expanded', String(state.inspect));
    $('#pct-inspect-toggle').setAttribute('aria-pressed', String(state.inspect));
    if (state.inspect) refreshInspect();
  }
  setInterval(() => { if (state.inspect) refreshInspect(); }, 900);

  /* ======================================================================
     Toast
     ====================================================================== */
  const toastBox = $('#pct-toasts');
  function toast(message, kind = 'info') {
    const el = document.createElement('div');
    el.className = `pct-toast pct-glass-strong${kind === 'danger' ? ' pct-toast--danger' : kind === 'success' ? ' pct-toast--success' : ''}`;
    el.setAttribute('role', kind === 'danger' ? 'alert' : 'status');
    const dot = document.createElement('span');
    dot.className = 'pct-toast-dot'; dot.setAttribute('aria-hidden', 'true');
    const text = document.createElement('span');
    text.textContent = message;
    el.append(dot, text);
    toastBox.append(el);
    while (toastBox.children.length > 3) toastBox.firstElementChild.remove();
    const ttl = kind === 'danger' ? 8000 : 4000;
    let timer = setTimeout(() => el.remove(), ttl);
    el.addEventListener('mouseenter', () => clearTimeout(timer));
    el.addEventListener('mouseleave', () => { timer = setTimeout(() => el.remove(), 1200); });
  }

  /* ======================================================================
     命令面板（§7.8 契约：combobox / listbox / option / aria-activedescendant）
     ====================================================================== */
  const scrim = $('#pct-command-scrim');
  const dialog = $('#pct-command');
  const cmdInput = $('#pct-cmd-input');
  const cmdList = $('#pct-cmd-list');
  const cmdEmpty = $('#pct-cmd-empty');
  const cmdCount = $('#pct-cmd-count');
  const inertTargets = [document.querySelector('.pct-topbar'), $('#pct-main'), $('#pct-dock'), $('#pct-inspect')];
  let paletteOpen = false;
  let paletteTrigger = null;
  let paletteVisible = [];
  let paletteIndex = 0;
  let paletteTimer = 0;
  let pendingQuery = '';
  const recent = [];

  function commandCatalog() {
    const isDark = state.mode === 'dark';
    return [
      { group: '页面', icon: '◈', label: '前往 oa4rust 工作台', meta: '1', keywords: 'oa oa4rust 审批 工作台 首页', run: () => switchScene('oa') },
      { group: '页面', icon: '✧', label: '前往 laiyipao 数据看板', meta: '2', keywords: 'game laiyipao 游戏 赛季 数据看板', run: () => switchScene('game') },
      { group: '页面', icon: '⌘', label: '前往 augmentor 编辑台', meta: '3', keywords: 'ai augmentor 编辑 代码 工作区', run: () => switchScene('ai') },
      { group: '页面', icon: '◎', label: state.inspect ? '关闭主题检查面板' : '打开主题检查面板', meta: '⌘I', keywords: 'inspect 检查 面板 令牌 对比度', run: () => toggleInspect() },
      { group: '外观', icon: '◐', label: isDark ? '切换为亮色主题' : '切换为暗色主题', meta: '明暗', keywords: 'light dark 亮色 暗色 主题 切换', run: () => { setMode(isDark ? 'light' : 'dark'); toast(isDark ? '已切换为亮色 · 暖纸底 + 白色实面卡' : '已切换为暗色 · 深墨底 + 极光', 'success'); } },
      { group: '外观', icon: '✦', label: state.boost ? '关闭品牌时刻增亮' : '点亮品牌时刻（FX-04）', meta: 'FX', keywords: 'boost 品牌 时刻 极光 增亮 game', run: () => toggleBoost() },
      { group: '外观', icon: '⧉', label: '复制当前主题组合', meta: '复制', keywords: 'copy 复制 组合 分享 参数', run: () => {
          const combo = `scene=${state.scene}&mode=${state.mode}&material=aurora&paused=${state.paused}`;
          const done = () => toast(`已复制组合：${combo}`, 'success');
          if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(combo).then(done, () => toast(combo, 'info'));
          else { const ta = document.createElement('textarea'); ta.value = combo; ta.style.position = 'fixed'; ta.style.opacity = '0'; document.body.append(ta); ta.select(); try { document.execCommand('copy'); done(); } catch (_) { toast(combo, 'info'); } ta.remove(); }
        } },
      { group: '动效', icon: '⏸', label: state.paused ? '继续环境动效' : '暂停环境动效（仅 A 层）', meta: 'P', keywords: 'pause 暂停 继续 冻结 动效 motion', run: () => togglePause() },
      { group: '动效', icon: '↺', label: '重置为默认体验', meta: '重置', keywords: 'reset 重置 默认 恢复', run: () => resetAll() },
      { group: '帮助', icon: '?', label: '查看键盘快捷键', meta: '?', keywords: 'help 帮助 快捷键 键盘 说明', run: () => toast('Ctrl/⌘ K 命令面板 · 1/2/3 切换场景 · P 暂停环境动效 · Esc 关闭浮层', 'info') },
      { group: '帮助', icon: 'ⓘ', label: '关于本示例', meta: 'About', keywords: 'about 关于 示例 版本 说明', run: () => toast('Aurora Glass 2026 · 纯本地高保真示例，零外部依赖，不改动三项目代码', 'info') }
    ];
  }

  function highlight(label, query) {
    const frag = document.createDocumentFragment();
    if (!query) { frag.append(document.createTextNode(label)); return frag; }
    const lower = label.toLowerCase();
    const q = query.toLowerCase();
    let from = 0, idx;
    while ((idx = lower.indexOf(q, from)) !== -1) {
      if (idx > from) frag.append(document.createTextNode(label.slice(from, idx)));
      const mark = document.createElement('mark');
      mark.textContent = label.slice(idx, idx + q.length);
      frag.append(mark);
      from = idx + q.length;
    }
    if (from < label.length) frag.append(document.createTextNode(label.slice(from)));
    return frag;
  }

  function filterCommands(query) {
    const q = query.trim().toLowerCase();
    const all = commandCatalog();
    let matched = all.filter(c => !q || c.label.toLowerCase().includes(q) || c.keywords.toLowerCase().includes(q) || c.group.toLowerCase().includes(q));
    if (!q && recent.length) {
      const ordered = [];
      for (const key of recent) {
        const found = matched.find(c => c.label === key);
        if (found) ordered.push({ ...found, group: '最近使用' });
      }
      for (const c of matched) if (!recent.includes(c.label)) ordered.push(c);
      matched = ordered;
    }
    return matched;
  }

  function renderPalette(query) {
    paletteVisible = filterCommands(query);
    if (paletteIndex >= paletteVisible.length) paletteIndex = 0;
    if (paletteIndex < 0) paletteIndex = Math.max(0, paletteVisible.length - 1);
    cmdList.replaceChildren();
    let lastGroup = '';
    paletteVisible.forEach((cmd, i) => {
      if (cmd.group !== lastGroup) {
        lastGroup = cmd.group;
        const head = document.createElement('li');
        head.className = 'pct-command-group';
        head.setAttribute('role', 'presentation');
        head.textContent = cmd.group;
        cmdList.append(head);
      }
      const li = document.createElement('li');
      li.className = 'pct-command-item';
      li.id = `pct-cmd-opt-${i + 1}`;
      li.setAttribute('role', 'option');
      li.setAttribute('aria-selected', String(i === paletteIndex));
      li.dataset.index = String(i);
      const icon = document.createElement('span'); icon.className = 'pct-command-icon'; icon.setAttribute('aria-hidden', 'true'); icon.textContent = cmd.icon;
      const label = document.createElement('span'); label.className = 'pct-command-label'; label.append(highlight(cmd.label, query.trim()));
      const meta = document.createElement('span'); meta.className = 'pct-command-meta'; meta.textContent = cmd.meta;
      li.append(icon, label, meta);
      cmdList.append(li);
    });
    if (paletteVisible.length) {
      cmdInput.setAttribute('aria-activedescendant', `pct-cmd-opt-${paletteIndex + 1}`);
      cmdEmpty.textContent = '';
    } else {
      cmdInput.removeAttribute('aria-activedescendant');
      cmdEmpty.textContent = `没有匹配「${query.trim()}」的命令。试试：模型设置、发布、亮色、暂停、降级…`;
    }
    cmdCount.textContent = paletteVisible.length ? `${paletteVisible.length} 条结果` : '0 条结果';
    const active = cmdList.querySelector('[aria-selected="true"]');
    if (active && active.scrollIntoView) active.scrollIntoView({ block: 'nearest' });
  }

  function setActive(i) {
    if (!paletteVisible.length) return;
    const n = paletteVisible.length;
    paletteIndex = ((i % n) + n) % n;
    $$('.pct-command-item', cmdList).forEach((li, idx) => li.setAttribute('aria-selected', String(idx === paletteIndex)));
    cmdInput.setAttribute('aria-activedescendant', `pct-cmd-opt-${paletteIndex + 1}`);
    const active = cmdList.querySelector('[aria-selected="true"]');
    if (active && active.scrollIntoView) active.scrollIntoView({ block: 'nearest' });
  }

  function flushPalette() {
    clearTimeout(paletteTimer);
    paletteTimer = 0;
    const q = cmdInput.value;
    pendingQuery = q;
    paletteIndex = 0;
    renderPalette(q);
  }

  function openPalette(trigger, initialQuery = '') {
    if (paletteOpen) return;
    paletteOpen = true;
    paletteTrigger = trigger || document.activeElement;
    const sbw = window.innerWidth - root.clientWidth;
    document.body.style.paddingRight = sbw > 0 ? `${sbw}px` : '';
    root.dataset.pctLock = 'true';
    scrim.hidden = false;
    scrim.classList.add('is-open');
    for (const el of inertTargets) { if (el) el.inert = true; }
    cmdInput.value = initialQuery;
    cmdInput.setAttribute('aria-expanded', 'true');
    paletteIndex = 0;
    flushPalette();
    requestAnimationFrame(() => cmdInput.focus({ preventScroll: true }));
  }

  function closePalette(restoreFocus = true) {
    if (!paletteOpen) return;
    paletteOpen = false;
    clearTimeout(paletteTimer);
    paletteTimer = 0;
    scrim.classList.remove('is-open');
    scrim.hidden = true;
    delete root.dataset.pctLock;
    document.body.style.paddingRight = '';
    for (const el of inertTargets) { if (el) el.inert = false; }
    cmdInput.setAttribute('aria-expanded', 'false');
    cmdInput.removeAttribute('aria-activedescendant');
    if (restoreFocus) {
      const target = paletteTrigger && paletteTrigger.isConnected ? paletteTrigger : $('#pct-main');
      if (target && target.focus) target.focus({ preventScroll: true });
    }
  }

  function runCommand(index) {
    const cmd = paletteVisible[index];
    if (!cmd) return;
    const label = cmd.label;
    const i = recent.indexOf(label);
    if (i !== -1) recent.splice(i, 1);
    recent.unshift(label);
    if (recent.length > 5) recent.pop();
    closePalette(false);
    cmd.run();
    const main = $('#pct-main');
    if (main) main.focus({ preventScroll: true });
  }

  cmdInput.addEventListener('input', () => {
    pendingQuery = cmdInput.value;
    clearTimeout(paletteTimer);
    paletteTimer = setTimeout(flushPalette, 70);
  });
  cmdInput.addEventListener('keydown', (e) => {
    if (paletteTimer) flushPalette();
    switch (e.key) {
      case 'ArrowDown': e.preventDefault(); setActive(paletteIndex + 1); break;
      case 'ArrowUp': e.preventDefault(); setActive(paletteIndex - 1); break;
      case 'Home': e.preventDefault(); setActive(0); break;
      case 'End': e.preventDefault(); setActive(paletteVisible.length - 1); break;
      case 'Enter': e.preventDefault(); runCommand(paletteIndex); break;
      case 'Escape': e.preventDefault(); e.stopPropagation(); closePalette(); break;
      case 'Tab': e.preventDefault(); cmdInput.focus({ preventScroll: true }); break;
      default: break;
    }
  });
  cmdList.addEventListener('mousemove', (e) => {
    const li = e.target.closest('.pct-command-item');
    if (!li) return;
    const idx = Number(li.dataset.index);
    if (idx !== paletteIndex) { paletteIndex = idx; setActive(idx); }
  });
  cmdList.addEventListener('click', (e) => {
    const li = e.target.closest('.pct-command-item');
    if (!li) return;
    runCommand(Number(li.dataset.index));
  });
  scrim.addEventListener('mousedown', (e) => { if (e.target === scrim) closePalette(); });

  document.addEventListener('keydown', (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      if (paletteOpen) closePalette(); else openPalette(document.activeElement);
      return;
    }
    if (paletteOpen) {
      if (e.key === 'Escape') { e.preventDefault(); closePalette(); }
      return;
    }
    const t = e.target;
    const typing = t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable);
    if (typing || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === '1') switchScene('oa');
    else if (e.key === '2') switchScene('game');
    else if (e.key === '3') switchScene('ai');
    else if (e.key === 'p' || e.key === 'P') { if (effectiveMotion() >= 1) togglePause(); }
    else if (e.key === '?') { e.preventDefault(); openPalette(document.activeElement, '快捷'); }
  });

  /* ======================================================================
     指针：Spotlight 坐标 + 卡片 3D tilt + Canvas 指针光丝
     ====================================================================== */
  window.addEventListener('pointermove', (e) => {
    pointer.x = e.clientX; pointer.y = e.clientY; pointer.active = true;
    if (e.pointerType === 'touch') return;
    const spot = e.target.closest ? e.target.closest('.pct-spotlight') : null;
    if (spot) {
      const r = spot.getBoundingClientRect();
      spot.style.setProperty('--pct-mx', `${((e.clientX - r.left) / r.width * 100).toFixed(1)}%`);
      spot.style.setProperty('--pct-my', `${((e.clientY - r.top) / r.height * 100).toFixed(1)}%`);
    }
    if (mqFine.matches && effectiveMotion() >= 2) {
      const tilt = e.target.closest ? e.target.closest('.pct-tilt') : null;
      if (tilt) {
        const r = tilt.getBoundingClientRect();
        const px = (e.clientX - r.left) / r.width - .5;
        const py = (e.clientY - r.top) / r.height - .5;
        tilt.style.setProperty('--pct-rx', `${(-py * 6).toFixed(2)}deg`);
        tilt.style.setProperty('--pct-ry', `${(px * 6).toFixed(2)}deg`);
      }
    }
  }, { passive: true });
  document.addEventListener('pointerleave', () => { pointer.active = false; });
  document.addEventListener('pointerover', (e) => {
    // 离开 tilt 卡时复位
    const from = e.relatedTarget && e.relatedTarget.closest ? e.relatedTarget.closest('.pct-tilt') : null;
    if (from && !(e.target.closest && e.target.closest('.pct-tilt') === from)) {
      from.style.setProperty('--pct-rx', '0deg'); from.style.setProperty('--pct-ry', '0deg');
    }
  });
  window.addEventListener('blur', () => { pointer.active = false; });

  /* ======================================================================
     控件与内容交互
     ====================================================================== */
  /* ---------- 编辑器：文件标签 / 文件树真实切换代码内容 ---------- */
  const workbenchCode = $('.pct-code code');
  const workbenchStatus = $('#pct-workbench-status');
  const fileCode = {
    'tokens.css': workbenchCode.innerHTML,
    'effects.css': `<span class="c">/* effects.css · 极光漂移只作用于装饰层 */</span>
<span class="k">:root</span> {
  <span class="f">--pct-aurora-opacity</span>: .22;
  <span class="f">--pct-dur-ambient</span>: 24s;
  <span class="f">--pct-ease-in-out</span>: cubic-bezier(.65, 0, .35, 1);
}
<span class="del"><span class="ln">06</span>  --pct-aurora-blur: blur(42px);</span>
<span class="add"><span class="ln">06</span>  --pct-aurora-blur: blur(56px);</span>
<span class="ln">07</span>
<span class="k">.pct-aurora::before</span> {
  <span class="f">background</span>: <span class="k">var</span>(--pct-aurora-blobs);
  <span class="f">animation</span>: pct-aurora-drift <span class="k">var</span>(--pct-dur-ambient) infinite alternate;
  <span class="f">will-change</span>: transform;
}
<span class="ln">13</span>
<span class="k">@media</span> (<span class="f">prefers-reduced-motion</span>: reduce) {
  <span class="f">.pct-aurora::before</span> { <span class="f">animation</span>: none; }
} <span class="pct-stream-cursor" aria-hidden="true"></span>`,
    'runtime.ts': `<span class="c">// runtime.ts · 档位解析只读系统偏好与降级状态</span>
<span class="k">export type</span> <span class="f">Level</span> = 0 | 1 | 2 | 3;
<span class="k">export interface</span> <span class="f">MotionState</span> {
  motion: Level;
  degrade: <span class="s">"none"</span> | <span class="s">"reduce-motion"</span> | <span class="s">"no-canvas"</span>;
  paused: boolean;
}
<span class="ln">07</span>
<span class="k">export function</span> <span class="f">effectiveMotion</span>(s: MotionState, reduce: boolean): Level {
  <span class="k">if</span> (reduce || s.degrade === <span class="s">"reduce-motion"</span>) <span class="k">return</span> 0;
  <span class="k">return</span> s.motion;
}
<span class="ln">12</span>
<span class="k">export function</span> <span class="f">shouldAnimate</span>(s: MotionState, reduce: boolean): boolean {
  <span class="k">return</span> !s.paused && s.degrade !== <span class="s">"no-canvas"</span> && <span class="f">effectiveMotion</span>(s, reduce) >= 2;
} <span class="pct-stream-cursor" aria-hidden="true"></span>`
  };
  const fileStatus = {
    'tokens.css': 'UTF-8 · CSS · Ln 19, Col 34',
    'effects.css': 'UTF-8 · CSS · Ln 20, Col 2',
    'runtime.ts': 'UTF-8 · TypeScript · Ln 15, Col 2'
  };
  function selectFile(name) {
    if (!fileCode[name]) return;
    $$('.pct-file-tab').forEach(b => b.setAttribute('aria-selected', String(b.textContent.trim() === name)));
    $$('.pct-tree-item').forEach(t => {
      if (t.textContent.trim() === name) t.setAttribute('aria-current', 'true');
      else t.removeAttribute('aria-current');
    });
    workbenchCode.innerHTML = fileCode[name];
    if (workbenchStatus) workbenchStatus.textContent = fileStatus[name];
  }

  let pendingApprovals = 12;
  document.addEventListener('click', (e) => {
    const t = e.target;
    if (!(t instanceof Element)) return;

    const nav = t.closest('[data-go-scene]');
    if (nav) { switchScene(nav.dataset.goScene, e); return; }

    const sceneBtn = t.closest('[data-set-scene]');
    if (sceneBtn) { switchScene(sceneBtn.dataset.setScene, e); return; }

    const modeBtn = t.closest('[data-set-mode]');
    if (modeBtn) { setMode(modeBtn.dataset.setMode, e); return; }

    if (t.closest('#pct-pause-btn')) { togglePause(); return; }
    if (t.closest('#pct-theme-toggle')) { setMode(state.mode === 'dark' ? 'light' : 'dark'); return; }
    if (t.closest('#pct-inspect-toggle')) { toggleInspect(); return; }
    if (t.closest('#pct-cmd-trigger')) { openPalette(t.closest('#pct-cmd-trigger')); return; }

    const boostBtn = t.closest('[data-fx="boost"]');
    if (boostBtn) { toggleBoost(); return; }

    const combo = t.closest('[data-combo]');
    if (combo) {
      const [scene, mode, motion] = combo.dataset.combo.split(',');
      state.scene = scene; state.mode = mode; state.motion = Number(motion); state.paused = false;
      apply({ entrance: true, reseed: true });
      toast(`已切换组合：${SCENE_TITLE[scene]} · ${mode === 'dark' ? '暗色' : '亮色'} · L${motion}`, 'success');
      return;
    }

    const approveBtn = t.closest('[data-approve], [data-reject]');
    if (approveBtn) {
      const row = approveBtn.closest('[data-approval]');
      const actions = approveBtn.closest('.pct-approval-actions');
      const approved = approveBtn.hasAttribute('data-approve');
      const title = row.querySelector('.pct-row-title');
      const badge = title.querySelector('.pct-badge');
      if (badge) { badge.className = `pct-badge ${approved ? 'pct-badge--success' : 'pct-badge--danger'}`; badge.textContent = approved ? '已通过' : '已驳回'; }
      const done = document.createElement('span');
      done.className = 'pct-badge pct-badge--success';
      done.innerHTML = approved ? '<span class="pct-status-dot"></span> 已通过' : '已驳回';
      actions.replaceChildren(done);
      if (pendingApprovals > 0) {
        pendingApprovals--;
        const kpi = $('[data-scene="oa"] .pct-kpi-value');
        if (kpi) {
          stopCounter(kpi);
          kpi.dataset.count = String(pendingApprovals);
          const unit = kpi.querySelector('.pct-kpi-unit');
          kpi.innerHTML = `${pendingApprovals}${unit ? unit.outerHTML : ''}`;
        }
      }
      toast(approved ? '已通过审批，流程进入下一节点' : '已驳回申请，发起人将收到通知', approved ? 'success' : 'info');
      return;
    }

    const segBtn = t.closest('.pct-seg button');
    if (segBtn) {
      $$('button', segBtn.parentElement).forEach(b => b.setAttribute('aria-pressed', String(b === segBtn)));
      if (segBtn.dataset.toast) toast(segBtn.dataset.toast, 'info');
      return;
    }

    const toastBtn = t.closest('[data-toast]');
    if (toastBtn) { toast(toastBtn.dataset.toast, 'success'); return; }

    const tab = t.closest('.pct-file-tab');
    if (tab) { selectFile(tab.textContent.trim()); return; }

    const tree = t.closest('.pct-tree-item');
    if (tree) {
      const name = tree.textContent.trim();
      if (fileCode[name]) { selectFile(name); return; }
      $$('.pct-tree-item', tree.parentElement).forEach(b => b.removeAttribute('aria-current'));
      tree.setAttribute('aria-current', 'true');
    }
  });

  $$('input[type="range"]').forEach(input => {
    const out = $(`[data-out="${input.id}"]`);
    const sync = () => {
      if (!out) return;
      const v = Number(input.value);
      out.textContent = input.id === 'pct-ctx' ? `${v}k` : v.toFixed(2);
    };
    input.addEventListener('input', sync);
    sync();
  });

  /* ======================================================================
     游戏场景实时事件流（流式光标；暂停/减弱时停止追加）
     ====================================================================== */
  const eventLog = $('#pct-event-log');
  const players = ['夜航', '星野拾光', '北岸有雪', '一只团子', '雾屿听风', '南栀北辰'];
  let eventClock = 20 * 3600 + 41 * 60 + 8;
  function stamp(sec) {
    const h = String(Math.floor(sec / 3600) % 24).padStart(2, '0');
    const m = String(Math.floor(sec / 60) % 60).padStart(2, '0');
    const s = String(sec % 60).padStart(2, '0');
    return `${h}:${m}:${s}`;
  }
  setInterval(() => {
    if (state.scene !== 'game' || effectiveMotion() < 2 || state.paused || document.hidden) return;
    eventClock += 4;
    const name = players[Math.floor(Math.random() * players.length)];
    const acts = ['击败了世界首领「熔核巨像」', '抽出 SSR 烬羽', '完成星陨回廊第 9 层', '在竞技场达成五连胜', '解锁赛季限定头像框'];
    const line = document.createElement('div');
    line.className = 'pct-event-line';
    const time = document.createElement('time'); time.textContent = stamp(eventClock);
    const text = document.createElement('span'); text.textContent = `玩家「${name}」${acts[Math.floor(Math.random() * acts.length)]}`;
    const cursor = document.createElement('span'); cursor.className = 'pct-stream-cursor'; cursor.setAttribute('aria-hidden', 'true');
    text.append(cursor);
    line.append(time, text);
    $$('.pct-stream-cursor', eventLog).forEach(c => c.remove());
    eventLog.prepend(line);
    while (eventLog.children.length > 4) eventLog.lastElementChild.remove();
  }, 3200);

  /* ======================================================================
     启动
     ====================================================================== */
  resizeCanvas();
  seedParticles(true);
  mqReduce.addEventListener('change', () => {
    apply({ reseed: true });
    toast(mqReduce.matches ? '检测到系统减弱动效偏好 → 已强制 L0' : '系统减弱动效偏好已关闭 → 恢复所选档位', 'info');
  });
  apply({ reseed: false });
  armReveals();
  runCounters();

  // 暴露只读诊断句柄，便于自动化验收（不影响业务）
  window.__pctDemo = {
    state,
    effectiveMotion,
    openPalette: () => openPalette($('#pct-cmd-trigger')),
    closePalette: () => closePalette(),
    switchScene, setMode, setMotion, setMaterial, togglePause, cycleDegrade, toggleInspect,
    stats: () => ({ ...stats, particles: particles.length })
  };
})();
