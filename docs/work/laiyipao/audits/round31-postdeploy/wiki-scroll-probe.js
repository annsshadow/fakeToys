// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){ const w = Array.from(document.querySelectorAll('.el-scrollbar__wrap')).find(e => getComputedStyle(e).overflowX === 'auto' && e.scrollWidth > e.clientWidth); if (!w) return JSON.stringify({found:false}); const max = w.scrollWidth - w.clientWidth; w.scrollLeft = max; const last = Array.from(w.querySelectorAll('th,td')).pop(); return JSON.stringify({found:true, before:0, after:w.scrollLeft, max:max, lastText:last?.textContent, lastRight:last ? Math.round(last.getBoundingClientRect().right) : null, wrapRight:Math.round(w.getBoundingClientRect().right)}); })()
