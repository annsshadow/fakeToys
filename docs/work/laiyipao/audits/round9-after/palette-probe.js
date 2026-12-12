// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var p=document.querySelector('.cmd-panel');var g=document.querySelector('.cmd-ai-group-label');var o=[].slice.call(document.querySelectorAll('.cmd-ai-option'));return JSON.stringify({panel:p?1:0,aiGroup:g?(g.innerText||'').trim():null,aiOpts:o.length,ariaModal:p?p.getAttribute('aria-modal'):null,focus:(document.activeElement&&document.activeElement.className||'').slice(0,60)});})()