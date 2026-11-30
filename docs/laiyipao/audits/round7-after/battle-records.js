// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(async function(){var t=localStorage.getItem('lyp_token');var r=await fetch('http://127.0.0.1:8080/api/v1/me/battles?limit=5',{headers:{Authorization:'Bearer '+t}});var j=await r.json();var d=j.data||j;var list=d.items||d.battles||d.list||[];return JSON.stringify({status:r.status,count:list.length,rows:list.slice(0,5).map(function(b){return {id:b.id,result:b.result,score:b.score,stars:b.stars,wave:b.wave_reached,hits:b.hits,reactions:b.reactions}})})})()
