// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { const q=s=>document.querySelector(s); const qa=s=>Array.from(document.querySelectorAll(s)); const txt=e=>e?(e.innerText||e.textContent||"").trim():""; const hits=qa('.search-hit').map(e=>({text:txt(e),kind:txt(e.querySelector('.hit-kind')),title:txt(e.querySelector('.hit-title'))})); const focus=q('.r41-chapter-mechanics tr.row-focus'); return JSON.stringify({hash:location.hash,query:q('.search-input')?.value,hits:hits.map(h=>h.kind+'|'+h.title),chapterFocus:focus?txt(focus):null,hasFocus:!!focus}); })()