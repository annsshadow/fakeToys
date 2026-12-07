// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var t=document.body.innerText||'';return JSON.stringify({applied:/已应用|替换成功|已替换|应用成功/.test(t),configNow:[].slice.call(document.querySelectorAll('.skill-slot,.slot')).map(function(e){return(e.innerText||'').trim()}).slice(0,6),probeStatus:'ok'})})()