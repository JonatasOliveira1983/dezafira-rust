/**
 * 2D Character Builder & Visual Asset Library Browser
 */
window.CharacterBuilder = (() => {
  let manifest = null;
  let activeCategory = "scenes_3d";

  const canvas = document.getElementById("char-builder-canvas");
  const ctx = canvas.getContext("2d");

  function fillSelect(id, items, defaultId) {
    const sel = document.getElementById(id);
    sel.innerHTML = "";
    items.forEach((it) => {
      const opt = document.createElement("option");
      opt.value = it.id;
      opt.textContent = it.name;
      if (it.id === defaultId) opt.selected = true;
      sel.appendChild(opt);
    });
  }

  function loadImage(src) {
    return new Promise((resolve) => {
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = () => resolve(null);
      img.src = src;
    });
  }

  async function drawCharacter() {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const urls = [
      `/media/assets/char_2d/poses/${document.getElementById("cb-pose").value}.png`,
      `/media/assets/char_2d/outfits/${document.getElementById("cb-outfit").value}.png`,
      `/media/assets/char_2d/heads/${document.getElementById("cb-head").value}.png`,
      `/media/assets/char_2d/expressions/${document.getElementById("cb-expression").value}.png`,
      `/media/assets/char_2d/hair/${document.getElementById("cb-hair").value}.png`,
      `/media/assets/char_2d/props/${document.getElementById("cb-prop").value}.png`,
    ];
    for (const u of urls) {
      const img = await loadImage(u);
      if (img) ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    }
  }

  function renderCategoryGrid() {
    if (!manifest) return;
    const grid = document.getElementById("library-grid");
    grid.innerHTML = "";

    if (activeCategory === "audio") {
      const allAudio = [
        ...(manifest.bgm || []).filter((b) => b.id !== "none").map((b) => ({ ...b, kind: "BGM" })),
        ...(manifest.sfx || []).map((s) => ({ ...s, kind: "SFX" })),
      ];
      allAudio.forEach((item) => {
        const card = document.createElement("div");
        card.className = "asset-card";
        card.innerHTML = `
          <span class="badge completed" style="align-self:center;">${item.kind}</span>
          <span>${item.name}</span>
          ${item.available ? `<audio controls src="${item.url}" style="width:100%;height:32px;"></audio>` : `<span class="muted">Indisponível</span>`}
        `;
        grid.appendChild(card);
      });
      return;
    }

    const items = manifest[activeCategory] || [];
    items.forEach((item) => {
      const card = document.createElement("div");
      card.className = "asset-card";
      const img = document.createElement("img");
      img.src = item.url + "?t=" + Date.now();
      img.alt = item.name;
      const lbl = document.createElement("span");
      lbl.textContent = item.name;
      card.appendChild(img);
      card.appendChild(lbl);

      if (activeCategory === "scenes_3d") {
        const btn = document.createElement("button");
        btn.className = "btn btn-outline btn-sm";
        btn.textContent = "Re-render Blender 3D";
        btn.onclick = async () => {
          btn.disabled = true;
          btn.textContent = "Renderizando...";
          const r = await fetch(`/api/v1/library/render-3d/${item.id}`, { method: "POST" });
          btn.disabled = false;
          btn.textContent = "Re-render Blender 3D";
          if (r.ok) {
            img.src = item.url + "?t=" + Date.now();
            window.showToast(`Cenário ${item.id} renderizado no Blender EEVEE.`);
          } else {
            window.showToast("Erro ao renderizar no Blender.");
          }
        };
        card.appendChild(btn);
      }
      grid.appendChild(card);
    });
  }

  async function load() {
    const res = await fetch("/api/v1/library");
    manifest = await res.json();
    fillSelect("cb-head", manifest.heads, "head_cream");
    fillSelect("cb-expression", manifest.expressions, "surprised");
    fillSelect("cb-hair", manifest.hair, "dark_swoop");
    fillSelect("cb-pose", manifest.poses || [], "holding_item");
    fillSelect("cb-outfit", manifest.outfits, "office_shirt");
    fillSelect("cb-prop", manifest.props, "coffee_mug");
    await drawCharacter();
    renderCategoryGrid();
    return manifest;
  }

  ["cb-head", "cb-expression", "cb-hair", "cb-pose", "cb-outfit", "cb-prop"].forEach((id) => {
    document.getElementById(id).addEventListener("change", drawCharacter);
  });

  document.querySelectorAll("#lib-filters .filter-btn").forEach((btn) => {
    btn.onclick = () => {
      activeCategory = btn.dataset.cat;
      document.querySelectorAll("#lib-filters .filter-btn").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      renderCategoryGrid();
    };
  });

  document.getElementById("btn-copy-char").onclick = () => {
    const preset = {
      char_head: document.getElementById("cb-head").value,
      char_expression: document.getElementById("cb-expression").value,
      char_hair: document.getElementById("cb-hair").value,
      char_pose: document.getElementById("cb-pose").value,
      char_outfit: document.getElementById("cb-outfit").value,
      char_prop: document.getElementById("cb-prop").value,
    };
    navigator.clipboard.writeText(JSON.stringify(preset, null, 2));
    window.showToast("Preset do personagem copiado!");
  };

  return { load, getManifest: () => manifest };
})();
