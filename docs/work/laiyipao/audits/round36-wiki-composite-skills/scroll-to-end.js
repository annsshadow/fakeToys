// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { try { const w=document.querySelector('.el-scrollbar__wrap .el-table__body-wrapper .el-scrollbar__wrap')||document.querySelector('.el-table__body-wrapper .el-scrollbar__wrap')||document.querySelector('.el-scrollbar__wrap'); if(!w) return JSON.stringify({error:'NO_INNER'}); w.scrollLeft=w.scrollWidth; return JSON.stringify({sw:w.scrollWidth,cw:w.clientWidth,sl:w.scrollLeft}); } catch(e){return JSON.stringify({error:String(e)})}})()