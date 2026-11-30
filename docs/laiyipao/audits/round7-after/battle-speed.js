// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(()=>{var cs=[].slice.call(document.querySelectorAll('.speed-chip'));var e=cs.find(function(x){return x.innerText.indexOf('8')>=0});if(!e)return JSON.stringify({found:false,texts:cs.map(function(x){return x.innerText})});e.scrollIntoView({block:'center'});var r=e.getBoundingClientRect();return JSON.stringify({found:true,x:Math.round(r.x+r.width/2),y:Math.round(r.y+r.height/2)})})()
