// ══════════════════════════════════════════
// PLANTILLA: fila de MAC confiable (usada al confiar en un dispositivo)
// Debe coincidir con el <li> de partials/_panel_confiables.html
// ══════════════════════════════════════════
const CLASE_LI_CONFIABLE = "flex items-center gap-3 px-3.5 py-3 rounded-[10px] border border-slate-200/80 dark:border-slate-800/60 hover:bg-slate-50 dark:hover:bg-dark3/40 transition group";

function htmlLiConfiable(mac) {
  return `
    <span class="w-2 h-2 rounded-full bg-brand-400 flex-shrink-0"></span>
    <div class="flex-1 min-w-0">
      <div class="flex items-center gap-1.5">
        <p class="nombre-confiable font-medium text-solid truncate" style="font-size:14px">${t("noName")}</p>
        <button onclick="editarNombreConfiable('${esc(mac)}')" aria-label="Editar nombre" class="opacity-0 group-hover:opacity-100 focus:opacity-100 text-slate-300 hover:text-slate-600 dark:hover:text-slate-300 transition flex-shrink-0">
          <i data-lucide="pencil" class="w-3.5 h-3.5"></i>
        </button>
      </div>
      <p class="tabular-nums text-slate-400 mt-0.5" style="font-size:12px">${esc(mac)}</p>
    </div>
    <button onclick="eliminarMAC('${esc(mac)}')" aria-label="Eliminar" class="text-slate-300 hover:text-rose-500 transition p-1 flex-shrink-0">
      <i data-lucide="trash-2" class="w-4 h-4"></i>
    </button>`;
}

// ── Confiar / quitar confianza (única definición) ────────────────────────
const itemConfiable = mac =>
  $("lista-macs")?.querySelector(`li[data-mac="${esc(mac.toLowerCase())}"]`);

function agregarALista(mac) {
  const lista = $("lista-macs");
  if (!lista || itemConfiable(mac)) return;
  const li = document.createElement("li");
  li.dataset.mac = mac.toLowerCase();
  li.className = CLASE_LI_CONFIABLE;
  li.innerHTML = htmlLiConfiable(mac);
  const nombre = document.querySelector(`tr[data-mac="${esc(mac.toLowerCase())}"]`)?.dataset.nombre
    ? document.querySelector(`tr[data-mac="${esc(mac.toLowerCase())}"] td:nth-child(3) span`)?.textContent
    : "";
  if (nombre) li.querySelector(".nombre-confiable").textContent = nombre;
  lista.appendChild(li);
  if (typeof lucide !== "undefined") lucide.createIcons();
}

async function refrescarTabla() {
  const devs = await fetch("/api/scan").then(r => r.json());
  if (Array.isArray(devs)) actualizarTabla(devs);
}

async function marcarConfiable(mac, confiable) {
  try {
    const data = await postJSON(confiable ? "/api/agregar" : "/api/eliminar", { mac });
    if (!data.success) {
      mostrarNotificacion(`✕ ${esc(data.message || t("error"))}`, "error");
      return false;
    }
    if (confiable) agregarALista(mac); else itemConfiable(mac)?.remove();
    mostrarNotificacion(`✓ ${t(confiable ? "success" : "eliminado")}`, "success");
    await refrescarTabla();
    return true;
  } catch {
    mostrarNotificacion(`✕ ${t("connectionError")}`, "error");
    return false;
  }
}

window.eliminarMAC = mac => marcarConfiable(mac, false);

// ── Editar nombre en panel confiables ───────────────────────────────────────────
function editarNombreConfiable(mac) {
  const li = document.querySelector(`#lista-macs li[data-mac="${esc(mac.toLowerCase())}"]`);
  if (!li) return;
  const sp = li.querySelector(".nombre-confiable");
  if (!sp) return;
  const actual = sp.textContent.trim();
  const sid    = mac.replace(/:/g, "");

  const inp = document.createElement("input");
  inp.id = `inp-c-${sid}`;
  inp.className = "pn-input flex-1 min-w-0";
  inp.style.cssText = "height:30px;font-size:13px";
  inp.placeholder = t("noName");
  inp.value = (actual === t("noName") || actual === "Sin nombre" || actual === "No name") ? "" : actual;
  inp.maxLength = 64;

  sp.replaceWith(inp);
  inp.focus();
  inp.select();

  let _saved = false;

  const restoreSpan = nombre => {
    const p = document.createElement("p");
    p.className = "nombre-confiable font-medium text-solid truncate";
    p.style.fontSize = "14px";
    p.textContent = nombre;
    inp.replaceWith(p);
  };

  const guardar = async () => {
    if (_saved) return;
    _saved = true;
    const nombre = inp.value.trim().slice(0, 64) || t("noName");
    restoreSpan(nombre);
    try {
      const d = await postJSON("/api/nombrar", { mac, nombre });
      if (d.success) {
        const tr = document.querySelector(`tr[data-mac="${esc(mac.toLowerCase())}"]`);
        if (tr) {
          tr.dataset.nombre = nombre.toLowerCase();
          const sp2 = tr.querySelector("td:nth-child(3) span");
          if (sp2) sp2.textContent = nombre;
        }
        mostrarNotificacion(`✓ ${t("nombre_guardado")}`, "success");
      } else {
        mostrarNotificacion(`✕ ${t("error_guardar_nombre")}`, "error");
      }
    } catch { mostrarNotificacion(`✕ ${t("error_guardar_nombre")}`, "error"); }
  };

  const cancelar = () => { if (_saved) return; _saved = true; restoreSpan(actual); };

  inp.addEventListener("blur", guardar);
  inp.addEventListener("keydown", e => {
    if (e.key === "Enter")  { e.preventDefault(); inp.removeEventListener("blur", guardar); guardar(); }
    if (e.key === "Escape") { e.preventDefault(); inp.removeEventListener("blur", guardar); cancelar(); }
  });
}

document.addEventListener("DOMContentLoaded", () => {
  // ── Agregar MAC ───────────────────────────────────────────────────────────
  $("form-agregar")?.addEventListener("submit", async e => {
    e.preventDefault();
    const mac = $("input-mac").value.trim();
    if (!mac) return;
    mostrarNotificacion(`<span class="flex items-center gap-1.5"><i data-lucide="loader-2" class="w-3.5 h-3.5 animate-spin"></i> ${t("adding")}</span>`);
    if (await marcarConfiable(mac, true)) $("input-mac").value = "";
  });
});
