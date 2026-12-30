// SPDX-License-Identifier: AGPL-3.0-or-later
// Shared H5 统一顶栏（满档，两个 H5 端共用）
// ES2020；零依赖；禁止外链资源与画布渲染。
// 导出：
//   mountPctH5Topbar({ appId, title, scene, back })  → { dispose }
//   disposePctH5Topbar()                              → 全局卸载
(function (root) {
  'use strict';
  var STORAGE_KEY = 'pct-theme';

  // 读取/写入主题存储（JSON {theme,paused} 或 raw string 兼容）
  function readStored() {
    try {
      var raw = root.localStorage.getItem(STORAGE_KEY);
      if (!raw) return { theme: null, paused: false };
      var parsed = JSON.parse(raw);
      if (parsed && typeof parsed === 'object') {
        return { theme: parsed.theme || null, paused: !!parsed.paused };
      }
      return { theme: raw, paused: false };
    } catch (e) {
      try { return { theme: root.localStorage.getItem(STORAGE_KEY), paused: false }; }
      catch (e2) { return { theme: null, paused: false }; }
    }
  }
  function writeStored(theme, paused) {
    try { root.localStorage.setItem(STORAGE_KEY, JSON.stringify({ theme: theme, paused: !!paused })); } catch (e) { /* ignore */ }
  }

  var cssInjected = false;
  function ensureCss() {
    if (cssInjected) return;
    try {
      var link = root.document.createElement('link');
      link.rel = 'stylesheet';
      link.href = './pct-h5-topbar.css';
      link.setAttribute('data-pct-h5-topbar', '1');
      root.document.head.appendChild(link);
      cssInjected = true;
    } catch (e) { /* ignore */ }
  }

  var current = null;

  function applyTheme(theme, scene, paused) {
    var Pct = root.PctTheme;
    if (!Pct || typeof Pct.applyTheme !== 'function') return;
    try {
      Pct.applyTheme(root.document.documentElement, { theme: theme, scene: scene || 'oa', paused: !!paused });
    } catch (e) { /* ignore */ }
    // 通知嵌入 app 适配器（oa4rust-h5 / laiyipao-h5）：主题变更
    try {
      var ev = new root.CustomEvent('pct-theme-change', { detail: { theme: theme, scene: scene || 'oa', paused: !!paused } });
      root.dispatchEvent(ev);
      root.document.dispatchEvent(ev);
    } catch (e) { /* ignore */ }
  }

  function makeEl(tag, cls, extra) {
    var el = root.document.createElement(tag);
    if (cls) el.className = cls;
    if (extra) {
      for (var k in extra) {
        if (Object.prototype.hasOwnProperty.call(extra, k)) el[k] = extra[k];
      }
    }
    return el;
  }

  function mountPctH5Topbar(opts) {
    opts = opts || {};
    var appId = opts.appId || 'pct-h5';
    var title = opts.title || '';
    var scene = opts.scene || 'oa';
    var back = opts.back || null;
    // 重复挂载先卸载
    disposePctH5Topbar();
    // 宿主已通过打包器引入 pct-h5-topbar.css 时传 noCss:true，避免相对路径 <link> 404
    if (!opts.noCss) ensureCss();

    var embedded = (root.document.documentElement.getAttribute('data-pct-embedded') === 'true');

    var header = makeEl('header', 'pct-h5-topbar');
    header.setAttribute('role', 'banner');
    header.setAttribute('data-pct-app', appId);

    // 左侧返回按钮（首页隐藏）
    var backBtn = makeEl('button', 'pct-h5-topbar__back');
    backBtn.setAttribute('type', 'button');
    backBtn.setAttribute('aria-label', '返回');
    var isHome = (typeof back === 'boolean') ? !back : (root.location && root.location.pathname ? root.location.pathname === '/' : false);
    if (isHome) backBtn.classList.add('is-disabled');
    backBtn.addEventListener('click', function () {
      if (backBtn.classList.contains('is-disabled')) return;
      try { root.history.back(); } catch (e) { /* ignore */ }
    });
    header.appendChild(backBtn);

    // 品牌标 + 规范应用名
    var brand = makeEl('div', 'pct-h5-topbar__brand');
    var mark = makeEl('span', 'pct-h5-topbar__mark');
    mark.textContent = (appId.charAt(0) || 'P').toUpperCase();
    brand.appendChild(mark);
    var name = makeEl('span', 'pct-h5-topbar__name');
    name.textContent = appId;
    brand.appendChild(name);
    if (title) {
      var t = makeEl('span', 'pct-h5-topbar__title');
      t.textContent = title;
      brand.appendChild(t);
    }
    header.appendChild(brand);

    // 右侧：主题切换 + 非嵌入态返回主壳
    var actions = makeEl('div', 'pct-h5-topbar__actions');
    var themeBtn = makeEl('button', 'pct-h5-topbar__theme');
    themeBtn.setAttribute('type', 'button');
    themeBtn.setAttribute('aria-label', '切换主题');
    themeBtn.addEventListener('click', function () {
      var cur = readStored();
      var next = (cur.theme === 'light') ? 'dark' : 'light';
      writeStored(next, cur.paused);
      applyTheme(next, scene, cur.paused);
      try {
        if (embedded && root.PctTheme && typeof root.PctTheme.createThemeSync === 'function') {
          // 嵌入态向 parent postMessage pct:theme-state
          var sync = root.PctTheme.createThemeSync({ root: root.document.documentElement, target: root.parent, expectedOrigin: '*', expectedSource: null, appId: appId, applyTheme: applyTheme });
          if (sync && typeof sync.sendThemeState === 'function') sync.sendThemeState();
        }
      } catch (e) { /* ignore */ }
    });
    actions.appendChild(themeBtn);

    var shellLink = makeEl('a', 'pct-h5-topbar__shell');
    shellLink.href = '/';
    shellLink.textContent = '返回主壳';
    shellLink.setAttribute('rel', 'noopener');
    actions.appendChild(shellLink);
    header.appendChild(actions);

    // 插入 DOM：优先 prepend 到 body，占位节点跟在其后
    var placeholder = makeEl('div', 'pct-h5-topbar-placeholder');
    placeholder.setAttribute('aria-hidden', 'true');
    var body = root.document.body;
    body.insertBefore(header, body.firstChild);
    body.insertBefore(placeholder, header.nextSibling);

    // 初始主题应用（宿主适配器已同步首帧主题时传 noThemeInit:true，避免覆盖宿主状态）
    if (!opts.noThemeInit) {
      var stored = readStored();
      var initialTheme = stored.theme || 'dark';
      applyTheme(initialTheme, scene, stored.paused);
      // 同步图标（通过 data-pct-theme 反映，CSS 已按 :root[data-pct-theme] 切换）
      function syncRootThemeAttr(theme) {
        try { root.document.documentElement.setAttribute('data-pct-theme', theme); } catch (e) { /* ignore */ }
      }
      syncRootThemeAttr(initialTheme);
    }

    // MutationObserver：外部 data-pct-theme 变化时同步存储
    var mo = null;
    try {
      mo = new root.MutationObserver(function (mutations) {
        for (var i = 0; i < mutations.length; i++) {
          var m = mutations[i];
          if (m.type === 'attributes' && m.attributeName === 'data-pct-theme') {
            var t = root.document.documentElement.getAttribute('data-pct-theme');
            if (t) {
              var s = readStored();
              writeStored(t, s.paused);
            }
          }
        }
      });
      mo.observe(root.document.documentElement, { attributes: true, attributeFilter: ['data-pct-theme'] });
    } catch (e) { mo = null; }

    current = {
      header: header,
      placeholder: placeholder,
      mo: mo,
      dispose: function () {
        try { if (mo) mo.disconnect(); } catch (e) { /* ignore */ }
        try { header.parentNode && header.parentNode.removeChild(header); } catch (e) { /* ignore */ }
        try { placeholder.parentNode && placeholder.parentNode.removeChild(placeholder); } catch (e) { /* ignore */ }
        current = null;
      }
    };
    return current;
  }

  function disposePctH5Topbar() {
    if (current && typeof current.dispose === 'function') current.dispose();
    current = null;
  }

  root.mountPctH5Topbar = mountPctH5Topbar;
  root.disposePctH5Topbar = disposePctH5Topbar;
  // 也暴露在 PctTheme 命名空间便于 app 适配器调用
  if (!root.PctH5Topbar) root.PctH5Topbar = { mountPctH5Topbar: mountPctH5Topbar, disposePctH5Topbar: disposePctH5Topbar };
})(globalThis);

const _topbar = globalThis.PctH5Topbar || {};
export const mountPctH5Topbar = _topbar.mountPctH5Topbar;
export const disposePctH5Topbar = _topbar.disposePctH5Topbar;
