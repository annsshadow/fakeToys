// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { try { const q=(s)=>document.querySelector(s); const txt=e=>e?(e.innerText||e.textContent||'').trim():''; return JSON.stringify({hashAfter:location.hash,compositeStillThere:!!q('#composite')&&q('#composite').offsetParent!==null,rowCount:document.querySelectorAll('#composite .el-table__body tbody tr').length,dashboard:location.hash.includes('/admin/dashboard'),activeNav:Array.from(document.querySelectorAll('.nav-item.on')).map(txt),ctaText:txt(q('.r36-ai-cta a'))}); }catch(e){return JSON.stringify({error:String(e)})}})()
