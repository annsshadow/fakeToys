// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(()=>{var s=document.querySelector('.r29-timeline-scroll');if(!s)return JSON.stringify({ok:false});var before=s.scrollTop;s.scrollTop=s.scrollHeight;var after=s.scrollTop;var rows=[...document.querySelectorAll('.r29-timeline-row')];var last=rows[rows.length-1];var lr=last?last.getBoundingClientRect():null;var sb=s.getBoundingClientRect();return JSON.stringify({ok:true,before,after,scrollHeight:s.scrollHeight,clientHeight:s.clientHeight,rowCount:rows.length,lastText:last?last.textContent.trim().replace(/\s+/g,' ').slice(0,80):'',lastVisible:lr?lr.top>=sb.top-2&&lr.bottom<=sb.bottom+2:false})})()
