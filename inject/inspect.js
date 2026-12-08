// Dev builds only (`cargo run`). Ctrl+Shift+F12 saves ~/Downloads/whatstauri-inspect.json:
// WhatsApp's CSS variables and the page's layout skeleton, so the theme and layout can be
// matched to the real page. It never collects message text, names, numbers or aria-labels.
(function () {
  "use strict";
  if (window.__whatstauriInspect) return;
  window.__whatstauriInspect = true;

  function redact(v) { return String(v).replace(/\d{6,}/g, "#"); }

  function customProps(el) {
    var out = {};
    if (!el) return out;
    var cs = getComputedStyle(el);
    for (var i = 0; i < cs.length; i++) {
      var name = cs[i];
      if (name.indexOf("--") === 0) out[name] = cs.getPropertyValue(name).trim();
    }
    return out;
  }

  function skeleton(el, depth, budget) {
    if (!el || depth > 16 || budget.n <= 0) return null;
    budget.n--;
    var cs = getComputedStyle(el);
    var r = el.getBoundingClientRect();
    var node = { tag: el.tagName.toLowerCase() };
    if (el.id) node.id = el.id;
    ["role", "aria-selected", "data-icon", "data-testid", "data-wt", "contenteditable"].forEach(function (a) {
      if (el.hasAttribute(a)) node[a] = redact(el.getAttribute(a));
    });
    node.display = cs.display;
    if (cs.display.indexOf("flex") !== -1) node.dir = cs.flexDirection;
    if (cs.display.indexOf("grid") !== -1) node.cols = cs.gridTemplateColumns;
    node.w = Math.round(r.width);
    node.h = Math.round(r.height);
    var bg = cs.backgroundColor;
    if (bg && bg !== "rgba(0, 0, 0, 0)") node.bg = bg;
    var kids = [];
    for (var i = 0; i < el.children.length && i < 40; i++) {
      var k = skeleton(el.children[i], depth + 1, budget);
      if (k) kids.push(k);
    }
    if (kids.length) node.children = kids;
    if (el.children.length > 40) node.more = el.children.length - 40;
    return node;
  }

  function dump() {
    var data = {
      when: new Date().toISOString(),
      size: [window.innerWidth, window.innerHeight],
      htmlClass: document.documentElement.className,
      bodyClass: document.body ? document.body.className : "",
      vars: {
        html: customProps(document.documentElement),
        body: customProps(document.body),
        app: customProps(document.getElementById("app")),
        side: customProps(document.getElementById("side")),
        main: customProps(document.getElementById("main"))
      },
      skeleton: skeleton(document.getElementById("app"), 0, { n: 2500 })
    };
    var blob = new Blob([JSON.stringify(data, null, 1)], { type: "application/json" });
    var a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "whatstauri-inspect.json";
    document.body.appendChild(a);
    a.click();
    setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 1000);
  }

  document.addEventListener("keydown", function (e) {
    if (e.ctrlKey && e.shiftKey && e.key === "F12") { e.preventDefault(); dump(); }
  }, true);
})();
