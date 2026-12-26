function togglePass() {
  const p = document.getElementById('pass');
  const show = p.type === 'password';
  p.type = show ? 'text' : 'password';
  document.getElementById('ico-eye').classList.toggle('hidden', show);
  document.getElementById('ico-eye-off').classList.toggle('hidden', !show);
}
