// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { try { const s=document.querySelector('#composite'); if(!s) return JSON.stringify({error:'NO_SECTION'}); const w=s.querySelector('.el-scrollbar__wrap'); const rows=s.querySelectorAll('.el-table__body tbody tr'); const last=rows.length?rows[rows.length-1]:null; if(last) last.scrollIntoView({block:'end'}); if(w) w.scrollLeft=99999; return JSON.stringify({hash:location.hash,rows:rows.length,lastId:last?(last.innerText||'').slice(0,30):null,wrapSl:w?w.scrollLeft:null,wrapSw:w?w.scrollWidth:null,docW:document.documentElement.scrollWidth,innerW:innerWidth}); } catch(e){ return JSON.stringify({error:String(e)}); } })()
