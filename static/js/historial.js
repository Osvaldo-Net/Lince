// ── Historial ──────────────────────────────────────────────────────────────────
let _histEvento = "", _histAutoTimer = null;

function setHistEvento(valor, labelKey, dotClass) {
  _histEvento = valor;
  const dot = document.getElementById("hist-evento-dot");
  const lbl = document.getElementById("histEventoLabel");
  if (dot) dot.className = `inline-block w-2 h-2 rounded-full ${dotClass} flex-shrink-0`;
  if (lbl) { lbl.setAttribute("data-i18n", labelKey); lbl.textContent = t(labelKey); }
  document.getElementById("histEventoMenu")?.classList.add("hidden");
  cargarHistorial();
}

function actualizarLabelHistorial() {
  const lbl = document.getElementById("histEventoLabel");
  if (lbl) { const k = lbl.getAttribute("data-i18n"); if (k) lbl.textContent = t(k); }
}

function toggleAutoRefresh(on) {
  on ? iniciarAutoRefreshHistorial() : detenerAutoRefreshHistorial();
}

function iniciarAutoRefreshHistorial() {
  detenerAutoRefreshHistorial();
  if (!document.getElementById("hist-auto")?.checked) return;
  _histAutoTimer = setInterval(() => cargarHistorial(true), 30000);
}

function detenerAutoRefreshHistorial() {
  if (_histAutoTimer) { clearInterval(_histAutoTimer); _histAutoTimer = null; }
}

async function cargarHistorial(auto = false) {
  const mac  = document.getElementById("hist-mac")?.value.trim() || "";
  const cont = document.getElementById("historial-cards");
  const info = document.getElementById("hist-info");
  if (!cont) return;

  if (!cont.querySelector(".hist-card")) {
    cont.innerHTML = `<div class="text-center text-slate-400 py-8 flex items-center justify-center gap-2" style="font-size:13px">
      <i data-lucide="loader-2" class="w-4 h-4 animate-spin"></i><span>${t("historyLoading")}</span>
    </div>`;
    if (typeof lucide !== "undefined") lucide.createIcons();
  }

  let url = "/api/historial?limit=150";
  if (mac) url += `&mac=${encodeURIComponent(mac)}`;
  if (_histEvento) url += `&evento=${encodeURIComponent(_histEvento)}`;

  try {
    const data = await fetch(url, auto === true ? { headers: { "X-Lince-Auto": "1" } } : {}).then(r => r.json());
    if (!Array.isArray(data) || data.length === 0) {
      cont.innerHTML = `<div class="text-center text-slate-400 py-10 flex flex-col items-center gap-3" style="font-size:13px">
        <i data-lucide="inbox" class="w-6 h-6 opacity-30"></i><span>${t("historyNoData")}</span>
      </div>`;
      if (typeof lucide !== "undefined") lucide.createIcons();
      if (info) info.textContent = "";
      return;
    }

    cont.innerHTML = data.map(r => {
      const esConn   = r.evento === "conectado";
      const iconBg   = esConn ? "bg-brand-50 text-brand-500 dark:bg-brand-500/10 dark:text-brand-400" : "bg-slate-100 dark:bg-slate-800 text-slate-400";
      const evLabel  = `<span class="font-semibold ${esConn ? "text-brand-600 dark:text-brand-400" : "text-slate-500 dark:text-slate-400"}" style="font-size:14px">${t(esConn ? "historyConnected" : "historyDisconnected")}</span>`;
      const chip     = r.confiable
        ? `<span class="badge badge-green" style="font-size:12px">${t("historyTrusted")}</span>`
        : `<span class="badge badge-red" style="font-size:12px">${t("historyUntrusted")}</span>`;
      const fechaParts = r.fecha ? esc(r.fecha).split(" ") : ["?", ""];

      return `<div class="hist-card flex items-center gap-3">
        <div class="flex-shrink-0 w-9 h-9 rounded-[10px] flex items-center justify-center ${iconBg}">
          <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            ${esConn
              ? '<path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M1.42 9a16 16 0 0 1 21.16 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><line x1="12" y1="20" x2="12.01" y2="20"/>'
              : '<line x1="1" y1="1" x2="23" y2="23"/><path d="M16.72 11.06A10.94 10.94 0 0 1 19 12.55"/><path d="M5 12.55a10.94 10.94 0 0 1 5.17-2.39"/><path d="M10.71 5.05A16 16 0 0 1 22.56 9"/><path d="M1.42 9a15.91 15.91 0 0 1 4.7-2.88"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><line x1="12" y1="20" x2="12.01" y2="20"/>'}
          </svg>
        </div>
        <div class="flex-1 min-w-0">
          <div class="flex items-center gap-2 flex-wrap">${evLabel} ${chip}</div>
          <div class="flex flex-wrap gap-x-2.5 text-slate-400 dark:text-slate-500 mt-1" style="font-size:12px">
            <span class="tabular-nums">${esc(r.mac)}</span><span class="tabular-nums">${esc(r.ip)}</span>
            ${r.nombre     ? `<span class="text-solid font-medium">${esc(r.nombre)}</span>` : ""}
            ${r.fabricante ? `<span>${esc(r.fabricante)}</span>` : ""}
          </div>
        </div>
        <div class="text-right flex-shrink-0" style="font-size:12px">
          <p class="text-slate-400">${fechaParts[0]}</p>
          <p class="font-medium text-slate-500 dark:text-slate-400">${fechaParts[1] || ""}</p>
        </div>
      </div>`;
    }).join("");
    if (info) info.textContent = `${data.length} ${t("historyCount")}`;
  } catch {
    cont.innerHTML = `<div class="text-center text-rose-500 py-8" style="font-size:13px">${t("historyError")}</div>`;
  }
}

async function limpiarHistorial() {
  if (!confirm(t("historyClear") + "?")) return;
  const r = await postJSON("/api/historial/limpiar", {}).catch(() => null);
  if (r?.success) cargarHistorial();
}

let _histDebounce = null;
document.getElementById("hist-mac")?.addEventListener("input", () => {
  clearTimeout(_histDebounce);
  _histDebounce = setTimeout(() => { cargarHistorial(); }, 400);
});

// Se espera a i18n (que emite "langchange" al cargar) para no pintar las claves sin traducir.
document.addEventListener("langchange", () => {
  if (!document.getElementById("historial-cards")) return;
  cargarHistorial();
  iniciarAutoRefreshHistorial();
});
