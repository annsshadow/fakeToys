// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var r=[].slice.call(document.querySelectorAll(".battle-row"));return JSON.stringify(r.map(function(e,i){return {i:i,head:(e.querySelector(".battle-head")||e).innerText.replace(/\s+/g," ").trim().slice(0,80)};}));})()
