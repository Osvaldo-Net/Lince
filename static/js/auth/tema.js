// Tema claro/oscuro en las pantallas de acceso
// Traducción con fallback: si i18n.js no cargó o falta la clave, usa el texto en español
function tr(key, fallback) {
  try { const v = window.t ? t(key) : key; return (!v || v === key) ? fallback : v; }
  catch { return fallback; }
}

function toggleTheme() {
  const dark = document.documentElement.classList.toggle('dark');
  localStorage.setItem('modoOscuro', dark);
  syncThemeIcon();
}
function syncThemeIcon() {
  const dark = document.documentElement.classList.contains('dark');
  document.getElementById('th-moon').classList.toggle('hidden', dark);
  document.getElementById('th-sun').classList.toggle('hidden', !dark);
  const label = document.getElementById('th-label');
  const key = dark ? 'themeLight' : 'changeTheme';
  label.setAttribute('data-i18n', key);
  label.textContent = tr(key, dark ? 'Modo claro' : 'Modo oscuro');
}
syncThemeIcon();

document.addEventListener('langchange', syncThemeIcon);
