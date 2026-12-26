// ── Stat cards ───────────────────────────────────────────────────────────────
const _statCounters = {};

function _setStatNum(id, target) {
  const el = document.getElementById(id);
  if (!el) return;
  // Use null check so '?' (NaN) always triggers an update to 0
  const raw = parseInt(el.textContent);
  const current = isNaN(raw) ? null : raw;
  if (current === target) return;
  if (_statCounters[id]) clearInterval(_statCounters[id]);
  const diff  = target - current;
  const steps = Math.min(Math.abs(diff), 12);
  const step  = diff / steps;
  let val = current, count = 0;
  _statCounters[id] = setInterval(() => {
    count++;
    val += step;
    el.textContent = count >= steps ? target : Math.round(val);
    if (count >= steps) clearInterval(_statCounters[id]);
  }, 30);
}

function actualizarStats() {
  const rows = document.querySelectorAll(".dispositivo-row");
  let total = 0, trusted = 0, untrusted = 0;
  rows.forEach(r => {
    total++;
    r.dataset.confianza === "confiable" ? trusted++ : untrusted++;
  });
  _setStatNum("stat-total",     total);
  _setStatNum("stat-trusted",   trusted);
  _setStatNum("stat-untrusted", untrusted);
}

(function initStatsObserver() {
  const tbody = document.getElementById("tabla-dispositivos");
  if (!tbody) return;
  actualizarStats();
  new MutationObserver(() => actualizarStats()).observe(tbody, {
    childList: true, subtree: true,
    attributes: true, attributeFilter: ["data-confianza"]
  });
})();
