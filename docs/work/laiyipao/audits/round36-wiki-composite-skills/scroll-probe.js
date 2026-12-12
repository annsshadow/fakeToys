// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { try { const w=document.querySelector(".r36-composite-table-scroll"); if(!w) return JSON.stringify({error:"NO_WRAP"}); const before=w.scrollLeft; w.scrollLeft=99999; const after=w.scrollLeft; w.scrollLeft=0; return JSON.stringify({before:before,after:after,sw:w.scrollWidth,cw:w.clientWidth,overflow:getComputedStyle(w).overflowX}); } catch(e){return JSON.stringify({error:String(e)})} })()
