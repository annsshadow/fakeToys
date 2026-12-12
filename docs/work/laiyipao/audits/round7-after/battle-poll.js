// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var res=document.querySelector('.result-title');if(res)return 'RESULT '+res.innerText.replace(String.fromCharCode(10),' ');var skip=[].slice.call(document.querySelectorAll('.sheet .btn')).find(function(x){return x.innerText.indexOf('全部不要了')>=0});if(skip){var r=skip.getBoundingClientRect();return 'SKIP '+Math.round(r.x+r.width/2)+' '+Math.round(r.y+r.height/2)}var hud=document.body.innerText;var w=(hud.match(/波次 ([0-9]+) \/ [0-9]+/)||[])[1]||'?';var k=(hud.match(/击杀 ([0-9]+)/)||[])[1]||'?';return 'WAIT wave='+w+' kills='+k})()
