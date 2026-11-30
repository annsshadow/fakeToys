// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){
  return {hash:location.hash,bodyLen:document.body.innerText.length,
    scrollY:Math.round(window.scrollY||document.documentElement.scrollTop||0)};
})()