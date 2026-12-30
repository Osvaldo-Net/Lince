// Colores de estado apagados (cian de marca / rosa suave)
const OK_COLOR   = '#2C5468';
const FAIL_COLOR = '#be4b5d';

function toggleVer(inputId, eyeId, eyeOffId) {
  const inp  = document.getElementById(inputId);
  const show = inp.type === 'password';
  inp.type = show ? 'text' : 'password';
  document.getElementById(eyeId).classList.toggle('hidden', show);
  document.getElementById(eyeOffId).classList.toggle('hidden', !show);
}

const rules = {
  length: v => v.length >= 8,
  upper:  v => /[A-Z]/.test(v),
  lower:  v => /[a-z]/.test(v),
  digit:  v => /\d/.test(v),
  symbol: v => /[^A-Za-z0-9]/.test(v),
};

function makeIcon(type) {
  const ns  = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("class", "req-icon w-3.5 h-3.5 flex-shrink-0");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "2.5");
  if (type === "ok") {
    svg.style.color = OK_COLOR;
    const p = document.createElementNS(ns, "polyline");
    p.setAttribute("points", "20 6 9 17 4 12");
    svg.appendChild(p);
  } else if (type === "fail") {
    svg.style.color = FAIL_COLOR;
    const l1 = document.createElementNS(ns, "line");
    l1.setAttribute("x1","18"); l1.setAttribute("y1","6");
    l1.setAttribute("x2","6");  l1.setAttribute("y2","18");
    const l2 = document.createElementNS(ns, "line");
    l2.setAttribute("x1","6");  l2.setAttribute("y1","6");
    l2.setAttribute("x2","18"); l2.setAttribute("y2","18");
    svg.appendChild(l1); svg.appendChild(l2);
  } else {
    const c = document.createElementNS(ns, "circle");
    c.setAttribute("cx","12"); c.setAttribute("cy","12"); c.setAttribute("r","9");
    svg.appendChild(c);
  }
  return svg;
}

function setReqIcon(el, type) {
  const old = el.querySelector(".req-icon");
  const ico = makeIcon(type);
  if (old) el.replaceChild(ico, old); else el.insertBefore(ico, el.firstChild);
}

const passInput   = document.getElementById('nueva');
const confInput   = document.getElementById('confirmar');
const reqBox      = document.getElementById('req-box');
const confirmWrap = document.getElementById('confirm-wrap');
const matchMsg    = document.getElementById('match-msg');

passInput.addEventListener('input', () => {
  const v = passInput.value;
  if (v.length > 0) {
    reqBox.classList.remove('hidden');
    confirmWrap.classList.remove('hidden');
  } else {
    reqBox.classList.add('hidden');
    confirmWrap.classList.add('hidden');
    confInput.value = '';
    matchMsg.classList.add('hidden');
  }
  Object.entries(rules).forEach(([id, fn]) => {
    const el = document.querySelector(`[data-req="${id}"]`);
    if (!el) return;
    if (v.length === 0) { setReqIcon(el, "idle"); el.style.color = ''; }
    else if (fn(v))     { setReqIcon(el, "ok");   el.style.color = OK_COLOR; }
    else                { setReqIcon(el, "fail"); el.style.color = FAIL_COLOR; }
  });
  if (confInput.value.length > 0) checkMatch();
});

confInput.addEventListener('input', checkMatch);

function checkMatch() {
  const ok = confInput.value === passInput.value && confInput.value.length > 0;
  confInput.style.borderColor = ok ? OK_COLOR : (confInput.value.length > 0 ? '#e3a3ad' : '');
  if (confInput.value.length === 0) { matchMsg.classList.add('hidden'); return; }
  matchMsg.classList.remove('hidden');
  matchMsg.dataset.ok = ok ? '1' : '0';
  matchMsg.textContent = ok ? '✓ ' + tr('credMatch', 'Las contraseñas coinciden') : '✗ ' + tr('credNoMatch', 'Las contraseñas no coinciden');
  matchMsg.style.color = ok ? OK_COLOR : FAIL_COLOR;
}


// ── Selector de idioma ──
function syncLangUI(lang) {
  const info = window.SUPPORTED_LANGS?.[lang];
  if (!info) return;
  document.getElementById('langFlag').className  = `fi fi-${info.country} rounded-sm flex-shrink-0`;
  document.getElementById('langLabel').textContent = info.label;
}
window.setLang = async lang => {
  await setLanguage(lang);
  syncLangUI(lang);
  document.getElementById('langMenu').classList.add('hidden');
  refreshDynamicTexts();
  // Guarda el idioma en el servidor (mismo endpoint que el dashboard). Si falla, no bloquea.
  try { await postJSON('/api/idioma', { idioma: lang }); } catch {}
};
// Reaplica textos que genera el JS (no usan data-i18n)
function refreshDynamicTexts() {
  if (!matchMsg.classList.contains('hidden')) checkMatch();
}
document.getElementById('langBtn').addEventListener('click', () =>
  document.getElementById('langMenu').classList.toggle('hidden'));
document.addEventListener('click', e => {
  if (!e.target.closest('#langBtn') && !e.target.closest('#langMenu'))
    document.getElementById('langMenu').classList.add('hidden');
});
document.addEventListener('langchange', refreshDynamicTexts);
syncLangUI(localStorage.getItem('lang') || 'es');
