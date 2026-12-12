// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(async function(){var t=localStorage.getItem('lyp_token');if(!t)return 'DIAG no_token';var r=await fetch('http://127.0.0.1:8080/api/v1/me/battles?limit=5',{headers:{Authorization:'Bearer '+t}});var br=await r.json();var d=br.data||br;var list=d.items||d.battles||d.list||[];var m=await fetch('http://127.0.0.1:8080/api/v1/me',{headers:{Authorization:'Bearer '+t}});var mj=await m.json();var md=mj.data||mj;return 'DIAG '+JSON.stringify({tokenLen:t.length,userId:md.user_id,battles:list.length,scores:list.slice(0,3).map(function(b){return b.score}),url:location.href})})()
