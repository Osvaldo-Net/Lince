let sessTotal = (parseInt(document.body.dataset.session) || 28800) * 1000;
let sessFin = Date.now() + sessTotal, ultimoPing = 0, consultando = false;

// ── Session timer ───────────────────────────────────────────────────────────
// El servidor manda: auto=true solo consulta, auto=false además la renueva.
async function sincronizarSesion(auto) {
  try {
    const res = await fetch("/api/sesion", auto ? { headers: { "X-Lince-Auto": "1" } } : {});
    if (res.status === 401) { window.location.href = "/login?timeout=1"; return; }
    const data = await res.json();
    sessTotal = data.total * 1000;
    sessFin   = Date.now() + data.restante * 1000;
    tickSession();
  } catch {}
}

function keepAlive() {
  ultimoPing = Date.now();
  sincronizarSesion(false);
}

function tickSession() {
  const remaining = sessFin - Date.now();
  if (remaining <= 0 && !consultando) {
    // Puede haber actividad en otra pestaña: confirmar antes de salir.
    consultando = true;
    sincronizarSesion(true).finally(() => setTimeout(() => { consultando = false; }, 5000));
  }
  const pct = Math.max(0, Math.min(100, (remaining / sessTotal) * 100));
  const bar = document.getElementById("sess-bar");
  if (bar) {
    bar.style.width = pct + "%";
    bar.style.background = pct < 10 ? "#e11d48" : pct < 25 ? "#f59e0b" : "";
  }
  // Aviso en los últimos 10 min (o el último 20 % en sesiones cortas)
  const aviso = remaining < Math.min(600000, sessTotal * 0.2);
  document.getElementById("sess-warn")?.classList.toggle("hidden", !aviso);
}

["pointerdown", "keydown"].forEach(ev => document.addEventListener(ev, () => {
  if (Date.now() - ultimoPing > 30000) keepAlive();
}));
setInterval(tickSession, 1000);
sincronizarSesion(true);
