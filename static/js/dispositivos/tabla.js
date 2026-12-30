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
  tr.dataset.ip        = d.ip;
  tr.dataset.visto     = d.visto_desde || "";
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
    <td class="px-5 celda-visto text-slate-500 dark:text-slate-400" style="font-size:13px"></td>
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
  pintarFechas();
  ordenarTabla();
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

// ── Tiempo desde la primera detección ─────────────────────────────────────
function pintarFechas() {
  const locale = { en: "en-US", fr: "fr-FR" }[localStorage.getItem("lang")] || "es-CO";
  const unidad = (n, unit) => new Intl.NumberFormat(locale, { style: "unit", unit, unitDisplay: "long" }).format(n);
  document.querySelectorAll(".dispositivo-row").forEach(fila => {
    const celda = fila.querySelector(".celda-visto");
    const segundos = Number(fila.dataset.visto);
    if (!celda) return;
    if (!segundos) { celda.textContent = "—"; return; }
    const minutos = Math.max(0, Math.floor((Date.now() / 1000 - segundos) / 60));
    const partes = [[Math.floor(minutos / 1440), "day"], [Math.floor(minutos / 60) % 24, "hour"], [minutos % 60, "minute"]]
      .filter(([n]) => n > 0)
      .map(([n, u]) => unidad(n, u));
    celda.textContent = partes.length ? t("agoTime").replace("{{t}}", partes.join(" ")) : t("justNow");
    celda.title = new Date(segundos * 1000).toLocaleString(locale);
  });
}
setInterval(pintarFechas, 30000);

// ── Ordenar por columna ───────────────────────────────────────────────────
function leerOrden() {
  try {
    const o = JSON.parse(localStorage.getItem("ordenTabla"));
    if (o?.col) return o;
  } catch {}
  return { col: "ip", sentido: 1 };
}
let _orden = leerOrden();

// Las IP se comparan número a número: .9 va antes que .10.
const claveIp = ip => ip.split(".").map(n => n.padStart(3, "0")).join(".");
const VALOR_COLUMNA = {
  ip:         f => claveIp(f.dataset.ip),
  mac:        f => f.dataset.mac,
  nombre:     f => f.dataset.nombre,
  fabricante: f => f.dataset.fabricante.toLowerCase(),
  confianza:  f => f.dataset.confianza,
  visto:      f => f.dataset.visto.padStart(12, "0"),
};

function ordenarTabla() {
  const tbody = $("tabla-dispositivos");
  if (!tbody || _editandoNombre) return;
  const valor = VALOR_COLUMNA[_orden.col] || VALOR_COLUMNA.ip;
  const comparar = (a, b) => a.localeCompare(b, undefined, { sensitivity: "base" });
  [...tbody.rows]
    .sort((a, b) => {
      const x = valor(a), y = valor(b);
      // Los que no tienen el dato van al final en cualquier sentido.
      if (!x !== !y) return x ? -1 : 1;
      return comparar(x, y) * _orden.sentido || comparar(claveIp(a.dataset.ip), claveIp(b.dataset.ip));
    })
    .forEach(fila => tbody.appendChild(fila));
  document.querySelectorAll("th[data-orden]").forEach(th => {
    if (th.dataset.orden === _orden.col) th.setAttribute("aria-sort", _orden.sentido > 0 ? "ascending" : "descending");
    else th.removeAttribute("aria-sort");
  });
}

function ordenarPor(col) {
  // En "visto desde" el primer clic enseña lo más reciente.
  const inicial = col === "visto" ? -1 : 1;
  _orden = { col, sentido: _orden.col === col ? -_orden.sentido : inicial };
  try { localStorage.setItem("ordenTabla", JSON.stringify(_orden)); } catch {}
  ordenarTabla();
}

// ── Buscador: nombre, IP o MAC ────────────────────────────────────────────
const aplicarFiltros = () => {
  const texto = $("filtro-texto")?.value.trim().toLowerCase() || "";
  document.querySelectorAll(".dispositivo-row").forEach(fila => {
    const coincide = [fila.dataset.nombre, fila.dataset.ip, fila.dataset.mac].some(v => v.includes(texto));
    const ok = coincide && (!filtroConfianza || fila.dataset.confianza === filtroConfianza);
    fila.style.display = ok ? "" : "none";
  });
};

// El buscador vive en el lateral; en el móvil se muestra sobre la tabla.
// Desde otras páginas, Enter lleva a Inicio con la búsqueda puesta.
function prepararBuscador() {
  const input = $("filtro-texto");
  if (!input) return;
  const hayTabla = !!$("tabla-dispositivos");
  if (hayTabla) {
    const movil = matchMedia("(max-width: 639px)");
    const colocar = () => $(movil.matches ? "buscador-movil" : "buscador-lateral").appendChild(input.parentElement);
    movil.addEventListener("change", colocar);
    colocar();
    input.value = new URLSearchParams(location.search).get("q") || "";
    input.addEventListener("input", aplicarFiltros);
    aplicarFiltros();
  } else {
    input.addEventListener("keydown", e => {
      if (e.key === "Enter") location.href = "/?q=" + encodeURIComponent(input.value.trim());
    });
  }
}

document.addEventListener("DOMContentLoaded", () => {
  // Primer pintado con los datos que trae la página.
  const inicial = $("dispositivos-datos");
  if (inicial) actualizarTabla(JSON.parse(inicial.textContent));
  $("trustBtn")?.addEventListener("click", () => $("trustMenu")?.classList.toggle("hidden"));
  document.querySelectorAll("th[data-orden]").forEach(th => th.addEventListener("click", () => ordenarPor(th.dataset.orden)));
  document.addEventListener("langchange", pintarFechas);
  prepararBuscador();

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
