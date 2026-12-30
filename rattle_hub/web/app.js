(() => {
  const state = {
    onboarding: null,
    audio: [],
    jobs: [],
    meetings: [],
    selectedMeetingId: null,
    actions: [],
    stats: null,
  };

  const $ = (id) => document.getElementById(id);

  function showToast(msg) {
    const el = $("toast");
    el.textContent = msg;
    el.classList.add("show");
    clearTimeout(el._t);
    el._t = setTimeout(() => el.classList.remove("show"), 2400);
  }

  async function api(path, opts = {}) {
    const res = await fetch(path, {
      headers: { "Content-Type": "application/json" },
      ...opts,
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return res.json();
  }

  // Tabs
  const tabs = Array.from(document.querySelectorAll(".tab-btn"));
  const panels = Array.from(document.querySelectorAll(".panel"));
  tabs.forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.getAttribute("aria-controls");
      tabs.forEach((t) => t.setAttribute("aria-selected", String(t === btn)));
      panels.forEach((p) => { p.hidden = p.id !== target; });
    });
  });

  function renderOnboarding() {
    const ob = state.onboarding;
    if (!ob) return;
    const hw = ob.hardware || {};
    const cfg = ob.config || {};

    // MCP pill
    const pill = $("mcp-status-pill");
    const pillText = $("mcp-status-text");
    if (cfg.mcp_connected) {
      pill.className = "mcp-pill connected";
      pillText.textContent = `MCP đã nối · ${cfg.last_mcp_client || "AI Client"}`;
    } else {
      pill.className = "mcp-pill waiting";
      pillText.textContent = "Chờ AI Client nối MCP";
    }

    // Step 1
    $("step1-badge").textContent = hw.scanned_at ? "Đã quét" : "Chưa quét";
    $("step1-badge").className = `badge ${hw.scanned_at ? "ok" : "warn"}`;
    $("hw-details").innerHTML = [
      ["CPU", `${hw.cpu_name || "—"} (${hw.cpu_cores || "?"} luồng)`],
      ["RAM", `${hw.ram_gb || "?"} GB`],
      ["GPU", hw.gpu_name ? `${hw.gpu_name} (${hw.vram_gb} GB)` : "Không có GPU CUDA"],
      ["FFmpeg", hw.ffmpeg_available ? "Sẵn sàng" : "Thiếu"],
      ["Gợi ý", hw.recommended_model || "—"],
    ].map(([k, v]) => `<dt>${k}</dt><dd>${escapeHtml(String(v))}</dd>`).join("");

    // Step 2
    $("step2-badge").textContent = cfg.mcp_connected ? "Đã kết nối" : "Chờ tín hiệu";
    $("step2-badge").className = `badge ${cfg.mcp_connected ? "ok" : "warn"}`;
    $("mcp-snippet").textContent = JSON.stringify({
      mcpServers: {
        "transcrible-hub": {
          url: "http://127.0.0.1:8765/mcp",
        },
      },
    }, null, 2);

    // Step 3
    const unlocked = Boolean(cfg.mcp_connected);
    $("step-3").classList.toggle("locked", !unlocked);
    $("step3-badge").textContent = cfg.asr_configured ? "Đã chốt" : (unlocked ? "Sẵn sàng" : "Chờ bước 2");
    $("step3-badge").className = `badge ${cfg.asr_configured ? "ok" : (unlocked ? "accent" : "")}`;

    const select = $("asr-model-select");
    const models = hw.available_models || [];
    select.innerHTML = models.map((m) =>
      `<option value="${escapeHtml(m.id)}" ${m.id === cfg.asr_model ? "selected" : ""}>${escapeHtml(m.label)} (${escapeHtml(m.params)})</option>`
    ).join("");
    select.disabled = !unlocked;
    $("speakers-input").value = (cfg.speakers || []).join(", ");
    $("speakers-input").disabled = !unlocked;
    $("btn-save-asr").disabled = !unlocked;
  }

  function renderQueue() {
    const audioEl = $("audio-list");
    if (!state.audio.length) {
      audioEl.innerHTML = `<p class="section-desc">Chưa có file audio nào trong <code>Input/</code>.</p>`;
    } else {
      audioEl.innerHTML = state.audio.map((f) => `
        <div class="job-item">
          <div class="job-row">
            <strong>${escapeHtml(f.name)}</strong>
            <button class="btn" type="button" data-start-audio="${escapeHtml(f.name)}">Gỡ băng</button>
          </div>
          <span class="section-desc">${f.size_mb ? `${f.size_mb} MB` : ""} ${f.transcribed ? "· Đã có biên bản" : "· Mới"}</span>
        </div>
      `).join("");
      audioEl.querySelectorAll("[data-start-audio]").forEach((b) => {
        b.addEventListener("click", async () => {
          await api("/api/jobs", {
            method: "POST",
            body: JSON.stringify({ file_name: b.dataset.startAudio }),
          });
          showToast(`Đã đẩy ${b.dataset.startAudio} vào hàng đợi`);
          await refreshJobs();
        });
      });
    }

    const jobsEl = $("job-list");
    if (!state.jobs.length) {
      jobsEl.innerHTML = `<p class="section-desc">Chưa có tác vụ gỡ băng nào.</p>`;
    } else {
      jobsEl.innerHTML = state.jobs.map((j) => `
        <div class="job-item">
          <div class="job-row">
            <strong>${escapeHtml(j.file_name)}</strong>
            <span class="badge ${j.status === "done" ? "ok" : (j.status === "error" ? "danger" : "accent")}">${escapeHtml(j.status)}</span>
          </div>
          <div class="progress-track"><div class="progress-fill" style="width:${Number(j.progress) || 0}%"></div></div>
          <span class="section-desc">${escapeHtml(j.message || "")} · Model: ${escapeHtml(j.model || "—")}</span>
        </div>
      `).join("");
    }
  }

  function renderMeetings() {
    const q = ($("meeting-search").value || "").trim().toLowerCase();
    const list = state.meetings.filter((m) => {
      if (!q) return true;
      const hay = `${m.title} ${m.date} ${(m.participants || []).join(" ")} ${(m.tags || []).join(" ")} ${m.summary || ""}`.toLowerCase();
      return hay.includes(q);
    });
    const el = $("meeting-list");
    if (!list.length) {
      el.innerHTML = `<div class="card"><p class="section-desc">Không tìm thấy cuộc họp phù hợp.</p></div>`;
      return;
    }
    el.innerHTML = list.map((m) => `
      <button type="button" class="meeting-btn ${m.id === state.selectedMeetingId ? "active" : ""}" data-mid="${escapeHtml(m.id)}">
        <div class="meeting-meta">
          <span>${escapeHtml(m.date || "")}</span>
          <span>·</span>
          <span>${escapeHtml((m.participants || []).join(", "))}</span>
          <span class="badge ${m.analysis_status === "analyzed" ? "ok" : "warn"}">${m.analysis_status === "analyzed" ? "Đã phân tích MCP" : "Chưa phân tích"}</span>
        </div>
        <strong>${escapeHtml(m.title)}</strong>
      </button>
    `).join("");

    el.querySelectorAll("[data-mid]").forEach((btn) => {
      btn.addEventListener("click", () => selectMeeting(btn.dataset.mid));
    });
  }

  async function selectMeeting(id) {
    state.selectedMeetingId = id;
    renderMeetings();
    const detail = await api(`/api/meetings/${encodeURIComponent(id)}`);
    const box = $("meeting-detail");

    const aiHtml = detail.analysis_status === "analyzed"
      ? `<div class="ai-block">
          <p class="ai-block-label">Phân tích ghi ngược qua MCP</p>
          <p style="margin:0 0 10px">${escapeHtml(detail.summary || "")}</p>
          ${(detail.decisions || []).length ? `<strong>Quyết định:</strong><ul>${detail.decisions.map((d) => `<li>${escapeHtml(d)}</li>`).join("")}</ul>` : ""}
          ${(detail.risks || []).length ? `<strong>Vướng mắc / Rủi ro:</strong><ul>${detail.risks.map((r) => `<li>${escapeHtml(r)}</li>`).join("")}</ul>` : ""}
        </div>`
      : `<div class="ai-block"><p class="ai-block-label">Chưa có phân tích AI</p><p style="margin:0">Hãy yêu cầu AI Client gọi <code>get_meeting_transcript</code> rồi <code>save_meeting_analysis</code> qua MCP.</p></div>`;

    const turns = (detail.transcript_text || "").split(/\n\s*\n/).filter(Boolean);
    const firstSpeaker = (turns[0] || "").split(":")[0];
    const transcriptHtml = turns.map((t) => {
      const idx = t.indexOf(":");
      if (idx === -1) return `<p class="turn">${formatUnclear(t)}</p>`;
      const spk = t.slice(0, idx).trim();
      const body = t.slice(idx + 1).trim();
      const cls = spk === firstSpeaker ? "a" : "b";
      return `<div class="turn"><span class="turn-speaker ${cls}">${escapeHtml(spk)}</span><div>${formatUnclear(body)}</div></div>`;
    }).join("");

    box.innerHTML = `
      <h3 style="margin-top:0">${escapeHtml(detail.title)}</h3>
      <p class="section-desc" style="margin-bottom:14px">${escapeHtml(detail.date || "")} · Nguồn gốc: <code>${escapeHtml(detail.transcript_file || "")}</code></p>
      ${aiHtml}
      <h4>Biên bản gốc (.txt)</h4>
      <div class="transcript-box">${transcriptHtml || "<p class='section-desc'>Chưa có nội dung biên bản.</p>"}</div>
    `;
  }

  function renderActions() {
    const ownerSel = $("filter-owner");
    const currentOwner = ownerSel.value;
    const owners = [...new Set(state.actions.map((a) => a.owner).filter(Boolean))];
    ownerSel.innerHTML = `<option value="">Tất cả người phụ trách</option>` +
      owners.map((o) => `<option value="${escapeHtml(o)}" ${o === currentOwner ? "selected" : ""}>${escapeHtml(o)}</option>`).join("");

    const statusFilter = $("filter-status").value;
    const filtered = state.actions.filter((a) =>
      (!currentOwner || a.owner === currentOwner) &&
      (!statusFilter || a.status === statusFilter)
    );

    const listEl = $("action-list");
    if (!filtered.length) {
      listEl.innerHTML = `<p class="section-desc">Không có Action Item nào khớp bộ lọc.</p>`;
    } else {
      listEl.innerHTML = filtered.map((a) => `
        <div class="action-card">
          <div style="flex:1;min-width:200px">
            <strong>${escapeHtml(a.title)}</strong>
            <div class="section-desc">Phụ trách: <strong>${escapeHtml(a.owner)}</strong> · Hạn: ${escapeHtml(a.due_date || "—")}</div>
          </div>
          <select class="select" data-action-id="${escapeHtml(a.id)}" aria-label="Trạng thái cho ${escapeHtml(a.title)}">
            ${["todo", "in_progress", "blocked", "done"].map((st) =>
              `<option value="${st}" ${a.status === st ? "selected" : ""}>${st}</option>`
            ).join("")}
          </select>
        </div>
      `).join("");

      listEl.querySelectorAll("[data-action-id]").forEach((sel) => {
        sel.addEventListener("change", async () => {
          try {
            await api(`/api/actions/${encodeURIComponent(sel.dataset.actionId)}`, {
              method: "PATCH",
              body: JSON.stringify({ status: sel.value }),
            });
            showToast("Đã cập nhật trạng thái");
            await refreshActionsAndStats();
          } catch {
            showToast("Chuyển trạng thái không hợp lệ theo FSM");
            await refreshActionsAndStats();
          }
        });
      });
    }

    // Stats bars
    const statsEl = $("stats-view");
    const total = state.actions.length || 1;
    const counts = { done: 0, in_progress: 0, blocked: 0, todo: 0 };
    state.actions.forEach((a) => { if (counts[a.status] !== undefined) counts[a.status]++; });
    statsEl.innerHTML = [
      ["Hoàn tất", counts.done, "var(--ok)"],
      ["Đang làm", counts.in_progress, "var(--accent)"],
      ["Đang vướng", counts.blocked, "var(--danger)"],
      ["Chưa làm", counts.todo, "var(--text-muted)"],
    ].map(([label, n, color]) => `
      <div class="stat-bar-row">
        <span>${label}</span>
        <div class="progress-track"><div class="progress-fill" style="width:${Math.round((n / total) * 100)}%;background:${color}"></div></div>
        <strong style="text-align:right">${n}/${state.actions.length}</strong>
      </div>
    `).join("");
  }

  function escapeHtml(s) {
    return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }

  function formatUnclear(s) {
    return escapeHtml(s).replace(/\[không nghe rõ\]/g, `<span class="unclear-mark">[không nghe rõ]</span>`);
  }

  async function refreshJobs() {
    const [audio, jobs] = await Promise.all([api("/api/audio"), api("/api/jobs")]);
    state.audio = audio;
    state.jobs = jobs;
    renderQueue();
  }

  async function refreshActionsAndStats() {
    state.actions = await api("/api/actions");
    renderActions();
  }

  async function boot() {
    try {
      const [ob, meetings] = await Promise.all([api("/api/onboarding"), api("/api/meetings")]);
      state.onboarding = ob;
      state.meetings = meetings;
      renderOnboarding();
      renderMeetings();
      if (meetings.length) selectMeeting(meetings[0].id);
      await Promise.all([refreshJobs(), refreshActionsAndStats()]);
    } catch (e) {
      showToast(`Không kết nối được server: ${e.message}`);
    }
  }

  $("btn-copy-mcp").addEventListener("click", async () => {
    await navigator.clipboard.writeText($("mcp-snippet").textContent);
    showToast("Đã sao chép cấu hình MCP");
  });

  $("btn-rescan").addEventListener("click", async () => {
    await api("/api/hardware/scan", { method: "POST" });
    state.onboarding = await api("/api/onboarding");
    renderOnboarding();
    showToast("Đã quét lại phần cứng");
  });

  $("asr-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const speakers = $("speakers-input").value.split(",").map((s) => s.trim()).filter(Boolean);
    await api("/api/config/asr", {
      method: "POST",
      body: JSON.stringify({ asr_model: $("asr-model-select").value, speakers }),
    });
    state.onboarding = await api("/api/onboarding");
    renderOnboarding();
    showToast("Đã lưu cấu hình model ASR");
  });

  $("btn-refresh-jobs").addEventListener("click", refreshJobs);
  $("meeting-search").addEventListener("input", renderMeetings);
  $("filter-owner").addEventListener("change", renderActions);
  $("filter-status").addEventListener("change", renderActions);

  boot();
})();
