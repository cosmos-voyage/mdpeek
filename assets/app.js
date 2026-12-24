/* mdpeek front-end: content injection, KaTeX, mermaid (lazy), TOC, search, theme. */
(function () {
  "use strict";

  var contentEl = document.getElementById("content");
  var tocEl = document.getElementById("toc");
  var tocListEl = document.getElementById("toc-list");
  var searchbar = document.getElementById("searchbar");
  var searchInput = document.getElementById("search-input");
  var searchCount = document.getElementById("search-count");

  /* ---------- theme ---------- */

  var mediaDark = window.matchMedia("(prefers-color-scheme: dark)");
  var themeOverride = null;
  try { themeOverride = localStorage.getItem("mdp-theme"); } catch (e) {}

  function isDark() {
    if (themeOverride) return themeOverride === "dark";
    return mediaDark.matches;
  }

  function applyTheme() {
    var dark = isDark();
    document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
    document.getElementById("hl-light").disabled = dark;
    document.getElementById("hl-dark").disabled = !dark;
    // Re-render mermaid diagrams in the new theme.
    var diagrams = document.querySelectorAll("div.mermaid[data-src]");
    if (diagrams.length) {
      diagrams.forEach(function (el) {
        el.textContent = el.getAttribute("data-src");
        el.removeAttribute("data-processed");
      });
      runMermaid();
    }
  }

  document.getElementById("btn-theme").addEventListener("click", function () {
    themeOverride = isDark() ? "light" : "dark";
    try { localStorage.setItem("mdp-theme", themeOverride); } catch (e) {}
    applyTheme();
  });
  if (mediaDark.addEventListener) {
    mediaDark.addEventListener("change", function () {
      if (!themeOverride) applyTheme();
    });
  }

  /* ---------- TOC ---------- */

  function buildToc() {
    tocListEl.innerHTML = "";
    var headings = contentEl.querySelectorAll("h1, h2, h3, h4, h5, h6");
    var minLevel = 6;
    headings.forEach(function (h) {
      minLevel = Math.min(minLevel, parseInt(h.tagName[1], 10));
    });
    headings.forEach(function (h, i) {
      if (!h.id) h.id = "mdp-h-" + i;
      var a = document.createElement("a");
      a.href = "#" + h.id;
      a.textContent = h.textContent;
      a.className = "lv" + (parseInt(h.tagName[1], 10) - minLevel + 1);
      a.addEventListener("click", function (ev) {
        ev.preventDefault();
        h.scrollIntoView({ behavior: "smooth", block: "start" });
        history.replaceState(null, "", "#" + h.id);
      });
      tocListEl.appendChild(a);
    });
    tocEl.classList.toggle("collapsed", headings.length === 0);
    observeScrollSpy();
  }

  var scrollSpy = null;
  function observeScrollSpy() {
    if (scrollSpy) scrollSpy.disconnect();
    var links = tocListEl.querySelectorAll("a");
    if (!links.length || !("IntersectionObserver" in window)) return;
    var headings = contentEl.querySelectorAll("h1, h2, h3, h4, h5, h6");
    scrollSpy = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          links.forEach(function (l) { l.classList.remove("active"); });
          var idx = Array.prototype.indexOf.call(headings, entry.target);
          if (links[idx]) links[idx].classList.add("active");
        }
      });
    }, { rootMargin: "0px 0px -75% 0px" });
    headings.forEach(function (h) { scrollSpy.observe(h); });
  }

  document.getElementById("btn-toc").addEventListener("click", toggleToc);
  function toggleToc() {
    tocEl.classList.toggle("collapsed");
  }

  /* ---------- mermaid (lazy loaded, 2.5 MB) ---------- */

  var mermaidLoading = null;
  function loadMermaid() {
    if (window.mermaid) return Promise.resolve();
    if (mermaidLoading) return mermaidLoading;
    mermaidLoading = new Promise(function (resolve, reject) {
      var s = document.createElement("script");
      s.src = "mermaid.min.js";
      s.onload = resolve;
      s.onerror = reject;
      document.head.appendChild(s);
    });
    return mermaidLoading;
  }

  function runMermaid() {
    var nodes = document.querySelectorAll("div.mermaid:not([data-processed])");
    if (!nodes.length) return;
    loadMermaid().then(function () {
      window.mermaid.initialize({
        startOnLoad: false,
        theme: isDark() ? "dark" : "default",
      });
      window.mermaid.run({ nodes: Array.prototype.slice.call(nodes) }).catch(function () {});
    }).catch(function () {});
  }

  /* ---------- post-processing after content injection ---------- */

  function postProcess() {
    // KaTeX: delimiters were shielded from the markdown parser by the host.
    if (window.renderMathInElement) {
      try {
        window.renderMathInElement(contentEl, {
          delimiters: [
            { left: "$$", right: "$$", display: true },
            { left: "\\[", right: "\\]", display: true },
            { left: "\\(", right: "\\)", display: false },
            { left: "$", right: "$", display: false },
          ],
          ignoredClasses: ["mermaid"],
          throwOnError: false,
        });
      } catch (e) {}
    }
    // Mermaid: stash the source so theme switches can re-render.
    document.querySelectorAll("div.mermaid").forEach(function (el) {
      if (!el.getAttribute("data-src")) {
        el.setAttribute("data-src", el.textContent);
      }
    });
    runMermaid();
    buildToc();
    if (!searchbar.hidden && searchInput.value) doSearch(searchInput.value);
  }

  /* ---------- search ---------- */

  var hits = [];
  var hitIndex = -1;

  function clearSearch() {
    var marks = contentEl.querySelectorAll("mark.mdp-hit");
    marks.forEach(function (m) {
      var parent = m.parentNode;
      parent.replaceChild(document.createTextNode(m.textContent), m);
      parent.normalize();
    });
    hits = [];
    hitIndex = -1;
    searchCount.textContent = "";
  }

  function doSearch(query) {
    clearSearch();
    if (!query) return;
    var q = query.toLowerCase();
    var walker = document.createTreeWalker(contentEl, NodeFilter.SHOW_TEXT, {
      acceptNode: function (node) {
        if (!node.nodeValue || node.nodeValue.toLowerCase().indexOf(q) === -1) {
          return NodeFilter.FILTER_REJECT;
        }
        var p = node.parentNode;
        while (p && p !== contentEl) {
          if (/^(SCRIPT|STYLE|TEXTAREA)$/.test(p.nodeName)) return NodeFilter.FILTER_REJECT;
          p = p.parentNode;
        }
        return NodeFilter.FILTER_ACCEPT;
      },
    });
    var nodes = [];
    while (walker.nextNode()) nodes.push(walker.currentNode);
    nodes.forEach(function (node) {
      var text = node.nodeValue;
      var lower = text.toLowerCase();
      var frag = document.createDocumentFragment();
      var pos = 0;
      var idx;
      while ((idx = lower.indexOf(q, pos)) !== -1) {
        frag.appendChild(document.createTextNode(text.slice(pos, idx)));
        var mark = document.createElement("mark");
        mark.className = "mdp-hit";
        mark.textContent = text.slice(idx, idx + query.length);
        frag.appendChild(mark);
        pos = idx + query.length;
      }
      frag.appendChild(document.createTextNode(text.slice(pos)));
      node.parentNode.replaceChild(frag, node);
    });
    hits = Array.prototype.slice.call(contentEl.querySelectorAll("mark.mdp-hit"));
    if (hits.length) {
      hitIndex = 0;
      activateHit();
    }
    updateCount();
  }

  function activateHit() {
    hits.forEach(function (h) { h.classList.remove("active"); });
    var hit = hits[hitIndex];
    if (hit) {
      hit.classList.add("active");
      hit.scrollIntoView({ block: "center", behavior: "smooth" });
    }
    updateCount();
  }

  function updateCount() {
    searchCount.textContent = hits.length ? (hitIndex + 1) + "/" + hits.length : "0";
  }

  function stepHit(delta) {
    if (!hits.length) return;
    hitIndex = (hitIndex + delta + hits.length) % hits.length;
    activateHit();
  }

  var searchTimer = null;
  searchInput.addEventListener("input", function () {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(function () { doSearch(searchInput.value); }, 120);
  });
  searchInput.addEventListener("keydown", function (ev) {
    if (ev.key === "Enter") { ev.preventDefault(); stepHit(ev.shiftKey ? -1 : 1); }
    if (ev.key === "Escape") closeSearch();
  });
  document.getElementById("search-close").addEventListener("click", closeSearch);

  function openSearch() {
    searchbar.hidden = false;
    searchInput.focus();
    searchInput.select();
  }
  function closeSearch() {
    searchbar.hidden = true;
    clearSearch();
  }

  /* ---------- zoom ---------- */

  var zoom = 1;
  function setZoom(next) {
    zoom = Math.min(3, Math.max(0.4, next));
    document.body.style.zoom = zoom;
  }

  /* ---------- keyboard ---------- */

  document.addEventListener("keydown", function (ev) {
    var ctrl = ev.ctrlKey || ev.metaKey;
    if (ctrl && !ev.shiftKey && !ev.altKey) {
      switch (ev.key.toLowerCase()) {
        case "o": ev.preventDefault(); post("open"); return;
        case "f": ev.preventDefault(); openSearch(); return;
        case "b": ev.preventDefault(); toggleToc(); return;
        case "=": case "+": ev.preventDefault(); setZoom(zoom + 0.1); return;
        case "-": ev.preventDefault(); setZoom(zoom - 0.1); return;
        case "0": ev.preventDefault(); setZoom(1); return;
      }
    }
    if (ev.key === "Escape" && !searchbar.hidden) closeSearch();
  });

  function post(msg) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(msg);
  }

  /* ---------- host API ---------- */

  window.MDPEEK = {
    setContent: function (title, html, preserveScroll) {
      var prevY = preserveScroll ? window.scrollY : 0;
      document.title = title + " — mdpeek";
      contentEl.innerHTML = html;
      postProcess();
      window.scrollTo(0, preserveScroll ? prevY : 0);
    },
    showError: function (message) {
      contentEl.innerHTML =
        '<div class="error-box"><strong>出错了</strong><p></p></div>';
      contentEl.querySelector(".error-box p").textContent = message;
      tocListEl.innerHTML = "";
      tocEl.classList.add("collapsed");
    },
  };

  applyTheme();
  post("ready");
})();
