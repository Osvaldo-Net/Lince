// ── Panel helpers ────────────────────────────────────────────────────────────
const panelOverlay = document.getElementById("panel-overlay");
let _panelAbierto = null;

function abrirPanel(id) {
  cerrarTodosPaneles(false);
  const p = document.getElementById(id);
  if (!p) return;
  p.classList.add("open");
  panelOverlay?.classList.add("show");
  _panelAbierto = id;
}

function cerrarTodosPaneles(conOverlay = true) {
  ["panel-historial", "panel-confiables", "panel-perfil"].forEach(id =>
    document.getElementById(id)?.classList.remove("open")
  );
  if (conOverlay) panelOverlay?.classList.remove("show");
  _panelAbierto = null;
}

function abrirPanelHistorial()   { abrirPanel("panel-historial");  cargarHistorial(); iniciarAutoRefreshHistorial(); }
function cerrarPanelHistorial()  { cerrarTodosPaneles(); detenerAutoRefreshHistorial(); }
function abrirPanelConfiables()  { abrirPanel("panel-confiables"); }
function cerrarPanelConfiables() { cerrarTodosPaneles(); }
function cerrarPanelPerfil()     { cerrarTodosPaneles(); }

document.addEventListener("keydown", e => {
  if (e.key === "Escape") {
    cerrarTodosPaneles();
    cerrarModal?.();
    cerrarConfig?.();
  }
});

document.getElementById("panel-overlay")?.addEventListener("click", cerrarTodosPaneles);
