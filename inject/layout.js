// whatstauri layout script — runs inside the page, has NO access to Tauri or the system.
// Makes WhatsApp Web comfortable at whatever size Hyprland gives the window:
//   narrow  (< 720px)  : one pane at a time, like the phone (list ⇄ chat, with a back button)
//   medium / wide      : two panes, sidebar sized proportionally instead of WhatsApp's fixed ratio
// Also: Ctrl + / Ctrl - / Ctrl 0 zoom, remembered between launches.
//
// WhatsApp's class names are obfuscated and change, so we never rely on them: we find the
// columns by walking up from the stable ids #side (chat list) and tag them with data-wt=*.
(function () {
  "use strict";
  if (window.__whatstauriLayout) return;
  window.__whatstauriLayout = true;

  var NARROW = 720;
  var WIDE = 1400;
  // documentElement may not exist yet when this runs at document start.
  function root() { return document.documentElement || document.createElement("html"); }

  // ---------- width classes ----------
  function updateWidth() {
    var w = window.innerWidth;
    root().classList.toggle("wt-narrow", w < NARROW);
    root().classList.toggle("wt-wide", w >= WIDE);
  }
  window.addEventListener("resize", updateWidth, { passive: true });

  // ---------- find and tag the columns ----------
  function clearTags() {
    var old = document.querySelectorAll("[data-wt]");
    for (var i = 0; i < old.length; i++) {
      if (old[i].id !== "wt-back") old[i].removeAttribute("data-wt");
    }
  }

  function isRowContainer(el) {
    if (el.children.length < 2) return false;
    var cs = getComputedStyle(el);
    if (cs.display.indexOf("flex") !== -1) return cs.flexDirection.indexOf("column") !== 0;
    if (cs.display.indexOf("grid") !== -1) {
      return cs.gridTemplateColumns.trim().split(/\s+/).length > 1;
    }
    return false;
  }

  function tagColumns() {
    var side = document.getElementById("side");
    if (!side) return;
    // Walk up to the first ancestor that lays its children out side by side (row flex or
    // multi-column grid): that is the pane container, and `col` is the sidebar column.
    // (#side's own insides are stacked vertically, so they never match.)
    var col = side;
    while (col.parentElement && col.parentElement !== document.body) {
      if (isRowContainer(col.parentElement)) break;
      col = col.parentElement;
    }
    var container = col.parentElement;
    if (!container || container === document.body) return;
    if (container.getAttribute("data-wt") === "container" && col.getAttribute("data-wt") === "side-col") {
      return; // already tagged, nothing changed
    }
    clearTags();
    container.setAttribute("data-wt", "container");
    var kids = container.children;
    var seenSide = false;
    var seenMain = false;
    for (var i = 0; i < kids.length; i++) {
      var k = kids[i];
      if (k === col) { k.setAttribute("data-wt", "side-col"); seenSide = true; continue; }
      if (!seenSide) { k.setAttribute("data-wt", "rail"); continue; } // left nav bar (Chats/Status/…)
      if (!seenMain) { k.setAttribute("data-wt", "main-col"); seenMain = true; continue; }
      k.setAttribute("data-wt", "drawer"); // contact info / search panels
    }
  }

  // ---------- chat open / back ----------
  var wasOpen = false;
  function updateChatState() {
    var open = !!document.getElementById("main");
    if (open !== wasOpen) {
      wasOpen = open;
      root().classList.toggle("wt-chat-open", open);
      if (open) root().classList.remove("wt-show-list"); // user picked a chat → show it
    }
  }

  function goBack() {
    root().classList.add("wt-show-list");
    // Also ask WhatsApp to close the chat (Escape closes the open chat in WhatsApp Web).
    var ev = { key: "Escape", code: "Escape", keyCode: 27, which: 27, bubbles: true, cancelable: true };
    (document.activeElement || document.body).dispatchEvent(new KeyboardEvent("keydown", ev));
  }

  function ensureBackButton() {
    if (document.getElementById("wt-back") || !document.body) return;
    var b = document.createElement("button");
    b.id = "wt-back";
    b.setAttribute("data-wt", "back");
    b.setAttribute("aria-label", "Back to chats");
    b.title = "Back (Alt+←)";
    // Material "arrow_back", the same icon WhatsApp uses for back in its panels.
    b.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z"/></svg>';
    b.addEventListener("click", function (e) { e.preventDefault(); e.stopPropagation(); goBack(); });
    document.body.appendChild(b);
  }

  // Keep the back button on the chat header, wherever the chat column starts
  // (after the icon rail, or at the window edge when the rail is hidden).
  function placeBackButton() {
    var b = document.getElementById("wt-back");
    var head = document.querySelector("#main header");
    if (!b || !head) return;
    var r = head.getBoundingClientRect();
    if (r.width === 0) return;
    b.style.left = Math.round(r.left + 6) + "px";
    b.style.top = Math.round(r.top + (r.height - 40) / 2) + "px";
    b.style.color = getComputedStyle(head).color;
  }

  // Clicking a chat in the list while in "show list" mode brings the conversation back.
  document.addEventListener("click", function (e) {
    var t = e.target;
    if (root().classList.contains("wt-show-list") && t && t.closest && t.closest("#pane-side")) {
      setTimeout(function () { root().classList.remove("wt-show-list"); }, 0);
    }
  }, true);

  // ---------- keyboard: back + zoom ----------
  var ZKEY = "whatstauri.zoom";
  function getZoom() { var z = parseFloat(localStorage.getItem(ZKEY)); return z > 0 ? z : 1; }
  function setZoom(z) {
    z = Math.min(1.6, Math.max(0.7, Math.round(z * 100) / 100));
    try { localStorage.setItem(ZKEY, String(z)); } catch (e) { /* storage may be unavailable */ }
    root().style.zoom = z === 1 ? "" : String(z);
  }

  document.addEventListener("keydown", function (e) {
    if (e.altKey && e.key === "ArrowLeft" && root().classList.contains("wt-narrow") && wasOpen) {
      e.preventDefault(); goBack(); return;
    }
    if (!e.ctrlKey || e.altKey) return;
    if (e.key === "=" || e.key === "+") { e.preventDefault(); setZoom(getZoom() + 0.1); }
    else if (e.key === "-") { e.preventDefault(); setZoom(getZoom() - 0.1); }
    else if (e.key === "0") { e.preventDefault(); setZoom(1); }
  }, true);

  // ---------- keep everything in sync with WhatsApp's re-renders ----------
  var scheduled = false;
  function sync() {
    scheduled = false;
    updateWidth();
    tagColumns();
    updateChatState();
    ensureBackButton();
    placeBackButton();
  }
  function schedule() {
    if (scheduled) return;
    scheduled = true;
    requestAnimationFrame(sync);
  }
  function start() {
    try { setZoom(getZoom()); } catch (e) { /* ignore */ }
    new MutationObserver(schedule).observe(document.body, { childList: true, subtree: true });
    // Our own stylesheet arriving (in <head>) or a layout class flip on <html> moves the header.
    new MutationObserver(schedule).observe(document.documentElement, { attributes: true, attributeFilter: ["class", "style"] });
    if (document.head) new MutationObserver(schedule).observe(document.head, { childList: true, subtree: true, characterData: true });
    window.addEventListener("resize", schedule, { passive: true });
    sync();
  }
  if (document.body) start();
  else document.addEventListener("DOMContentLoaded", start);
})();
