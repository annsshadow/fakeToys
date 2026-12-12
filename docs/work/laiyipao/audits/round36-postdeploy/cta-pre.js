// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { try { const q=(s)=>document.querySelector(s); const txt=e=>e?(e.innerText||e.textContent||'').trim():''; const w=q('.r36-composite-table-scroll'); return JSON.stringify({hashBefore:location.hash,sectionVisible:!!q('#composite')&&q('#composite').offsetParent!==null,rowCount:document.querySelectorAll('#composite .el-table__body tbody tr').length,ctaText:txt(q('.r36-ai-cta a')),wrapSw:w?w.scrollWidth:0,wrapCw:w?w.clientWidth:0}); }catch(e){return JSON.stringify({error:String(e)})}})()
