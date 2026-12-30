// SPDX-License-Identifier: AGPL-3.0-or-later
/* Shared GLASS — pct-shell v1 主题切换与同步接口（零依赖，ES2020） */
(function (g) {
  'use strict';
  var P = 'pct-shell', V = 1, K = 'pct-theme', T = ['dark', 'light'], S = ['oa', 'game', 'ai'];
  var TYPES = ['pct:ready', 'pct:theme-sync', 'pct:theme-state', 'pct:navigate', 'pct:command'];
  var ok = (v, a) => a.indexOf(v) >= 0, E = () => document.documentElement;
  function read(r) {
    var e = r || E(), t = e.getAttribute('data-pct-theme'), s = e.getAttribute('data-pct-scene');
    return { theme: ok(t, T) ? t : null, scene: ok(s, S) ? s : null, paused: e.getAttribute('data-pct-paused') === 'true' };
  }
  function apply(r, o) {
    var e = r || E(), c = read(e), p = o || {};
    var t = ok(p.theme, T) ? p.theme : c.theme || 'dark', s = ok(p.scene, S) ? p.scene : c.scene;
    var z = typeof p.paused === 'boolean' ? p.paused : c.paused;
    e.setAttribute('data-pct-theme', t);
    if (s) e.setAttribute('data-pct-scene', s);
    if (z) e.setAttribute('data-pct-paused', 'true'); else e.removeAttribute('data-pct-paused');
    var m = document.querySelector('meta[name="theme-color"]');
    if (m) m.content = t === 'dark' ? '#090D16' : '#F6F7FB';
    return read(e);
  }
  function sync(c) {
    c = c || {};
    var r = c.root || E(), o = c.expectedOrigin || location.origin, seen = Object.create(null), n = 0;
    function send(type, payload) {
      var t = c.target;
      if (!t || !t.postMessage) return null;
      var m = { protocol: P, version: V, type: type, id: (c.appId || 'pct') + '-' + (++n) + '-' + Date.now(), payload: payload || {} };
      t.postMessage(m, o);
      return m;
    }
    function on(ev) {
      if (ev.origin !== o || (c.expectedSource && ev.source !== c.expectedSource)) return;
      var m = ev.data;
      if (!m || m.protocol !== P || m.version !== V || !m.id || TYPES.indexOf(m.type) < 0 || seen[m.id]) return;
      seen[m.id] = 1;
      var d = m.payload || {};
      if (m.type === 'pct:theme-sync' && c.applyTheme !== false) apply(r, { theme: d.theme, scene: d.scene, paused: d.paused });
      if (c.onTheme && (m.type === 'pct:theme-sync' || m.type === 'pct:theme-state')) c.onTheme(d, m.type);
      if (m.type === 'pct:ready' && c.onReady) c.onReady(d);
      if (m.type === 'pct:navigate' && c.onNavigate) c.onNavigate(d);
      if (m.type === 'pct:command' && c.onCommand) c.onCommand(d);
    }
    g.addEventListener('message', on, false);
    return {
      send: send,
      sendReady: d => send('pct:ready', d),
      sendThemeState: d => send('pct:theme-state', d || read(r)),
      sendThemeSync: d => send('pct:theme-sync', d),
      destroy: () => g.removeEventListener('message', on, false),
    };
  }
  var mm = q => !!(g.matchMedia && g.matchMedia(q).matches);
  g.PctTheme = {
    PROTOCOL: P, VERSION: V, STORAGE_KEY: K, THEMES: T, SCENES: S,
    applyTheme: apply, readTheme: read,
    prefersReducedMotion: () => mm('(prefers-reduced-motion: reduce)'),
    prefersReducedTransparency: () => mm('(prefers-reduced-transparency: reduce)'),
    supportsBackdropFilter: () => typeof CSS !== 'undefined' && !!CSS.supports && CSS.supports('backdrop-filter', 'blur(1px)'),
    createThemeSync: sync,
  };
  if (typeof module !== 'undefined' && module.exports) module.exports = g.PctTheme;
})(typeof globalThis !== 'undefined' ? globalThis : window);
