// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var t=[].slice.call(document.querySelectorAll(".battle-row"));return JSON.stringify({rows:t.length,heads:t.map(function(e,i){return {i:i,head:(e.innerText||"").replace(/\s+/g," ").trim().slice(0,70)};})});})()
