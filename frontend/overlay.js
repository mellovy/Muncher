/* Muncher — overlay window. Renders a top-center toast card for "toast" events,
   then calls overlay_hide() so the backend can hide the transparent window. */
'use strict';

const KIND_COLORS = { clip: 'var(--accent)', record: '#F0A93C', info: '#4A9EFF', warn: '#F0A93C' };

let hideTimer = null;
let showTimer = null;

function renderToast(p) {
  const el = document.getElementById('overlayToast');
  if (!el) return;
  const kind = p && p.kind in KIND_COLORS ? p.kind : 'info';
  document.getElementById('overlayTitle').textContent = p && p.title ? p.title : 'Muncher';
  document.getElementById('overlayBody').textContent = (p && p.body) || '';
  document.getElementById('overlayDisc').style.background = KIND_COLORS[kind];
  const duration = Math.max(1500, (p && p.durationMs) || 3500);

  clearTimeout(hideTimer);
  clearTimeout(showTimer);
  el.hidden = false;
  el.classList.remove('out');
  // re-trigger the enter animation
  el.style.animation = 'none';
  void el.offsetWidth;
  el.style.animation = '';
  showTimer = setTimeout(() => {
    el.classList.add('out');
    hideTimer = setTimeout(hideOverlay, 320);
  }, duration);
}

function hideOverlay() {
  clearTimeout(hideTimer);
  clearTimeout(showTimer);
  const el = document.getElementById('overlayToast');
  if (el) el.hidden = true;
  try {
    if (window.__TAURI__ && window.__TAURI__.core) {
      window.__TAURI__.core.invoke('overlay_hide');
    }
  } catch (_) { /* browser preview */ }
}

async function init() {
  if (window.__TAURI__ && window.__TAURI__.event) {
    // Scoped to the overlay window ({ target: 'overlay' } — a bare string or
    // no options degrades to target "Any" and would also fire for toasts
    // emitted to the main window → double toast rendering).
    try { await window.__TAURI__.event.listen('toast', (e) => renderToast(e.payload), { target: 'overlay' }); } catch (_) {}
  } else {
    // Browser preview: expose a helper to test it from the console.
    window.__demoToast = renderToast;
  }
}

init();
