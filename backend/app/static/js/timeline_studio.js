/**
 * Desafira Timeline Studio (CapCut-style multi-track + Preview + Earshot + Openverse)
 */
(() => {
  const TRACKS = [
    { id: "video", label: "Vídeo / Cenas", color: "#2563eb" },
    { id: "tts", label: "Narração (TTS)", color: "#059669" },
    { id: "sfx", label: "SFX (Earshot)", color: "#d97706" },
    { id: "music", label: "Música", color: "#7c3aed" },
    { id: "captions", label: "Legendas", color: "#db2777" },
  ];

  let currentProjectId = null;
  let currentProject = null;
  let currentClips = [];
  let selectedClipId = null;

  const selProject = () => document.getElementById("tl-project-select");
  const badgeFormat = () => document.getElementById("tl-format-badge");
  const previewStage = () => document.getElementById("tl-preview-stage");
  const previewVideo = () => document.getElementById("tl-preview-video");
  const previewPlaceholder = () => document.getElementById("tl-preview-placeholder");
  const rulerEl = () => document.getElementById("tl-ruler");
  const tracksEl = () => document.getElementById("tl-tracks");

  async function loadProjectOptions(preferredId = null) {
    const sel = selProject();
    if (!sel) return;
    try {
      const res = await fetch("/api/v1/projects");
      const data = await res.json();
      const projects = data.projects || [];
      sel.innerHTML = projects.length
        ? projects
            .map(
              (p) =>
                `<option value="${p.id}">#${p.id} — ${p.title} (${p.aspect_ratio || "9:16"})</option>`
            )
            .join("")
        : `<option value="">Nenhum projeto ainda</option>`;

      if (preferredId && projects.some((p) => p.id === Number(preferredId))) {
        currentProjectId = Number(preferredId);
      } else if (!currentProjectId || !projects.some((p) => p.id === currentProjectId)) {
        currentProjectId = projects.length ? projects[0].id : null;
      }

      if (currentProjectId) {
        sel.value = String(currentProjectId);
        await loadTimeline(currentProjectId);
      } else {
        renderEmptyTracks();
      }
    } catch {}
  }

  async function loadTimeline(projectId) {
    if (!projectId) return;
    currentProjectId = Number(projectId);
    try {
      const res = await fetch(`/api/v1/projects/${currentProjectId}/timeline`);
      if (!res.ok) return;
      const data = await res.json();
      currentProject = data.project;
      currentClips = data.clips || [];
      renderPreview();
      renderMultiTracks();
    } catch {}
  }

  function renderPreview() {
    if (!currentProject) return;
    const is16x9 = currentProject.aspect_ratio === "16:9";
    if (badgeFormat()) {
      badgeFormat().textContent = `${currentProject.aspect_ratio || "9:16"} · ${
        currentProject.pipeline_mode === "long" ? "Longo" : "Curto"
      }`;
    }
    const stage = previewStage();
    if (stage) {
      stage.classList.toggle("ratio-16x9", is16x9);
      stage.classList.toggle("ratio-9x16", !is16x9);
    }

    const vid = previewVideo();
    const ph = previewPlaceholder();
    if (currentProject.video_url && currentProject.status === "completed") {
      vid.src = `${currentProject.video_url}?t=${Date.now()}`;
      vid.classList.remove("hidden");
      ph.classList.add("hidden");
    } else {
      vid.classList.add("hidden");
      ph.classList.remove("hidden");
      document.getElementById("tl-preview-title").textContent = currentProject.title;
      document.getElementById("tl-preview-sub").textContent =
        currentProject.status === "rendering"
          ? currentProject.error_message || "Renderizando MP4..."
          : `${currentClips.length} clipe(s) na timeline. Clique em Exportar MP4 para visualizar.`;
    }
  }

  function renderEmptyTracks() {
    if (rulerEl()) rulerEl().innerHTML = "";
    if (!tracksEl()) return;
    tracksEl().innerHTML = TRACKS.map(
      (t) => `<div class="tl-track-row"><div class="tl-track-name">${t.label}</div><div class="tl-track-lane"></div></div>`
    ).join("");
  }

  function renderMultiTracks() {
    const maxEndMs = Math.max(
      10000,
      ...currentClips.map((c) => (c.start_ms || 0) + (c.duration_ms || 1000))
    );
    const pxPerSec = 42;
    const totalWidthPx = Math.max(760, Math.ceil((maxEndMs / 1000) * pxPerSec));

    // Ruler
    const ruler = rulerEl();
    if (ruler) {
      let ticks = "";
      const totalSecs = Math.ceil(maxEndMs / 1000);
      for (let s = 0; s <= totalSecs; s += 2) {
        ticks += `<span class="tl-tick" style="left:${130 + s * pxPerSec}px">${s}s</span>`;
      }
      ruler.innerHTML = `<div class="tl-ruler-inner" style="width:${130 + totalWidthPx}px">${ticks}</div>`;
    }

    const box = tracksEl();
    if (!box) return;
    box.innerHTML = TRACKS.map((tr) => {
      const clips = currentClips.filter((c) => c.track === tr.id);
      const blocks = clips
        .map((c) => {
          const left = Math.round(((c.start_ms || 0) / 1000) * pxPerSec);
          const width = Math.max(54, Math.round(((c.duration_ms || 1000) / 1000) * pxPerSec));
          const activeClass = c.id === selectedClipId ? "selected" : "";
          return `<div class="tl-clip ${activeClass}" data-clip-id="${c.id}" style="left:${left}px;width:${width}px;border-color:${tr.color};background:${tr.color}22" title="${c.label} (${c.start_ms}ms - ${c.start_ms + c.duration_ms}ms)">
            <span class="tl-clip-label">${c.label}</span>
          </div>`;
        })
        .join("");
      return `<div class="tl-track-row">
        <div class="tl-track-name">${tr.label}</div>
        <div class="tl-track-lane" style="width:${totalWidthPx}px">${blocks}</div>
      </div>`;
    }).join("");

    box.querySelectorAll(".tl-clip").forEach((el) => {
      el.onclick = () => {
        const cid = Number(el.dataset.clipId);
        const clip = currentClips.find((c) => c.id === cid);
        if (!clip) return;
        selectedClipId = cid;
        renderMultiTracks();
        openInspector(clip);
      };
    });
  }

  function openInspector(clip) {
    const insp = document.getElementById("tl-clip-inspector");
    if (!insp) return;
    insp.classList.remove("hidden");
    document.getElementById("tl-insp-title").textContent = `Clipe #${clip.id} (${clip.track})`;
    document.getElementById("tl-insp-start").value = clip.start_ms;
    document.getElementById("tl-insp-dur").value = clip.duration_ms;
    document.getElementById("tl-insp-vol").value = clip.volume;
    document.getElementById("tl-insp-label").value = clip.label;
  }

  selProject()?.addEventListener("change", (e) => {
    selectedClipId = null;
    document.getElementById("tl-clip-inspector")?.classList.add("hidden");
    loadTimeline(e.target.value);
  });

  document.getElementById("btn-tl-refresh")?.addEventListener("click", () => {
    loadProjectOptions(currentProjectId);
  });

  document.getElementById("btn-tl-render")?.addEventListener("click", async () => {
    if (!currentProjectId) return window.showToast("Selecione um projeto primeiro.");
    const res = await fetch(`/api/v1/projects/${currentProjectId}/timeline/render`, { method: "POST" });
    if (!res.ok) return window.showToast("Erro ao iniciar render da timeline.");
    window.showToast("Renderizando timeline em MP4...");
    const poll = setInterval(async () => {
      await loadTimeline(currentProjectId);
      if (currentProject && currentProject.status !== "rendering") {
        clearInterval(poll);
        window.showToast(
          currentProject.status === "completed"
            ? "Timeline exportada com sucesso!"
            : `Erro no render: ${currentProject.error_message}`
        );
      }
    }, 2500);
  });

  document.getElementById("btn-tl-add-sfx")?.addEventListener("click", async () => {
    if (!currentProjectId) return window.showToast("Selecione um projeto primeiro.");
    const prompt = document.getElementById("tl-sfx-prompt").value.trim();
    if (!prompt) return window.showToast("Descreva o efeito sonoro.");
    window.showToast("Gerando SFX via Earshot (CPU)...");
    const res = await fetch("/api/v1/sfx/generate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ prompt, duration_seconds: 1.5 }),
    });
    const data = await res.json();
    if (!res.ok) return window.showToast(data.detail || "Erro ao gerar SFX.");
    await fetch(`/api/v1/projects/${currentProjectId}/timeline/clips`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        track: "sfx",
        label: prompt,
        source_path: data.sfx_path,
        source_url: data.sfx_url,
        start_ms: 0,
        duration_ms: 1500,
        volume: 0.7,
      }),
    });
    window.showToast("SFX adicionado à timeline!");
    await loadTimeline(currentProjectId);
  });

  document.getElementById("btn-tl-ov-search")?.addEventListener("click", async () => {
    const q = document.getElementById("tl-ov-query").value.trim();
    const mediaType = document.getElementById("tl-ov-type").value;
    if (!q) return window.showToast("Digite um termo para buscar no Openverse.");
    const box = document.getElementById("tl-ov-results");
    box.innerHTML = `<span class="muted">Buscando...</span>`;
    const res = await fetch(`/api/v1/media/openverse?q=${encodeURIComponent(q)}&media_type=${mediaType}`);
    const data = await res.json();
    const items = data.results || [];
    box.innerHTML = items.length
      ? items
          .map(
            (it, idx) =>
              `<button class="chip-btn ov-pick" data-idx="${idx}" title="${it.title || ""}">${(it.title || "Mídia").slice(0, 26)}</button>`
          )
          .join("")
      : `<span class="muted">Nenhum resultado.</span>`;
    box.querySelectorAll(".ov-pick").forEach((btn) => {
      btn.onclick = async () => {
        if (!currentProjectId) return window.showToast("Selecione um projeto primeiro.");
        const item = items[Number(btn.dataset.idx)];
        const track = mediaType === "audio" ? "music" : "video";
        const lastEnd = currentClips
          .filter((c) => c.track === track)
          .reduce((acc, c) => Math.max(acc, (c.start_ms || 0) + (c.duration_ms || 0)), 0);
        await fetch(`/api/v1/projects/${currentProjectId}/timeline/clips`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            track,
            label: (item.title || q).slice(0, 40),
            source_url: item.url,
            start_ms: track === "music" ? 0 : lastEnd,
            duration_ms: track === "music" ? 15000 : 4000,
            volume: track === "music" ? 0.18 : 1.0,
          }),
        });
        window.showToast("Mídia adicionada à timeline!");
        await loadTimeline(currentProjectId);
      };
    });
  });

  document.getElementById("btn-tl-add-cap")?.addEventListener("click", async () => {
    if (!currentProjectId) return window.showToast("Selecione um projeto primeiro.");
    const text = document.getElementById("tl-cap-text").value.trim();
    if (!text) return window.showToast("Digite o texto da legenda.");
    const lastEnd = currentClips
      .filter((c) => c.track === "captions")
      .reduce((acc, c) => Math.max(acc, (c.start_ms || 0) + (c.duration_ms || 0)), 0);
    await fetch(`/api/v1/projects/${currentProjectId}/timeline/clips`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        track: "captions",
        label: text,
        start_ms: lastEnd,
        duration_ms: 3000,
        volume: 1.0,
      }),
    });
    document.getElementById("tl-cap-text").value = "";
    window.showToast("Legenda adicionada!");
    await loadTimeline(currentProjectId);
  });

  document.getElementById("btn-tl-insp-save")?.addEventListener("click", async () => {
    if (!selectedClipId) return;
    await fetch(`/api/v1/timeline/clips/${selectedClipId}`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        start_ms: Number(document.getElementById("tl-insp-start").value),
        duration_ms: Number(document.getElementById("tl-insp-dur").value),
        volume: Number(document.getElementById("tl-insp-vol").value),
        label: document.getElementById("tl-insp-label").value,
      }),
    });
    window.showToast("Clipe atualizado!");
    await loadTimeline(currentProjectId);
  });

  document.getElementById("btn-tl-insp-del")?.addEventListener("click", async () => {
    if (!selectedClipId) return;
    await fetch(`/api/v1/timeline/clips/${selectedClipId}`, { method: "DELETE" });
    selectedClipId = null;
    document.getElementById("tl-clip-inspector")?.classList.add("hidden");
    window.showToast("Clipe removido!");
    await loadTimeline(currentProjectId);
  });

  window.refreshTimelineStudio = (preferredProjectId = null) => {
    loadProjectOptions(preferredProjectId);
  };

  loadProjectOptions();
})();
