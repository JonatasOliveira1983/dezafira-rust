/**
 * Interactive Cubic-Bezier Speed & Value Graph Editor
 */
window.CurvesEditor = (() => {
  let presets = [];
  let activeSlug = "pico";
  let graphMode = "speed";
  let p1 = { x: 0.12, y: 0.98 };
  let p2 = { x: 0.22, y: 1.0 };
  let dragging = null;

  const canvas = document.getElementById("curve-editor-canvas");
  const ctx = canvas.getContext("2d");
  const pad = 42;

  function bezierCoord(u, a, b) {
    const inv = 1 - u;
    return 3 * inv * inv * u * a + 3 * inv * u * u * b + u * u * u;
  }

  function bezierDeriv(u, a, b) {
    const inv = 1 - u;
    return 3 * inv * inv * a + 6 * inv * u * (b - a) + 3 * u * u * (1 - b);
  }

  function solveU(t) {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    let lo = 0, hi = 1, u = t;
    for (let i = 0; i < 20; i++) {
      const x = bezierCoord(u, p1.x, p2.x);
      if (Math.abs(x - t) < 1e-5) return u;
      if (x < t) lo = u; else hi = u;
      u = 0.5 * (lo + hi);
    }
    return u;
  }

  function evalCurve(t) {
    const u = solveU(Math.max(0, Math.min(1, t)));
    const val = bezierCoord(u, p1.y, p2.y);
    const dx = bezierDeriv(u, p1.x, p2.x);
    const dy = bezierDeriv(u, p1.y, p2.y);
    const spd = Math.abs(dx) > 1e-4 ? dy / dx : 0;
    return { val, spd };
  }

  function toCanvas(nx, ny, maxY = 1) {
    const w = canvas.width - pad * 2;
    const h = canvas.height - pad * 2;
    return {
      x: pad + nx * w,
      y: canvas.height - pad - (ny / maxY) * h,
    };
  }

  function draw() {
    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    // Grid
    ctx.strokeStyle = "#1c232d";
    ctx.lineWidth = 1;
    for (let i = 0; i <= 6; i++) {
      const gx = pad + ((w - pad * 2) * i) / 6;
      const gy = pad + ((h - pad * 2) * i) / 6;
      ctx.beginPath(); ctx.moveTo(gx, pad); ctx.lineTo(gx, h - pad); ctx.stroke();
      ctx.beginPath(); ctx.moveTo(pad, gy); ctx.lineTo(w - pad, gy); ctx.stroke();
    }

    // Time labels
    ctx.fillStyle = "#848e9c";
    ctx.font = "12px Segoe UI";
    ["0.0s", "0.5s", "1.0s", "1.5s"].forEach((lbl, idx) => {
      const x = pad + ((w - pad * 2) * idx) / 3 - 10;
      ctx.fillText(lbl, x, h - 14);
    });

    // Gold baseline
    ctx.strokeStyle = "rgba(252, 213, 53, 0.35)";
    ctx.beginPath();
    ctx.moveTo(pad, h - pad);
    ctx.lineTo(w - pad, h - pad);
    ctx.stroke();

    // Sample curve
    const samples = [];
    let maxSpd = 1.5;
    for (let i = 0; i <= 80; i++) {
      const t = i / 80;
      const res = evalCurve(t);
      if (graphMode === "speed" && res.spd > maxSpd) maxSpd = res.spd;
      samples.push({ t, ...res });
    }

    // Plot curve
    ctx.strokeStyle = "#2ebd85";
    ctx.lineWidth = 3.5;
    ctx.beginPath();
    samples.forEach((s, idx) => {
      const yVal = graphMode === "speed" ? Math.max(0, s.spd) : s.val;
      const pt = toCanvas(s.t, yVal, graphMode === "speed" ? maxSpd : 1);
      if (idx === 0) ctx.moveTo(pt.x, pt.y);
      else ctx.lineTo(pt.x, pt.y);
    });
    ctx.stroke();

    // Control handles (in Value space)
    const c0 = toCanvas(0, 0, 1);
    const c1 = toCanvas(p1.x, p1.y, 1);
    const c2 = toCanvas(p2.x, p2.y, 1);
    const c3 = toCanvas(1, 1, 1);

    ctx.strokeStyle = "rgba(252, 213, 53, 0.65)";
    ctx.lineWidth = 1.5;
    ctx.beginPath(); ctx.moveTo(c0.x, c0.y); ctx.lineTo(c1.x, c1.y); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(c3.x, c3.y); ctx.lineTo(c2.x, c2.y); ctx.stroke();

    [c1, c2].forEach((pt) => {
      ctx.fillStyle = "#fcd535";
      ctx.beginPath(); ctx.arc(pt.x, pt.y, 7, 0, Math.PI * 2); ctx.fill();
    });
  }

  function syncInputs() {
    document.getElementById("p1x").value = p1.x.toFixed(2);
    document.getElementById("p1y").value = p1.y.toFixed(2);
    document.getElementById("p2x").value = p2.x.toFixed(2);
    document.getElementById("p2y").value = p2.y.toFixed(2);
    draw();
  }

  function selectPreset(slug) {
    const found = presets.find((p) => p.slug === slug);
    if (!found) return;
    activeSlug = found.slug;
    p1 = { x: found.p1x, y: found.p1y };
    p2 = { x: found.p2x, y: found.p2y };
    document.getElementById("curve-desc").textContent = found.description || "";
    document.querySelectorAll(".preset-pill").forEach((el) => {
      el.classList.toggle("active", el.dataset.slug === slug);
    });
    syncInputs();
  }

  function renderPresetsBar() {
    const bar = document.getElementById("curve-presets-bar");
    bar.innerHTML = "";
    presets.forEach((p) => {
      const btn = document.createElement("button");
      btn.className = "preset-pill" + (p.slug === activeSlug ? " active" : "");
      btn.dataset.slug = p.slug;
      btn.textContent = p.name;
      btn.onclick = () => selectPreset(p.slug);
      bar.appendChild(btn);
    });
  }

  async function load() {
    const res = await fetch("/api/v1/curves");
    const data = await res.json();
    presets = data.presets || [];
    renderPresetsBar();
    selectPreset(activeSlug);
    return presets;
  }

  function animatePreview() {
    const dot = document.getElementById("motion-dot");
    const stageW = document.getElementById("motion-stage").clientWidth - 74;
    const start = performance.now();
    const dur = 1300;
    function step(now) {
      const t = Math.min(1, (now - start) / dur);
      const { val } = evalCurve(t);
      dot.style.left = `${20 + val * stageW}px`;
      if (t < 1) requestAnimationFrame(step);
    }
    requestAnimationFrame(step);
  }

  function initEvents() {
    ["p1x", "p1y", "p2x", "p2y"].forEach((id) => {
      document.getElementById(id).addEventListener("input", () => {
        p1.x = Math.max(0, Math.min(1, parseFloat(document.getElementById("p1x").value) || 0));
        p1.y = Math.max(-0.5, Math.min(1.5, parseFloat(document.getElementById("p1y").value) || 0));
        p2.x = Math.max(0, Math.min(1, parseFloat(document.getElementById("p2x").value) || 1));
        p2.y = Math.max(-0.5, Math.min(1.5, parseFloat(document.getElementById("p2y").value) || 1));
        draw();
      });
    });

    canvas.addEventListener("mousedown", (e) => {
      const rect = canvas.getBoundingClientRect();
      const mx = (e.clientX - rect.left) * (canvas.width / rect.width);
      const my = (e.clientY - rect.top) * (canvas.height / rect.height);
      const c1 = toCanvas(p1.x, p1.y, 1);
      const c2 = toCanvas(p2.x, p2.y, 1);
      if (Math.hypot(mx - c1.x, my - c1.y) < 16) dragging = "p1";
      else if (Math.hypot(mx - c2.x, my - c2.y) < 16) dragging = "p2";
    });

    window.addEventListener("mousemove", (e) => {
      if (!dragging) return;
      const rect = canvas.getBoundingClientRect();
      const mx = (e.clientX - rect.left) * (canvas.width / rect.width);
      const my = (e.clientY - rect.top) * (canvas.height / rect.height);
      const nx = Math.max(0, Math.min(1, (mx - pad) / (canvas.width - pad * 2)));
      const ny = Math.max(-0.5, Math.min(1.5, (canvas.height - pad - my) / (canvas.height - pad * 2)));
      if (dragging === "p1") p1 = { x: nx, y: ny };
      else p2 = { x: nx, y: ny };
      syncInputs();
    });

    window.addEventListener("mouseup", () => { dragging = null; });

    document.getElementById("mode-speed").onclick = () => {
      graphMode = "speed";
      document.getElementById("mode-speed").classList.add("active");
      document.getElementById("mode-value").classList.remove("active");
      draw();
    };
    document.getElementById("mode-value").onclick = () => {
      graphMode = "value";
      document.getElementById("mode-value").classList.add("active");
      document.getElementById("mode-speed").classList.remove("active");
      draw();
    };
    document.getElementById("btn-play-curve").onclick = animatePreview;

    document.getElementById("btn-save-curve").onclick = async () => {
      const name = document.getElementById("new-curve-name").value.trim();
      if (!name) return window.showToast("Digite um nome para o preset.");
      const res = await fetch("/api/v1/curves", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name, p1x: p1.x, p1y: p1.y, p2x: p2.x, p2y: p2.y, graph_mode: graphMode }),
      });
      if (!res.ok) {
        const err = await res.json();
        return window.showToast(err.detail || "Erro ao salvar curva.");
      }
      const created = await res.json();
      document.getElementById("new-curve-name").value = "";
      activeSlug = created.slug;
      await load();
      window.showToast(`Preset "${created.name}" salvo!`);
    };
  }

  initEvents();
  return { load, getPresets: () => presets };
})();
