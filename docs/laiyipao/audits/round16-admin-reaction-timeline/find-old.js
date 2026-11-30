// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { const rows=[].slice.call(document.querySelectorAll('.el-table__row')); const r=rows.find(x=>x.textContent.indexOf('41')>=0 && x.textContent.indexOf('378')<0); if(r){ const btn=[].slice.call(r.querySelectorAll('button')).find(b=>(b.innerText||'').trim().indexOf('详情')>=0); if(btn) btn.setAttribute('data-detail-id','41'); return 'FOUND '+(btn?'BTN':'NOBTN')} return 'NOTFOUND rows='+rows.length })()