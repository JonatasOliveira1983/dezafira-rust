/**
 * InstaTikYou Local Studio Main Controller
 */
window.showToast = (msg) => {
  const el = document.getElementById("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  setTimeout(() => el.classList.add("hidden"), 3200);
};

(() => {
  let libraryManifest = null;
  let curvePresets = [];
  let timelineScenes = [
    {
      narration_text: "Em 2026, um estagiário colocou um botão de café grátis na copa.",
      duration_seconds: 1.5,
      scene_3d_id: "office_coffee_3d",
      char_head: "head_cream",
      char_expression: "surprised",
      char_hair: "dark_swoop",
      char_pose: "holding_item",
      char_outfit: "office_shirt",
      char_prop: "coffee_mug",
      curve_preset: "pico",
      camera_motion: "zoom_in",
    },
    {
      narration_text: "No primeiro dia, ninguém acreditou no aviso da porta.",
      duration_seconds: 1.4,
      scene_3d_id: "corporate_hall_3d",
      char_head: "head_cream",
      char_expression: "suspicious",
      char_hair: "dark_swoop",
      char_pose: "idle",
      char_outfit: "office_shirt",
      char_prop: "none",
      curve_preset: "arranque_tardio",
      camera_motion: "pan_left",
    },
    {
      narration_text: "Bastou um gole e o escritório inteiro virou o paraíso.",
      duration_seconds: 1.5,
      scene_3d_id: "office_coffee_3d",
      char_head: "head_cream",
      char_expression: "excited",
      char_hair: "dark_swoop",
      char_pose: "celebrating",
      char_outfit: "office_shirt",
      char_prop: "coffee_mug",
      curve_preset: "geo_all_day",
      camera_motion: "pop_center",
    },
  ];

  // Tab switching
  document.querySelectorAll("#main-tabs .tab-btn").forEach((btn) => {
    btn.onclick = () => {
      const target = btn.dataset.tab;
      document.querySelectorAll("#main-tabs .tab-btn").forEach((b) => b.classList.remove("active"));
      document.querySelectorAll(".tab-panel").forEach((p) => p.classList.remove("active"));
      btn.classList.add("active");
      document.getElementById(`tab-${target}`).classList.add("active");
      document.getElementById("left-sidebar")?.classList.remove("open");
    };
  });

  // Mobile drawers
  document.getElementById("btn-mobile-menu")?.addEventListener("click", () => {
    document.getElementById("left-sidebar")?.classList.toggle("open");
    document.getElementById("hermes-panel")?.classList.remove("open");
  });
  document.getElementById("btn-mobile-hermes")?.addEventListener("click", () => {
    document.getElementById("hermes-panel")?.classList.toggle("open");
    document.getElementById("left-sidebar")?.classList.remove("open");
  });

  async function loadHealth() {
    const res = await fetch("/health");
    const h = await res.json();
    const engPill = document.getElementById("pill-engine");
    if (engPill) {
      engPill.textContent = h.engine === "rust-axum" ? "Rust: Axum" : "Python: FastAPI";
      engPill.className = "pill ok";
    }

    const tursoPill = document.getElementById("pill-turso");
    if (tursoPill) {
      tursoPill.textContent = h.turso_configured ? "Turso: OK" : "SQLite: Local";
      tursoPill.className = "pill " + (h.turso_configured ? "ok" : "warn");
    }

    const dsPill = document.getElementById("pill-deepseek");
    if (dsPill) {
      dsPill.textContent = h.deepseek_configured ? "DeepSeek: OK" : "DeepSeek: Sem Chave";
      dsPill.className = "pill " + (h.deepseek_configured ? "ok" : "warn");
    }

    const apiPill = document.getElementById("pill-api");
    if (apiPill) {
      apiPill.textContent = h.google_api_configured ? "Gemini: OK" : "Gemini: Sem Chave";
      apiPill.className = "pill " + (h.google_api_configured ? "ok" : "warn");
    }

    const ffPill = document.getElementById("pill-ffmpeg");
    if (ffPill) {
      ffPill.textContent = h.ffmpeg_available ? "FFmpeg: OK" : "FFmpeg: Ausente";
      ffPill.className = "pill " + (h.ffmpeg_available ? "ok" : "warn");
    }

    await loadKaggleHealth();
  }

  async function loadKaggleHealth() {
    const kPill = document.getElementById("pill-kaggle");
    const kText = document.getElementById("kaggle-status-text");
    try {
      const res = await fetch("/api/v1/kaggle/health");
      const k = await res.json();
      if (!k.configured) {
        if (kPill) { kPill.textContent = "Kaggle GPU: Aguardando URL"; kPill.className = "pill warn"; }
        if (kText) kText.textContent = "KAGGLE_WORKER_URL ainda não configurada no .env. Assim que o kernel jonatasoliveira1983/instatikyou-gpu-worker gerar o link trycloudflare.com, adicione ao .env e reinicie.";
      } else if (k.reachable) {
        const gpus = k.worker?.gpus ?? "?";
        if (kPill) { kPill.textContent = `Kaggle GPU: Online (${gpus} GPU)`; kPill.className = "pill ok"; }
        if (kText) kText.textContent = `Worker conectado! GPUs ativas: ${gpus} | Modelo carregado: ${k.worker?.active_model || "nenhum (sob demanda)"}`;
      } else {
        if (kPill) { kPill.textContent = "Kaggle GPU: Offline"; kPill.className = "pill warn"; }
        if (kText) kText.textContent = `URL configurada, mas o worker não respondeu (${k.error || k.status_code || "offline"}).`;
      }
    } catch {
      if (kPill) { kPill.textContent = "Kaggle GPU: Erro"; kPill.className = "pill warn"; }
    }
  }

  let projectsPollTimer = null;

  async function loadProjects() {
    clearTimeout(projectsPollTimer);
    const res = await fetch("/api/v1/projects");
    const data = await res.json();
    const grid = document.getElementById("projects-grid");
    grid.innerHTML = "";
    const projects = data.projects || [];
    if (!projects.length) {
      grid.innerHTML = `<div class="card"><p class="muted">Nenhum vídeo criado ainda. Vá na aba <strong>Criar Vídeo</strong> para produzir o primeiro!</p></div>`;
      return;
    }

    let hasRendering = false;
    projects.forEach((p) => {
      if (p.status === "rendering") hasRendering = true;
      const card = document.createElement("div");
      card.className = "project-card";

      const mediaHtml = p.video_url && p.status === "completed"
        ? `<div class="video-frame"><video src="${p.video_url}?t=${Date.now()}" controls playsinline></video></div>`
        : `<div class="video-frame"><span class="muted">${p.status === "rendering" ? (p.error_message || "Renderizando 9:16...") : p.status === "failed" ? (p.error_message || "Falha no render") : "Aguardando render"}</span></div>`;

      card.innerHTML = `
        <div class="project-top">
          <div class="project-title">${p.title}</div>
          <span class="badge ${p.status}">${p.status}</span>
        </div>
        <div class="muted">${p.scenes.length} cenas • Voz: ${p.voice_name} • ${p.duration_seconds || 0}s</div>
        ${mediaHtml}
        <div class="project-actions">
          ${p.video_url && p.status === "completed" ? `<a class="btn btn-gold btn-sm" href="${p.video_url}" download>Baixar MP4</a>` : ""}
          <button class="btn btn-outline btn-sm btn-rerender">Renderizar</button>
          <button class="btn btn-danger btn-sm btn-del">Excluir</button>
        </div>
      `;

      card.querySelector(".btn-rerender").onclick = async () => {
        await fetch(`/api/v1/projects/${p.id}/render`, { method: "POST" });
        window.showToast("Renderização iniciada!");
        loadProjects();
      };
      card.querySelector(".btn-del").onclick = async () => {
        await fetch(`/api/v1/projects/${p.id}`, { method: "DELETE" });
        window.showToast("Projeto excluído.");
        loadProjects();
      };

      grid.appendChild(card);
    });

    if (hasRendering) projectsPollTimer = setTimeout(loadProjects, 3500);
  }

  async function loadVoices() {
    const res = await fetch("/api/v1/tts/voices");
    const data = await res.json();
    const sel = document.getElementById("voice-select");
    sel.innerHTML = "";
    (data.voices || []).forEach((v) => {
      const opt = document.createElement("option");
      opt.value = v.id;
      opt.textContent = v.label;
      sel.appendChild(opt);
    });
  }

  function optionList(items, selected) {
    return items.map((it) => `<option value="${it.id || it.slug}" ${(it.id || it.slug) === selected ? "selected" : ""}>${it.name}</option>`).join("");
  }

  function renderTimeline() {
    if (!libraryManifest) return;
    const container = document.getElementById("scenes-timeline");
    container.innerHTML = "";
    timelineScenes.forEach((sc, idx) => {
      const card = document.createElement("div");
      card.className = "scene-card";
      card.innerHTML = `
        <div class="scene-card-head">
          <span>Cena ${idx + 1}</span>
          <button class="btn btn-danger btn-sm btn-rm-scene">Remover</button>
        </div>
        <label>Narração / Legenda
          <textarea rows="2" class="sc-text">${sc.narration_text}</textarea>
        </label>
        <div class="scene-row-2">
          <label>Cenário 3D
            <select class="sc-3d">${optionList(libraryManifest.scenes_3d, sc.scene_3d_id)}</select>
          </label>
          <label>Expressão 2D
            <select class="sc-expr">${optionList(libraryManifest.expressions, sc.char_expression)}</select>
          </label>
        </div>
        <div class="scene-row-2">
          <label>Pose
            <select class="sc-pose">${optionList(libraryManifest.poses || [], sc.char_pose || "holding_item")}</select>
          </label>
          <label>Objeto (Prop)
            <select class="sc-prop">${optionList(libraryManifest.props || [], sc.char_prop || "none")}</select>
          </label>
        </div>
        <div class="scene-row-2">
          <label>Curva de Movimento
            <select class="sc-curve">${optionList(curvePresets, sc.curve_preset)}</select>
          </label>
          <label>Câmera
            <select class="sc-cam">
              ${["zoom_in", "zoom_out", "pan_left", "pan_right", "pop_center"].map((m) => `<option value="${m}" ${m === sc.camera_motion ? "selected" : ""}>${m}</option>`).join("")}
            </select>
          </label>
        </div>
      `;

      card.querySelector(".sc-text").oninput = (e) => { sc.narration_text = e.target.value; };
      card.querySelector(".sc-3d").onchange = (e) => { sc.scene_3d_id = e.target.value; };
      card.querySelector(".sc-expr").onchange = (e) => { sc.char_expression = e.target.value; };
      card.querySelector(".sc-pose").onchange = (e) => { sc.char_pose = e.target.value; };
      card.querySelector(".sc-prop").onchange = (e) => { sc.char_prop = e.target.value; };
      card.querySelector(".sc-curve").onchange = (e) => { sc.curve_preset = e.target.value; };
      card.querySelector(".sc-cam").onchange = (e) => { sc.camera_motion = e.target.value; };
      card.querySelector(".btn-rm-scene").onclick = () => {
        if (timelineScenes.length <= 1) return;
        timelineScenes.splice(idx, 1);
        renderTimeline();
      };

      container.appendChild(card);
    });
  }

  document.getElementById("btn-refresh-projects").onclick = loadProjects;
  document.getElementById("btn-add-scene").onclick = () => {
    timelineScenes.push({
      narration_text: "Nova cena de impacto...",
      duration_seconds: 1.4,
      scene_3d_id: "office_coffee_3d",
      char_head: "head_cream",
      char_expression: "shocked",
      char_hair: "dark_swoop",
      char_outfit: "office_shirt",
      char_prop: "none",
      curve_preset: "pico",
      camera_motion: "zoom_in",
    });
    renderTimeline();
  };

  document.getElementById("btn-test-voice").onclick = async () => {
    const voice = document.getElementById("voice-select").value;
    const text = timelineScenes[0]?.narration_text || "Teste de voz profissional para o InstaTikYou.";
    window.showToast("Gerando voz com Gemini TTS...");
    const res = await fetch("/api/v1/tts/generate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ text, voice_name: voice }),
    });
    if (!res.ok) {
      const err = await res.json();
      return window.showToast(err.detail || "Erro ao gerar áudio.");
    }
    const data = await res.json();
    const audio = document.getElementById("voice-test-audio");
    audio.src = data.audio_url;
    audio.classList.remove("hidden");
    audio.play();
    window.showToast(`Áudio gerado (${data.duration_seconds}s)!`);
  };

  document.getElementById("btn-gen-script").onclick = async () => {
    const topic = document.getElementById("script-topic").value.trim();
    if (!topic) return window.showToast("Digite um tema para gerar o roteiro.");
    window.showToast("Gerando roteiro em cenas curtas com Gemini...");
    const res = await fetch("/api/v1/tts/script", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ topic, target_scenes: 8 }),
    });
    if (!res.ok) {
      const err = await res.json();
      return window.showToast(err.detail || "Erro ao gerar roteiro.");
    }
    const data = await res.json();
    document.getElementById("project-title").value = data.title || topic;
    timelineScenes = (data.scenes || []).map((s) => ({
      narration_text: s.narration_text || "",
      duration_seconds: 1.4,
      scene_3d_id: s.scene_3d_id || "office_coffee_3d",
      char_head: "head_cream",
      char_expression: s.char_expression || "surprised",
      char_hair: "dark_swoop",
      char_outfit: "office_shirt",
      char_prop: "none",
      curve_preset: s.curve_preset || "pico",
      camera_motion: s.camera_motion || "zoom_in",
    }));
    renderTimeline();
    window.showToast(`Roteiro criado com ${timelineScenes.length} cenas!`);
  };

  document.getElementById("btn-create-render").onclick = async () => {
    const title = document.getElementById("project-title").value.trim() || "Vídeo Desafira";
    const voice = document.getElementById("voice-select").value;
    const bgmId = document.getElementById("bgm-select").value || "bgm-carefree";
    const aspectRatio = document.getElementById("project-aspect")?.value || "9:16";
    const pipelineMode = document.getElementById("project-mode")?.value || "short";
    const createRes = await fetch("/api/v1/projects", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        title,
        voice_name: voice,
        bgm_id: bgmId,
        aspect_ratio: aspectRatio,
        pipeline_mode: pipelineMode,
        scenes: timelineScenes,
      }),
    });
    if (!createRes.ok) return window.showToast("Erro ao criar projeto.");
    const proj = await createRes.json();
    await fetch(`/api/v1/projects/${proj.id}/render`, { method: "POST" });
    window.showToast("Renderização iniciada! Acompanhe na Timeline ou em Resultados.");
    window.refreshTimelineStudio?.(proj.id);
    document.querySelector('[data-tab="results"]').click();
    loadProjects();
  };

  document.getElementById("btn-kaggle-check")?.addEventListener("click", async () => {
    await loadKaggleHealth();
    window.showToast("Status do Kaggle atualizado.");
  });

  document.getElementById("btn-kaggle-video")?.addEventListener("click", async () => {
    const prompt = document.getElementById("kaggle-video-prompt").value.trim();
    const model = document.getElementById("kaggle-video-model").value;
    if (!prompt) return window.showToast("Digite um prompt para gerar o vídeo.");
    window.showToast(`Gerando vídeo na GPU Kaggle (${model})...`);
    const res = await fetch("/api/v1/kaggle/video", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ prompt, model }),
    });
    const data = await res.json();
    if (!res.ok) return window.showToast(data.detail || "Erro ao gerar vídeo no Kaggle.");
    const vid = document.getElementById("kaggle-video-preview");
    vid.src = data.video_url;
    vid.classList.remove("hidden");
    window.showToast("Clipe MP4 gerado na GPU Kaggle!");
  });

  document.getElementById("btn-kaggle-llm")?.addEventListener("click", async () => {
    const prompt = document.getElementById("kaggle-llm-prompt").value.trim();
    if (!prompt) return window.showToast("Digite um prompt para o Qwen3.");
    const out = document.getElementById("kaggle-llm-output");
    out.textContent = "Processando no Qwen3-Coder-30B (Kaggle)...";
    const res = await fetch("/api/v1/kaggle/llm", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ prompt }),
    });
    const data = await res.json();
    if (!res.ok) {
      out.textContent = data.detail || "Erro ao chamar Kaggle LLM.";
      return;
    }
    out.textContent = data.text || JSON.stringify(data, null, 2);
  });

  async function loadProductsAndTraffic() {
    try {
      const [pRes, cRes] = await Promise.all([
        fetch("/api/v1/products"),
        fetch("/api/v1/traffic/campaigns"),
      ]);
      const pData = await pRes.json();
      const cData = await cRes.json();

      const pList = document.getElementById("products-list");
      if (pList) {
        const items = pData.products || [];
        pList.innerHTML = items.length
          ? items
              .map(
                (p) => `
              <div style="border:1px solid var(--border);border-radius:6px;padding:10px;background:var(--bg);">
                <strong>${p.name}</strong> <span class="muted" style="font-family:var(--font-mono);font-size:11px;">(${p.slug})</span>
                <div class="muted" style="margin-top:4px;">${p.summary || ""}</div>
              </div>`
              )
              .join("")
          : `<p class="muted">Nenhum produto cadastrado.</p>`;
      }

      const cList = document.getElementById("campaigns-list");
      if (cList) {
        const camps = cData.campaigns || [];
        cList.innerHTML = camps.length
          ? camps
              .map(
                (c) => `
              <div style="border:1px solid var(--border);border-radius:6px;padding:10px;background:var(--bg);">
                <strong>${c.seo_title}</strong>
                <div class="muted" style="font-family:var(--font-mono);font-size:11px;margin-top:4px;">${c.hashtags} · ${c.platforms}</div>
              </div>`
              )
              .join("")
          : `<p class="muted">Nenhuma campanha agendada ainda.</p>`;
      }
    } catch {}
  }

  document.getElementById("btn-save-product")?.addEventListener("click", async () => {
    const body = {
      slug: document.getElementById("prod-slug").value.trim(),
      name: document.getElementById("prod-name").value.trim(),
      target_audience: document.getElementById("prod-audience").value.trim(),
      tone: document.getElementById("prod-tone").value.trim(),
      cta_url: document.getElementById("prod-cta").value.trim(),
      summary: document.getElementById("prod-summary").value.trim(),
    };
    const res = await fetch("/api/v1/products", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
    });
    const data = await res.json();
    if (!res.ok) return window.showToast(data.detail || "Erro ao salvar produto.");
    window.showToast("Produto salvo no Turso!");
    loadProductsAndTraffic();
  });

  function formatHermesMarkdown(raw) {
    const esc = (s) =>
      String(s)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;");
    let html = esc(raw)
      .replace(/^###\s+(.+)$/gm, "<strong>$1</strong>")
      .replace(/^##\s+(.+)$/gm, "<strong>$1</strong>")
      .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
      .replace(/`([^`]+)`/g, `<code style="font-family:var(--font-mono);background:rgba(255,255,255,0.08);padding:1px 4px;border-radius:3px;">$1</code>`)
      .replace(/(\/media\/audio\/[^\s<]+\.wav)/g, `<a href="$1" target="_blank" style="color:#fff;text-decoration:underline;">$1</a><audio controls src="$1" style="width:100%;margin-top:6px;"></audio>`)
      .replace(/(\/media\/renders\/[^\s<]+\.mp4)/g, `<a href="$1" target="_blank" style="color:#fff;text-decoration:underline;">$1</a>`);
    return html;
  }

  function appendHermesBubble(role, text, meta = "") {
    const box = document.getElementById("hermes-messages");
    if (!box) return;
    const div = document.createElement("div");
    div.className = `hm-msg ${role}`;
    if (role === "assistant") {
      div.innerHTML = formatHermesMarkdown(text);
    } else {
      div.textContent = text;
    }
    if (meta) {
      const m = document.createElement("div");
      m.className = "hm-meta";
      m.textContent = meta;
      div.appendChild(m);
    }
    box.appendChild(div);
    box.scrollTop = box.scrollHeight;
  }

  async function loadHermesHistory() {
    try {
      const res = await fetch("/api/v1/hermes/history");
      const data = await res.json();
      const box = document.getElementById("hermes-messages");
      if (!box) return;
      box.innerHTML = "";
      const msgs = data.messages || [];
      if (!msgs.length) {
        appendHermesBubble(
          "assistant",
          "Hermes pronto. Posso consultar seus produtos, criar roteiros, gerar vídeos/áudios no Kaggle GPU e agendar SEO.",
          "laya + deepseek + mcp"
        );
        return;
      }
      msgs.forEach((m) => appendHermesBubble(m.role, m.content));
    } catch {}
  }

  async function sendHermesMessage(customText = null) {
    const input = document.getElementById("hermes-input");
    const msg = (customText ?? input.value).trim();
    if (!msg) return;
    if (!customText) input.value = "";
    appendHermesBubble("user", msg);

    const sendBtn = document.getElementById("btn-hermes-send");
    sendBtn.disabled = true;
    sendBtn.textContent = "...";
    try {
      const res = await fetch("/api/v1/hermes/chat", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ message: msg, session_id: "default" }),
      });
      const data = await res.json();
      if (!res.ok) {
        appendHermesBubble("assistant", data.detail || "Erro ao falar com Hermes.");
      } else {
        const tools = (data.tools_executed || []).map((t) => t.tool).join(", ");
        const meta = `${data.intent} · ${data.llm_engine}${tools ? " · MCP: " + tools : ""}`;
        appendHermesBubble("assistant", data.reply, meta);
        if (tools) {
          loadProjects();
          loadProductsAndTraffic();
          window.refreshTimelineStudio?.();
        }
      }
    } catch {
      appendHermesBubble("assistant", "Falha de conexão com o servidor.");
    } finally {
      sendBtn.disabled = false;
      sendBtn.textContent = "Enviar";
    }
  }

  document.getElementById("btn-hermes-send")?.addEventListener("click", () => sendHermesMessage());
  document.getElementById("hermes-input")?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") sendHermesMessage();
  });
  document.getElementById("btn-hermes-clear")?.addEventListener("click", async () => {
    await fetch("/api/v1/hermes/history", { method: "DELETE" });
    loadHermesHistory();
  });
  document.querySelectorAll(".chip-btn").forEach((chip) => {
    chip.addEventListener("click", () => sendHermesMessage(chip.dataset.prompt));
  });

  async function loadAdminOverview() {
    const cardsEl = document.getElementById("admin-health-cards");
    const tableEl = document.getElementById("admin-usage-table");
    const costEl = document.getElementById("admin-total-cost");
    if (!cardsEl || !tableEl) return;

    try {
      const res = await fetch("/api/v1/admin/overview");
      const d = await res.json();
      const upMins = Math.floor((d.server?.uptime_seconds || 0) / 60);
      const kag = d.kaggle || {};
      const kagState = !kag.configured
        ? "Não configurado"
        : kag.reachable
        ? `Online (${kag.worker?.gpus || 2} GPU · ${kag.session_online_minutes || 0} min)`
        : `Offline (${kag.error ? "túnel expirado" : "desconectado"})`;

      const cards = [
        {
          title: "Servidor Render (Rust)",
          status: "Online",
          ok: true,
          detail: `Uptime atual: ${upMins} min · Hiberna após ${d.server?.render_free_sleep_minutes || 15} min sem tráfego (Free)`,
        },
        {
          title: "Banco Turso (libSQL)",
          status: d.turso?.configured ? "Online" : "Local SQLite",
          ok: !!d.turso?.configured,
          detail: `Latência: ${d.turso?.latency_ms ?? 0} ms · Plano Free`,
        },
        {
          title: "Kaggle GPU (2× T4)",
          status: kag.reachable ? "Online" : "Offline",
          ok: !!kag.reachable,
          detail: `${kagState} · Limite: ${kag.max_session_hours || 9}h/sessão · Cota: ${kag.weekly_quota_hours || 30}h/sem (US$ 0,00)`,
        },
        {
          title: "DeepSeek & Gemini",
          status: d.deepseek?.configured && d.gemini?.configured ? "Online" : "Parcial",
          ok: !!(d.deepseek?.configured && d.gemini?.configured),
          detail: `DeepSeek: ${d.deepseek?.configured ? "OK" : "Ausente"} · Gemini TTS hoje: ${d.gemini?.tts_calls_today ?? 0}/${d.gemini?.free_tts_daily_limit ?? 10}`,
        },
      ];

      cardsEl.innerHTML = cards
        .map(
          (c) => `
          <div class="card">
            <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;">
              <h3 style="margin:0;">${c.title}</h3>
              <span class="pill ${c.ok ? "ok" : "warn"}">${c.status}</span>
            </div>
            <p class="muted" style="font-size:12px;">${c.detail}</p>
          </div>`
        )
        .join("");

      if (costEl) {
        costEl.textContent = `Total: US$ ${(d.costs?.total_usd ?? 0).toFixed(4)} (R$ ${(d.costs?.total_brl ?? 0).toFixed(2)})`;
      }

      const rows = d.usage || [];
      if (!rows.length) {
        tableEl.innerHTML = `<p class="muted">Nenhum consumo registrado ainda.</p>`;
      } else {
        tableEl.innerHTML = `
          <table style="width:100%;border-collapse:collapse;font-size:12px;">
            <thead>
              <tr style="border-bottom:1px solid var(--border);text-align:left;color:var(--muted);">
                <th style="padding:8px;">Serviço</th>
                <th style="padding:8px;">Hoje</th>
                <th style="padding:8px;">Total</th>
                <th style="padding:8px;">Unidades (Tokens/Seg)</th>
                <th style="padding:8px;">Custo Est. (USD)</th>
                <th style="padding:8px;">Último Uso</th>
              </tr>
            </thead>
            <tbody>
              ${rows
                .map(
                  (r) => `
                <tr style="border-bottom:1px solid var(--border);">
                  <td style="padding:8px;font-family:var(--font-mono);">${r.service}</td>
                  <td style="padding:8px;">${r.calls_today}</td>
                  <td style="padding:8px;">${r.total_calls}</td>
                  <td style="padding:8px;">${Number(r.units_total || 0).toFixed(1)}</td>
                  <td style="padding:8px;font-family:var(--font-mono);">$${Number(r.estimated_cost_usd || 0).toFixed(4)}</td>
                  <td style="padding:8px;color:var(--muted);">${r.last_used || "-"}</td>
                </tr>`
                )
                .join("")}
            </tbody>
          </table>`;
      }
    } catch {}
  }

  document.getElementById("btn-admin-refresh")?.addEventListener("click", async () => {
    await loadHealth();
    await loadAdminOverview();
    window.showToast("Painel Admin atualizado.");
  });

  (async () => {
    await loadHealth();
    libraryManifest = await window.CharacterBuilder.load();
    const bgmSel = document.getElementById("bgm-select");
    bgmSel.innerHTML = (libraryManifest.bgm || []).map((b) => `<option value="${b.id}">${b.name}</option>`).join("");
    curvePresets = await window.CurvesEditor.load();
    await loadVoices();
    renderTimeline();
    await loadProjects();
    await loadProductsAndTraffic();
    await loadHermesHistory();
    await loadAdminOverview();
    setInterval(() => {
      loadHealth();
      loadAdminOverview();
    }, 30000);
  })();
})();
