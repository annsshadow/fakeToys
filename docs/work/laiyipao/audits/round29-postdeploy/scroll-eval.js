// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { var s=document.querySelector('.r29-timeline-scroll'); if(!s) return JSON.stringify({scroll:false}); s.scrollTop=s.scrollHeight; return JSON.stringify({scroll:true,top:s.scrollTop,h:s.scrollHeight,ch:s.clientHeight}); })()
