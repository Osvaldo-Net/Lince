// ══════════════════════════════════════════
// FILTRO CONFIANZA
// ══════════════════════════════════════════
let filtroConfianza    = "";
let filtroConfianzaKey = "filterAll";

// ══════════════════════════════════════════
// EDICIÓN DE NOMBRE — pausa el refresco automático
// Mientras el usuario edita un nombre en la tabla, un escaneo en
// segundo plano no debe reconstruir la tabla (perdería el input abierto).
// Se guarda el último dato recibido y se aplica apenas termine de editar.
// ══════════════════════════════════════════
let _editandoNombre = false;
let _tablaPendiente = null;

function actualizarLabelFiltro() {
  const label = document.getElementById("trustLabel");
  if (!label) return;
  label.textContent = t(filtroConfianzaKey);
  label.setAttribute("data-i18n", filtroConfianzaKey);
}

// ── Editar nombre en tabla principal ──────────────────────────────────────
const htmlLapiz = `<i data-lucide="pencil" class="w-3.5 h-3.5"></i>`;
const CLASE_LAPIZ = "text-slate-300 hover:text-slate-600 dark:text-slate-600 dark:hover:text-slate-300 transition";

function editarNombre(mac) {
  const fila  = document.querySelector(`tr[data-mac="${esc(mac.toLowerCase())}"]`);
  const celda = fila?.querySelector("td:nth-child(3)");
  if (!celda) return;
  const actual = celda.querySelector("span")?.innerText.trim() || "";
  const sid    = mac.replace(/:/g, "");

  _editandoNombre = true;

  const wrapper = document.createElement("div");
  wrapper.className = "flex items-center gap-2";

  const inp = document.createElement("input");
  inp.id = `inp-${sid}`;
  inp.className = "pn-input";
  inp.style.cssText = "width:150px;height:32px;font-size:13px";
  inp.value = (actual === "?" ? "" : actual);
  inp.placeholder = t("noName");
  inp.maxLength = 64;

  const btn = document.createElement("button");
  btn.id = `btn-${sid}`;
  btn.className = "pn-btn";
  btn.style.cssText = "height:32px;padding:0 12px;font-size:13px";
  btn.textContent = t("guardar");

  wrapper.appendChild(inp);
  wrapper.appendChild(btn);
  celda.replaceChildren(wrapper);
  inp.focus();
  inp.select();

  const volverANombre = texto => {
    const w = document.createElement("div");
    w.className = "flex items-center gap-2";
    const span = document.createElement("span");
    span.className = "text-solid font-medium";
    span.textContent = texto;
    const editBtn = document.createElement("button");
    editBtn.onclick = () => editarNombre(mac);
    editBtn.className = CLASE_LAPIZ;
    editBtn.setAttribute("aria-label", "Editar nombre");
    editBtn.innerHTML = htmlLapiz;
    w.appendChild(span);
    w.appendChild(editBtn);
    celda.replaceChildren(w);
    if (typeof lucide !== "undefined") lucide.createIcons();
  };

  let _saved = false;
  const guardar = async () => {
    if (_saved) return;
    _saved = true;
    const nombre = inp.value.trim().slice(0, 64) || t("noName");

    volverANombre(nombre);

    if (fila) fila.dataset.nombre = nombre.toLowerCase();
    const li = $("lista-macs")?.querySelector(`li[data-mac="${esc(mac.toLowerCase())}"]`);
    const sp = li?.querySelector(".nombre-confiable");
    if (sp) sp.textContent = nombre;

    _editandoNombre = false;
    _aplicarTablaPendienteSiHay();

    try {
      const d = await postJSON("/api/nombrar", { mac, nombre });
      mostrarNotificacion(
        d.success ? `✓ ${t("nombre_guardado")}` : `✕ ${t("error_guardar_nombre")}`,
        d.success ? "success" : "error"
      );
    } catch {
      mostrarNotificacion(`✕ ${t("error_guardar_nombre")}`, "error");
    }
  };

  btn.onclick = guardar;
  inp.addEventListener("keydown", e => {
    if (e.key === "Enter")  { e.preventDefault(); inp.removeEventListener("blur", guardar); guardar(); }
    if (e.key === "Escape") {
      _saved = true;
      _editandoNombre = false;
      volverANombre(actual || "?");
      _aplicarTablaPendienteSiHay();
    }
  });
  inp.addEventListener("blur", guardar);
}

// ── Escaneo manual (lanza nmap en el servidor) ───────────────────────────
async function escanearAhora() {
  mostrarNotificacion(`<span class="flex items-center gap-1.5"><i data-lucide="loader-2" class="w-3.5 h-3.5 animate-spin"></i> ${t("scanning")}</span>`);
  try {
    const data = await postJSON("/api/scan", {});
    if (!Array.isArray(data)) throw new Error();
    actualizarTabla(data);
    mostrarNotificacion(`✓ ${t("scanDone")}`, "success");
  } catch {
    mostrarNotificacion(`✕ ${t("scanError")}`, "error");
  }
}

// ── Tabla: las filas solo se definen aquí ────────────────────────────────
function crearFila(d) {
  const tr = document.createElement("tr");
  tr.className = "dev-row dispositivo-row transition-colors";
  tr.dataset.nombre    = (d.nombre || "").toLowerCase();
  tr.dataset.mac       = d.mac.toLowerCase();
  tr.dataset.confianza = d.confiable ? "confiable" : "no-confiable";
  tr.dataset.fabricante = d.fabricante || "";

  const badgeConf = d.confiable
    ? `<span class="badge badge-green"><span data-i18n="trusted">${txt("trusted", "Confiable")}</span></span>`
    : `<span class="badge badge-red"><span data-i18n="untrusted">${txt("untrusted", "No confiable")}</span></span>`;

  const btnAccion = d.confiable
    ? `<button onclick="marcarConfiable('${esc(d.mac)}',false,this)" class="btn-action btn-untrust"><i data-lucide="shield-off"></i> <span data-i18n="untrust_btn">${txt("untrust_btn", "Quitar")}</span></button>`
    : `<button onclick="marcarConfiable('${esc(d.mac)}',true,this)"  class="btn-action btn-trust"><i data-lucide="shield-check"></i> <span data-i18n="trust_btn">${txt("trust_btn", "Confiar")}</span></button>`;

  tr.innerHTML = `
    <td class="px-5 tabular-nums font-medium text-solid"><div class="flex items-center gap-3">${botonIcono(d)}<span>${esc(d.ip)}</span></div></td>
    <td class="px-5 tabular-nums text-slate-400 dark:text-slate-500" style="font-size:13px">${esc(d.mac)}</td>
    <td class="px-5">
      <div class="flex items-center gap-2">
        <span class="font-medium text-solid">${esc(d.nombre || "?")}</span>
        <button onclick="editarNombre('${esc(d.mac)}')" aria-label="Editar nombre" class="${CLASE_LAPIZ}">
          ${htmlLapiz}
        </button>
      </div>
    </td>
    <td class="px-5 text-slate-500 dark:text-slate-400" style="font-size:13px">${esc(d.fabricante || "?")}</td>
    <td class="px-5">${badgeConf}</td>
    <td class="px-5">${btnAccion}</td>
    <td class="px-5">
      <button onclick="verPuertos('${esc(d.ip)}')" class="btn-action btn-neutral">
        <i data-lucide="scan-search"></i> <span data-i18n="view_ports">${txt("view_ports", "Puertos")}</span>
      </button>
    </td>`;
  return tr;
}

function actualizarTabla(devs) {
  // Si el usuario está editando un nombre, no reconstruir la tabla ahora
  // (perdería el <input> abierto). Se guarda para aplicarlo al terminar.
  if (_editandoNombre) { _tablaPendiente = devs; return; }
  const tbody = $("tabla-dispositivos");
  if (!tbody) return;
  const frag = document.createDocumentFragment();
  devs.forEach(d => frag.appendChild(crearFila(d)));
  tbody.replaceChildren(frag);
  if (typeof lucide !== "undefined") lucide.createIcons();
  aplicarFiltros();
}

function _aplicarTablaPendienteSiHay() {
  if (_tablaPendiente) {
    const data = _tablaPendiente;
    _tablaPendiente = null;
    actualizarTabla(data);
  }
}

// ── Filtro confianza ──────────────────────────────────────────────────────
function setTrustFilter(valor) {
  const map = {
    all:       { valor: "",             key: "filterAll",       dot: "bg-slate-400" },
    trusted:   { valor: "confiable",    key: "filterTrusted",   dot: "bg-brand-400" },
    untrusted: { valor: "no-confiable", key: "filterUntrusted", dot: "bg-slate-300" }
  };
  const conf = map[valor];
  if (!conf) return;
  filtroConfianza    = conf.valor;
  filtroConfianzaKey = conf.key;
  const dot = $("trust-dot");
  if (dot) dot.className = `inline-block w-2 h-2 rounded-full ${conf.dot} flex-shrink-0`;
  aplicarFiltros();
  actualizarLabelFiltro();
  $("trustMenu")?.classList.add("hidden");
}

// ── Filtros texto ─────────────────────────────────────────────────────────
const aplicarFiltros = () => {
  const nombre = $("filtro-nombre")?.value.toLowerCase() || "";
  const mac    = $("filtro-mac")?.value.toLowerCase()    || "";
  document.querySelectorAll(".dispositivo-row").forEach(fila => {
    const ok = fila.dataset.nombre.includes(nombre)
      && fila.dataset.mac.includes(mac)
      && (!filtroConfianza || fila.dataset.confianza === filtroConfianza);
    fila.style.display = ok ? "" : "none";
  });
};

document.addEventListener("DOMContentLoaded", () => {
  // Primer pintado con los datos que trae la página.
  const inicial = $("dispositivos-datos");
  if (inicial) actualizarTabla(JSON.parse(inicial.textContent));
  $("trustBtn")?.addEventListener("click", () => $("trustMenu")?.classList.toggle("hidden"));
  $("filtro-nombre")?.addEventListener("input", aplicarFiltros);
  $("filtro-mac")?.addEventListener("input",    aplicarFiltros);

  // ── Escaneo automático (solo donde está la tabla) ─────────────────────────
  if ($("tabla-dispositivos")) (async () => {
    let intervalo = 120000;
    try {
      const cfg = await fetch("/api/configuracion").then(r => r.json());
      intervalo = (parseInt(cfg.intervalo_monitoreo) || 120) * 1000;
    } catch {}
    // Refresco silencioso del último resultado; no renueva la sesión.
    setInterval(async () => {
      try {
        const res = await fetch("/api/scan", { headers: { "X-Lince-Auto": "1" } });
        if (res.status === 401) { window.location.href = "/login?timeout=1"; return; }
        const data = await res.json();
        if (Array.isArray(data)) actualizarTabla(data);
      } catch {}
    }, intervalo);
  })();

  if (typeof lucide !== "undefined") lucide.createIcons();
});
