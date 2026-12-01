// misu: the skin's script, put into Archify's viewer template by
// modules/apps/archify/skin (in <head>, so the first lines run before the
// viewer reads its settings).
try {
  // Pages are always dark, and the skin hides the light/dark and Live/Still
  // buttons: set dark before the viewer reads it, and forget an earlier
  // "Live" left in the browser, so diagrams start still.
  document.documentElement.setAttribute("data-theme", "dark");
  localStorage.setItem("archify-theme", "dark");
  localStorage.removeItem("archify-motion");
} catch (_) {}

// A diagram never shows above 1.12 times its own size: a small one (an ERD
// of six tables) would otherwise stretch to the panel's width (1.26 times on
// a 1366 px screen: too big; 1: too small). Set as soon as the parser adds
// the diagram, before the first paint; misu.css hides it until then.
document.documentElement.setAttribute("data-misu-js", "");
function misuLimit(svg) {
  if (!svg || svg.hasAttribute("data-misu-max")) return;
  try {
    var w = svg.viewBox && svg.viewBox.baseVal && svg.viewBox.baseVal.width;
    if (w) svg.style.maxWidth = Math.round(w * 1.12) + "px";
  } catch (_) {}
  svg.setAttribute("data-misu-max", "");
}
var misuWatch = new MutationObserver(function () {
  var svg = document.querySelector(".diagram-container > svg");
  misuLimit(svg);
  if (svg && svg.nextElementSibling) misuStage(svg);
});
misuWatch.observe(document.documentElement, { childList: true, subtree: true });

// The stage, done as soon as the parser closes the diagram (the element
// after it arrives), before the first paint: done later, the page first
// shows Archify's own layout for a moment, then jumps.
var misuFill = null, misuStaged = false;
function misuStage(svg) {
  if (misuStaged || !svg) return;
  misuStaged = true;
  // The panel fills the window down to its bottom, with the diagram in its
  // middle; the legend leaves the drawing for the panel's bottom-left
  // corner (a copy, drawn at the diagram's scale; the original hidden and
  // its band cut off the drawing), across from the zoom.
  var box = svg.parentNode, ns = "http://www.w3.org/2000/svg", legend = svg.querySelector("[data-legend]"), key = null;
  if (legend && svg.viewBox && svg.viewBox.baseVal && svg.viewBox.baseVal.width) {
    try {
      var bb = legend.getBBox(), vb = svg.viewBox.baseVal;
      key = document.createElementNS(ns, "svg");
      Array.prototype.forEach.call(svg.attributes, function (a) {
        if (/^data-/.test(a.name) && a.name !== "data-misu-max") key.setAttribute(a.name, a.value);
      });
      key.setAttribute("class", "misu-legend");
      key.setAttribute("data-misu-max", "");
      key.setAttribute("aria-hidden", "true");
      key.setAttribute("viewBox", [bb.x - 4, bb.y - 4, bb.width + 8, bb.height + 8].join(" "));
      var copy = legend.cloneNode(true);
      copy.removeAttribute("role");
      Array.prototype.forEach.call(copy.querySelectorAll("[tabindex],[role]"), function (n) { n.removeAttribute("tabindex"); n.removeAttribute("role"); });
      key.appendChild(copy);
      box.appendChild(key);
      legend.style.display = "none";
      svg.setAttribute("viewBox", [vb.x, vb.y, vb.width, Math.max(10, bb.y - vb.y - 4)].join(" "));
      // At the diagram's scale, smaller when it would reach the zoom.
      var sizeKey = function () {
        var scale = Math.min(1, svg.getBoundingClientRect().width / svg.viewBox.baseVal.width || 1);
        var room = box.clientWidth - 200;
        if ((bb.width + 8) * scale > room) scale = Math.max(0.5, room / (bb.width + 8));
        var w = Math.round((bb.width + 8) * scale) + "px", h = Math.round((bb.height + 8) * scale) + "px";
        if (key.style.width !== w) key.style.width = w;
        if (key.style.height !== h) key.style.height = h;
      };
      sizeKey();
      addEventListener("resize", sizeKey);
    } catch (_) { key = null; }
  }
  document.documentElement.setAttribute("data-misu-stage", "");
  // The panel grows by what the page lacks of the window's height (body
  // padding and what follows the panel included), so the page never
  // scrolls.
  // A drawing too tall for that is made shorter (and so narrower) first.
  // (The body is at least the window's height, so the page's own height
  // can't tell the room left: the content's bottom does.)
  var wrap = box.closest(".container") || document.body;
  var fill = function () {
    var used = wrap.getBoundingClientRect().bottom + scrollY + (parseFloat(getComputedStyle(document.body).paddingBottom) || 0);
    var over = Math.ceil(used - innerHeight);
    if (over > 1 && !(parseFloat(box.style.minHeight) > 0)) {
      var m = Math.max(240, Math.floor(svg.getBoundingClientRect().height - over)) + "px";
      if (svg.style.maxHeight !== m) { svg.style.maxHeight = m; requestAnimationFrame(fill); return; }
    }
    var h = Math.max(320, Math.floor(box.offsetHeight - over));
    if (Math.abs((parseFloat(box.style.minHeight) || 0) - h) > 1) box.style.minHeight = h + "px";
  };
  misuFill = fill;
  fill();
  addEventListener("resize", function () { box.style.minHeight = ""; svg.style.maxHeight = ""; requestAnimationFrame(fill); });

  // Zoom: Archify keeps an empty row under the diagram for its zoom dock
  // and grows it without end if anything else changes that row. So its
  // dock stays hidden (misu.css; no dock, no row), and this copy sits on
  // the legend's row, pressing the hidden dock's buttons.
  {
    var zoom = document.createElement("div");
    zoom.className = "misu-zoom no-print";
    zoom.setAttribute("role", "toolbar");
    zoom.setAttribute("aria-label", "Zoom");
    [["out", "−", "Zoom out"], ["reset", "100%", "Reset zoom"], ["in", "+", "Zoom in"]].forEach(function (b) {
      var button = document.createElement("button");
      button.type = "button";
      button.setAttribute("data-misu-view", b[0]);
      button.setAttribute("aria-label", b[2]);
      button.title = b[2];
      button.textContent = b[1];
      button.addEventListener("click", function () {
        var real = document.querySelector('.diagram-nav [data-view="' + b[0] + '"]');
        if (real) real.click();
      });
      zoom.appendChild(button);
    });
    box.appendChild(zoom);
  }

}

addEventListener("DOMContentLoaded", function () {
  misuWatch.disconnect();
  var svg = document.querySelector(".diagram-container > svg");
  misuLimit(svg);
  if (!svg) return;
  var box = svg.parentNode;

  misuStage(svg);
  if (misuFill) { requestAnimationFrame(misuFill); addEventListener("load", misuFill); }
  // The zoom's percentage follows Archify's hidden dock.
  var nav = document.querySelector(".diagram-nav"), shown = document.querySelector('.misu-zoom [data-misu-view="reset"]');
  var percent = nav && nav.querySelector("[data-view-percent]");
  if (percent && shown) {
    var syncPercent = function () { if (shown.textContent !== percent.textContent) shown.textContent = percent.textContent; };
    new MutationObserver(syncPercent).observe(percent, { childList: true, characterData: true, subtree: true });
    syncPercent();
  }

  // The node card opens beside the node it describes (right of it when it
  // fits, else left; level with its top), not in the panel's corner.
  var chip = document.querySelector(".focus-chip");
  function placeCard() {
    if (!chip || chip.hidden || chip.getAttribute("data-manual-placement") === "true" || innerWidth <= 720) return;
    var node = svg.querySelector('[data-node-id][aria-pressed="true"]');
    if (!node) return;
    var base = chip.offsetParent || box, b = base.getBoundingClientRect();
    var r = node.getBoundingClientRect(), w = chip.offsetWidth, h = chip.offsetHeight, gap = 14, pad = 8;
    var left = r.right + gap + w <= b.right - pad ? r.right + gap : r.left - gap - w;
    left = Math.max(b.left + pad, Math.min(left, b.right - pad - w));
    var top = Math.max(b.top + pad, Math.min(r.top, b.bottom - pad - h));
    var x = Math.round(left - b.left) + "px", y = Math.round(top - b.top) + "px";
    // Archify places the card again a moment after it opens; this answers
    // each of its moves, and does nothing when the card is already here.
    if (chip.style.left !== x) chip.style.left = x;
    if (chip.style.top !== y) chip.style.top = y;
  }
  var placeSoon = function () { requestAnimationFrame(placeCard); };
  new MutationObserver(placeSoon).observe(svg, { attributes: true, attributeFilter: ["aria-pressed"], subtree: true });
  if (chip) new MutationObserver(placeSoon).observe(chip, { attributes: true, attributeFilter: ["hidden", "style"] });

  // ERD: the node card (Archify's "semantic passport") lists the table's
  // fields in place of its reach: each field's type and key badges, then
  // which tables point here.
  if (!svg.querySelector("[data-er-row]")) return;
  document.documentElement.setAttribute("data-misu-erd", "");
  var label = document.getElementById("focus-label");
  var anchor = document.getElementById("focus-summary");
  if (!label || !anchor) return;

  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  function render() {
    var old = document.getElementById("misu-fields");
    if (old) old.remove();
    var node = svg.querySelector('[data-node-id][aria-pressed="true"]');
    if (!node || !label.textContent.trim()) return;
    var rows = node.querySelectorAll("g[data-er-row]");
    if (!rows.length) return;
    var box = el("div", "misu-fields");
    box.id = "misu-fields";
    box.appendChild(el("span", "misu-fields-head", "Fields · " + rows.length));
    var list = el("div", "misu-fields-list");
    Array.prototype.forEach.call(rows, function (g) {
      var name = g.querySelector("text.t-primary"), type = g.querySelector("text.er-type");
      var keys = Array.prototype.map.call(g.querySelectorAll("[data-er-badge]"), function (b) { return b.getAttribute("data-er-badge"); });
      list.appendChild(el("span", keys.indexOf("pk") >= 0 ? "misu-name misu-pk" : "misu-name", name ? name.textContent.trim() : ""));
      list.appendChild(el("span", "misu-type", type ? type.textContent.trim() : ""));
      var k = el("span", "misu-keys");
      keys.forEach(function (key) { k.appendChild(el("b", "misu-k-" + key, key.toUpperCase())); });
      list.appendChild(k);
    });
    box.appendChild(list);
    var id = node.getAttribute("data-node-id"), seen = {}, from = [];
    Array.prototype.forEach.call(svg.querySelectorAll('path[data-edge-to="' + CSS.escape(id) + '"]'), function (e) {
      var f = e.getAttribute("data-edge-from"), n = svg.querySelector('[data-node-id="' + CSS.escape(f) + '"]');
      var name = (n && n.getAttribute("data-node-label")) || f;
      if (!seen[name]) { seen[name] = 1; from.push(name); }
    });
    if (from.length) box.appendChild(el("span", "misu-fields-in", "Referenced by " + from.join(", ")));
    anchor.parentNode.insertBefore(box, anchor.nextSibling);
  }

  new MutationObserver(render).observe(label, { childList: true, characterData: true, subtree: true });
  new MutationObserver(render).observe(svg, { attributes: true, attributeFilter: ["aria-pressed"], subtree: true });
  render();
});
