// ── Iconos de dispositivos: por tipo (lucide) o por marca (Simple Icons) ─────
const TIPOS = {
  router: ["router", "iconRouter", "Router"],
  firewall: ["brick-wall", "iconFirewall", "Firewall"],
  switch: ["network", "iconSwitch", "Switch"],
  wifi: ["wifi", "iconAp", "Punto de acceso"],
  impresora: ["printer", "iconPrinter", "Impresora"],
  servidor: ["server", "iconServer", "Servidor"],
  nas: ["hard-drive", "iconNas", "NAS"],
  pc: ["monitor", "iconPc", "Computador"],
  portatil: ["laptop", "iconLaptop", "Portátil"],
  movil: ["smartphone", "iconPhone", "Teléfono"],
  tablet: ["tablet", "iconTablet", "Tablet"],
  tv: ["tv", "iconTv", "Televisor"],
  camara: ["cctv", "iconCamera", "Cámara"],
  consola: ["gamepad-2", "iconConsole", "Consola"],
  altavoz: ["speaker", "iconSpeaker", "Altavoz"],
  iot: ["cpu", "iconIot", "IoT"],
};
const ICONO_GENERICO = "monitor-smartphone";

// Fabricantes sin logotipo pero que delatan el tipo de equipo.
const TIPO_POR_FABRICANTE = [
  ["impresora", /brother|canon|zebra|lexmark|ricoh|xerox/],
  ["camara", /hikvision|dahua|axis communications|reolink|ezviz/],
  ["consola", /nintendo/],
  ["iot", /tuya|shelly|sonoff|itead/],
  ["altavoz", /amazon/],
  ["tv", /vizio|hisense|\btcl\b/],
  ["wifi", /aruba|ruckus|engenius/],
  ["switch", /juniper|extreme networks/],
  ["router", /tenda|d-link|zyxel|arris|technicolor|sagemcom|\bzte\b|fiberhome|vantiva/],
  ["movil", /oneplus|\boppo\b|vivo mobile|realme|honor device/],
  ["pc", /giga-?byte|micro-star|asrock/],
  ["servidor", /super ?micro/],
];

// Sin icono elegido, se sugiere según el fabricante de la MAC: la marca si
// hay logotipo y, si no, el tipo de equipo. Si no se reconoce, el genérico.
function sugerirIcono(fabricante) {
  const f = (fabricante || "").toLowerCase();
  return Object.keys(MARCAS).find(id => MARCAS[id].patron && new RegExp(MARCAS[id].patron).test(f))
    || TIPO_POR_FABRICANTE.find(([, patron]) => patron.test(f))?.[0];
}

// El color de marca se ajusta para que se lea sobre el fondo claro y el oscuro.
function tonosMarca(color) {
  const rgb = [1, 3, 5].map(n => parseInt(color.slice(n, n + 2), 16));
  const luz = ([r, g, b]) => 0.299 * r + 0.587 * g + 0.114 * b;
  const mezclar = (hacia, cuanto) => rgb.map(c => Math.round(c + (hacia - c) * cuanto));
  const l = luz(rgb);
  const dia = l > 170 ? mezclar(0, 1 - 170 / l) : rgb;
  const noche = l < 150 ? mezclar(255, (150 - l) / (255 - l)) : rgb;
  return `--dia:rgb(${dia});--noche:rgb(${noche})`;
}

// Logotipos que son una palabra: necesitan más tamaño para distinguirse.
const MARCAS_ANCHAS = new Set(["samsung", "sony", "cisco", "netgear", "asus"]);

function dibujoIcono(id) {
  if (MARCAS[id]) return `<svg class="marca-logo${MARCAS_ANCHAS.has(id) ? " marca-ancha" : ""}" viewBox="0 0 24 24" style="${tonosMarca(MARCAS[id].color)}" aria-hidden="true"><path d="${MARCAS[id].d}"/></svg>`;
  return `<i data-lucide="${TIPOS[id]?.[0] || ICONO_GENERICO}"></i>`;
}

function botonIcono(d) {
  const id = d.icono || sugerirIcono(d.fabricante) || "";
  const titulo = MARCAS[id]?.nombre || (TIPOS[id] ? txt(TIPOS[id][1], TIPOS[id][2]) : txt("chooseIcon", "Elegir icono"));
  return `<button type="button" class="dev-icon" data-icono-mac="${esc(d.mac)}" title="${esc(titulo)}" aria-label="${esc(txt("chooseIcon", "Elegir icono"))}">${dibujoIcono(id)}</button>`;
}

function cerrarSelector() { $("selector-icono")?.remove(); }

function abrirSelector(mac) {
  cerrarSelector();
  const opcion = (id, nombre, dibujo) =>
    `<button type="button" class="icono-opcion" data-elegir="${id}" data-busca="${esc(nombre.toLowerCase())}">${dibujo}<span>${esc(nombre)}</span></button>`;
  const caja = document.createElement("div");
  caja.id = "selector-icono";
  caja.innerHTML = `
    <div class="selector-caja card" role="dialog" aria-modal="true">
      <div class="flex items-center gap-3 mb-3">
        <h2 class="font-semibold text-solid mr-auto">${esc(txt("chooseIcon", "Elegir icono"))}</h2>
        <button type="button" data-cerrar aria-label="×" class="text-slate-400"><i data-lucide="x"></i></button>
      </div>
      <input type="search" class="pn-input w-full mb-3" placeholder="${esc(txt("searchIcon", "Buscar…"))}">
      <div class="selector-lista custom-scrollbar">
        <div class="selector-grid">${opcion("", txt("iconAuto", "Automático"), `<i data-lucide="wand-sparkles"></i>`)}
          ${Object.entries(TIPOS).map(([id, [, k, def]]) => opcion(id, txt(k, def), dibujoIcono(id))).join("")}</div>
        <p class="selector-titulo">${esc(txt("iconBrands", "Marcas"))}</p>
        <div class="selector-grid">${Object.keys(MARCAS).map(id => opcion(id, MARCAS[id].nombre, dibujoIcono(id))).join("")}</div>
      </div>
    </div>`;
  document.body.appendChild(caja);
  lucide.createIcons();
  const buscador = caja.querySelector("input");
  buscador.addEventListener("input", () => {
    const q = buscador.value.trim().toLowerCase();
    caja.querySelectorAll(".icono-opcion").forEach(b => { b.hidden = !b.dataset.busca.includes(q); });
  });
  caja.addEventListener("click", async e => {
    if (e.target === caja || e.target.closest("[data-cerrar]")) return cerrarSelector();
    const elegido = e.target.closest("[data-elegir]");
    if (!elegido) return;
    cerrarSelector();
    await guardarIcono(mac, elegido.dataset.elegir);
  });
}

async function guardarIcono(mac, icono) {
  try {
    const d = await postJSON("/api/icono", { mac, icono });
    if (!d.success) throw new Error();
    document.querySelectorAll(`[data-icono-mac="${mac}"]`).forEach(b => {
      const fabricante = b.closest("[data-fabricante]")?.dataset.fabricante;
      b.outerHTML = botonIcono({ mac, icono, fabricante });
    });
    lucide.createIcons();
    mostrarNotificacion(`✓ ${t("cfgSaved")}`, "success");
  } catch {
    mostrarNotificacion(`✕ ${t("cfgError")}`, "error");
  }
}

document.addEventListener("click", e => {
  const boton = e.target.closest("[data-icono-mac]");
  if (boton) abrirSelector(boton.dataset.iconoMac);
});
document.addEventListener("keydown", e => { if (e.key === "Escape") cerrarSelector(); });
