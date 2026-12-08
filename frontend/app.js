/* ============================================================
   MUNCHER — frontend app (vanilla JS)
   Sections:
     0. DOM helpers + icons
     1. Tauri bridge + mock layer
     2. State
     3. Formatting helpers
     4. Toasts
     5. Confirm dialog
     6. Sidebar
     7. Main render dispatch + topbar
     8. Library grid (sort/filter/pagination/selection/drag)
     9. Detail modal
    10. Add/Edit modal + crop
    11. Folders + PIN
    12. Stats view
    13. Clips view
    14. Settings modal
    15. Tutorial
    16. Random picker
    17. Context menu
    18. Events + keyboard + init
   ============================================================ */
'use strict';

/* ---------------- 0. DOM helpers + icons ---------------- */

const $  = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

const ICONS = {
  play:   '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.5v13l11-6.5z"/></svg>',
  star:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M12 3.5l2.7 5.6 6.1.8-4.5 4.3 1.1 6-5.4-3-5.4 3 1.1-6L3.2 9.9l6.1-.8z"/></svg>',
  kebab:  '<svg viewBox="0 0 24 24" fill="currentColor"><circle cx="12" cy="5.5" r="1.7"/><circle cx="12" cy="12" r="1.7"/><circle cx="12" cy="18.5" r="1.7"/></svg>',
  warn:   '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 2.8L23 21H1L12 2.8zm-1 7.2v5h2v-5h-2zm0 6.5v2h2v-2h-2z"/></svg>',
  pencil: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M4 20h4L19.5 8.5a2.1 2.1 0 0 0-3-3L5 17v3z"/><path d="M13.5 6.5l3 3"/></svg>',
  trash:  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M4 7h16M9 7V4h6v3m-8 0l1 13h8l1-13M10 11v6M14 11v6"/></svg>',
  folder: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z"/></svg>',
  open:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M14 4h6v6M20 4l-9 9M9 5H6a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-3"/></svg>',
  grid:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/></svg>',
  list:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h16"/></svg>',
  film:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4"/></svg>',
  chart:  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/></svg>',
  gear:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>',
  plus:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
  dice:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect x="3.5" y="3.5" width="17" height="17" rx="4"/><circle cx="8.5" cy="8.5" r="1.4" fill="currentColor" stroke="none"/><circle cx="15.5" cy="15.5" r="1.4" fill="currentColor" stroke="none"/><circle cx="15.5" cy="8.5" r="1.4" fill="currentColor" stroke="none"/><circle cx="8.5" cy="15.5" r="1.4" fill="currentColor" stroke="none"/></svg>',
  search: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>',
  refresh:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6"/></svg>',
  pin:    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4h6l-1 7 3 3v2H7v-2l3-3-1-7z"/><path d="M12 16v5"/></svg>',
  lock:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>',
  unlock: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 7.8-1.3"/></svg>',
  'eye-off': '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 12C4 8.3 7.6 5.5 12 5.5s8 2.8 9.5 6.5c-1.5 3.7-5.1 6.5-9.5 6.5S4 15.7 2.5 12z"/><circle cx="12" cy="12" r="2.6"/><path d="M4 4l16 16"/></svg>',
  moon:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z"/></svg>',
  sun:    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2.5 12h2M19.5 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg>',
  upload: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M12 16V4m0 0L7 9m5-5l5 5M4 20h16"/></svg>',
  download:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M12 4v12m0 0l5-5m-5 5l-5-5M4 20h16"/></svg>',
  image:  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="1.6"/><path d="M4 18l6-5 4 3 3-2 3 3"/></svg>',
  undo:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M9 14L4 9l5-5"/><path d="M4 9h11a5 5 0 0 1 0 10h-4"/></svg>',
  sparkle:'<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 2l1.9 6.1L20 10l-6.1 1.9L12 18l-1.9-6.1L4 10l6.1-1.9L12 2z"/><path d="M19 15l.9 2.6L22.5 18l-2.6.9L19 21.5 18.1 18.9 15.5 18l2.6-.9L19 15z" opacity=".65"/></svg>',
  clock:  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.5 2"/></svg>',
  x:      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>',
  check:  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 12.5l5 5L19.5 7"/></svg>',
  rec:    '<svg viewBox="0 0 24 24" fill="currentColor"><circle cx="12" cy="12" r="6"/></svg>',
  info:   '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm-1 8h2v8h-2v-8zm0-4h2v2h-2V6z"/></svg>',
  folderPlus:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z"/><path d="M12 9.5v6M9 12.5h6"/></svg>',
  gamepad:'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M6 8h12a4 4 0 0 1 4 4.5l-.6 4a2.6 2.6 0 0 1-4.6 1.2L15 15H9l-1.8 2.7A2.6 2.6 0 0 1 2.6 16.5l-.6-4A4 4 0 0 1 6 8z"/><path d="M8 10.5v3M6.5 12h3M16 11h.01M18 13h.01" stroke-linecap="round"/></svg>',
  gift:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><rect x="3" y="8" width="18" height="4" rx="1"/><path d="M5 12v8a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-8M12 8v13M12 8s-4.5.2-5.5-2C5.7 4.2 7.5 3 9 3.6c1.9.7 3 4.4 3 4.4zm0 0s4.5.2 5.5-2c.8-1.8-1-3-2.5-2.4C13.1 4.3 12 8 12 8z"/></svg>',
  flask:  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M10 3v6L4.5 18a2 2 0 0 0 1.8 3h11.4a2 2 0 0 0 1.8-3L14 9V3"/><path d="M8 3h8M7 15h10"/></svg>',
  home:   '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M4 11l8-7 8 7v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-8z"/><path d="M10 21v-6h4v6"/></svg>',
};

function buildIcons() {
  $$('[data-icon]').forEach((el) => {
    const ic = ICONS[el.dataset.icon];
    if (ic) el.insertAdjacentHTML('afterbegin', ic);
  });
}

/* ---------------- 1. Tauri bridge + mock layer ---------------- */

const HAS_TAURI = !!(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);
let unlisteners = [];

function realApi() {
  const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
  return {
    invoke,
    // Scoped to THIS window ({ target: 'main' }, NOT a bare string — the API
    // reads options.target; a bare 'main' degrades to target "Any" and would
    // also hear events emitted to the overlay → double toasts).
    listen: (event, cb) => window.__TAURI__.event.listen(event, (e) => cb(e.payload), { target: 'main' }).then((un) => { unlisteners.push(un); return un; }),
    convertFileSrc: (p) => (window.__TAURI__.core.convertFileSrc ? window.__TAURI__.core.convertFileSrc(p) : p),
  };
}

function mockApi() {
  /* ---- mock store (mirrors the Library shape exactly) ---- */
  const steam = (id) => `https://cdn.cloudflare.steamstatic.com/steam/apps/${id}/header.jpg`;
  const DAY = 86400000;
  const now = Date.now();
  const seed = () => ({
    games: [
      { id: 'g1', name: 'Hades', path: 'C:\\Games\\Hades\\Hades.exe', folderPath: 'C:\\Games\\Hades', header: steam(1145360), folder: '', playtime: 42120, tags: ['roguelike', 'action'], favorite: true, notes: 'Build for rail, cast stays strong. Keep hotkeys default.', sessions: [
        { start: now - 2 * DAY, seconds: 5400 }, { start: now - 5 * DAY, seconds: 9000 }, { start: now - 9 * DAY, seconds: 3600 }, { start: now - 30 * DAY, seconds: 12600 }, { start: now - 47 * DAY, seconds: 11520 },
      ], lastPlayed: now - 2 * DAY },
      { id: 'g2', name: 'Elden Ring', path: 'C:\\Games\\Elden Ring\\eldenring.exe', folderPath: 'C:\\Games\\Elden Ring', header: steam(1245620), folder: 'f1', playtime: 189540, tags: ['soulslike', 'rpg'], favorite: false, notes: '', sessions: [
        { start: now - 21 * DAY, seconds: 10800 }, { start: now - 24 * DAY, seconds: 7200 }, { start: now - 60 * DAY, seconds: 9600 },
      ], lastPlayed: now - 21 * DAY },
      { id: 'g3', name: 'Hollow Knight', path: 'C:\\Games\\Hollow Knight\\hollow_knight.exe', folderPath: null, header: steam(367520), folder: '', playtime: 0, tags: ['metroidvania', 'indie'], favorite: false, notes: '', sessions: [], headerCustom: null },
      { id: 'g4', name: 'Cyberpunk 2077', path: 'C:\\Games\\Cyberpunk 2077\\bin\\x64\\Cyberpunk2077.exe', folderPath: 'C:\\Games\\Cyberpunk 2077', header: steam(1091500), folder: 'f3', playtime: 71580, tags: ['rpg', 'sci-fi'], favorite: false, notes: 'Ray tracing on, DLSS Quality.', sessions: [
        { start: now - 40 * DAY, seconds: 6600 }, { start: now - 43 * DAY, seconds: 7800 }, { start: now - 80 * DAY, seconds: 5400 },
      ], lastPlayed: now - 40 * DAY },
      { id: 'g5', name: 'Stardew Valley', path: 'C:\\Games\\Stardew\\Stardew Valley.exe', folderPath: 'C:\\Games\\Stardew', header: steam(413150), folder: 'f2', playtime: 259200, tags: ['cozy', 'sim'], favorite: true, notes: '', sessions: [
        { start: now - 1 * DAY, seconds: 5400 }, { start: now - 3 * DAY, seconds: 4500 }, { start: now - 14 * DAY, seconds: 7200 },
      ], lastPlayed: now - 1 * DAY },
      { id: 'g6', name: 'Balatro', path: 'C:\\Games\\Balatro\\Balatro.exe', folderPath: null, header: steam(2379780), folder: '', playtime: 5460, tags: ['roguelike', 'cards'], favorite: false, notes: '', sessions: [
        { start: now - 5 * DAY, seconds: 5460 },
      ], lastPlayed: now - 5 * DAY },
      { id: 'g7', name: 'Disco Elysium', path: 'C:\\Games\\Disco Elysium\\disco.exe', folderPath: null, header: null, color: '#9B7BFF', folder: 'f3', playtime: 0, tags: ['rpg', 'narrative'], favorite: false, notes: '', sessions: [] },
      { id: 'g8', name: 'Celeste', path: 'C:\\Games\\Celeste\\Celeste.exe', folderPath: null, header: steam(504230), folder: '', playtime: 9600, tags: ['platformer', 'indie'], favorite: false, notes: '', pathMissing: true, sessions: [
        { start: now - 90 * DAY, seconds: 9600 },
      ], lastPlayed: now - 90 * DAY },
    ],
    folders: [
      { id: 'f1', name: 'Soulslikes', color: '#9B7BFF', pin: true },
      { id: 'f2', name: 'Cozy', color: '#3DCB8E', pin: false },
      { id: 'f3', name: 'Backlog', color: '#F0A93C', pin: false, locked: true, pinCode: '1234' },
    ],
    gamesFolder: 'C:\\Games',
    theme: 'dark',
    sortBy: 'recent-added',
    perPage: 24,
    perPageAll: false,
    accentColor: '#E5484D',
    replayEnabled: true,
    replayClipSeconds: 30,
    clipsDir: 'C:\\Users\\Mello\\Videos\\Muncher',
    recordClipAudio: false,
    clipHotkeyAccelerator: 'CommandOrControl+Alt+C',
    clips: [
      { id: 'c1', name: 'clip-2026-12-06_21-14-02', gameName: 'Hades', path: 'C:\\Users\\Mello\\Videos\\Muncher\\Hades\\clip-2026-12-06_21-14-02.mp4', duration: 30 },
      { id: 'c2', name: 'clip-2026-12-05_19-48-33', gameName: 'Stardew Valley', path: 'C:\\Users\\Mello\\Videos\\Muncher\\Stardew Valley\\clip-2026-12-05_19-48-33.mp4', duration: 30 },
      { id: 'c3', name: 'clip-2026-11-28_22-01-57', gameName: 'Balatro', path: 'C:\\Users\\Mello\\Videos\\Muncher\\Balatro\\clip-2026-11-28_22-01-57.mp4', duration: 60 },
      { id: 'c4', name: 'clip-2026-11-21_18-30-11', gameName: 'Elden Ring', path: 'C:\\Users\\Mello\\Videos\\Muncher\\Elden Ring\\clip-2026-11-21_18-30-11.mp4', duration: 30 },
      { id: 'c5', name: 'clip-2026-11-12_20-15-46', gameName: 'Cyberpunk 2077', path: 'C:\\Users\\Mello\\Videos\\Muncher\\Cyberpunk 2077\\clip-2026-11-12_20-15-46.mp4', duration: 120 },
    ],
    clipViewMode: 'grid',
    tutorialDone: false,
  });

  const KEY = 'muncher.mock.library.v1';
  let lib = null;
  try { const raw = localStorage.getItem(KEY); if (raw) lib = JSON.parse(raw); } catch (_) {}
  if (!lib || !Array.isArray(lib.games)) lib = seed();

  const save = () => { try { localStorage.setItem(KEY, JSON.stringify(lib)); } catch (_) {} };
  const clone = () => JSON.parse(JSON.stringify(lib));

  /* ---- mock event bus ---- */
  const listeners = {};
  const emit = (event, payload) => (listeners[event] || []).forEach((cb) => { try { cb({ payload }); } catch (e) { console.error(e); } });

  const nameToAppId = { hades: 1145360, 'elden ring': 1245620, 'hollow knight': 367520, 'cyberpunk 2077': 1091500, 'stardew valley': 413150, balatro: 2379780, 'disco elysium': 632470, celeste: 504230 };
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  const handlers = {
    get_library: async () => clone(),
    save_library: async (args) => { lib = JSON.parse(JSON.stringify(args.library)); save(); },
    get_app_version: async () => '2.0.0 (mock)',
    pick_folder: async (a) => window.prompt('Mock: folder path', (a && a.title) === 'Choose your games folder' ? 'C:\\Games' : 'C:\\Games\\New Folder'),
    pick_exe: async () => window.prompt('Mock: exe path', 'C:\\Games\\Return of the Obra Dinn\\obra.exe'),
    pick_image: async () => steam(632470),
    fetch_image_data: async (a) => {
      const url = a && a.url;
      try {
        const res = await fetch(url, { mode: 'cors' });
        const blob = await res.blob();
        return await new Promise((resolve) => { const fr = new FileReader(); fr.onload = () => resolve(fr.result); fr.readAsDataURL(blob); });
      } catch (_) { return url; }
    },
    fetch_game_banner: async (a) => {
      const id = nameToAppId[String(a && a.name || '').toLowerCase()];
      return id ? steam(id) : '';
    },
    fetch_game_header: async (a) => {
      const id = nameToAppId[String(a && a.name || '').toLowerCase()];
      return id ? steam(id) : '';
    },
    set_games_folder: async (a) => { lib.gamesFolder = a.path; save(); emit('library-changed', { library: clone() }); return { added: 2, duplicates: 1, steamAdded: 3 }; },
    scan_library: async () => ({ added: 1, duplicates: 0, steamAdded: 2 }),
    check_paths: async () => lib.games.filter((g) => g.pathMissing).map((g) => g.id),
    launch_game: async (a) => {
      const g = lib.games.find((x) => x.path === a.path);
      if (g && g.pathMissing) { await sleep(300); throw new Error('Executable not found: ' + a.path); }
      await sleep(700);
      const pid = 1000 + Math.floor(Math.random() * 9000);
      setTimeout(() => {
        emit('launch-confirmed', { path: a.path, pid });
        emit('toast', { kind: 'info', title: g ? g.name : 'Game', body: 'is running — playtime is being tracked.' });
        setTimeout(() => {
          if (!g) return;
          const seconds = 90 + Math.floor(Math.random() * 600);
          const start = Date.now();
          g.sessions = g.sessions || [];
          g.sessions.push({ start, seconds });
          g.playtime = (g.playtime || 0) + seconds;
          g.lastPlayed = start;
          save();
          emit('game-session-ended', { path: a.path, seconds });
          emit('library-changed', { library: clone() });
        }, 6000);
      }, 900);
    },
    delete_game_folder: async () => { console.info('[mock] delete_game_folder'); },
    open_folder: async (a) => { emit('toast', { kind: 'info', title: 'Opening folder', body: a.path }); },
    open_path: async (a) => { emit('toast', { kind: 'info', title: 'Opening', body: a.path }); },
    folder_sizes: async (a) => (a.paths || []).map(() => (Math.random() < 0.15 ? null : Math.floor(Math.random() * 90 + 4) * 1073741824)),
    export_library: async () => 'C:\\Users\\Mello\\Documents\\muncher-backup.json',
    import_library: async () => {
      if (!window.confirm('Mock: pick a backup JSON?')) return null;
      lib.games.push({ id: 'g' + Date.now(), name: 'Return of the Obra Dinn', path: 'C:\\Games\\obra.exe', folderPath: null, header: null, color: '#4A9EFF', folder: '', playtime: 0, tags: ['mystery'], favorite: false, notes: '', sessions: [] });
      save();
      return clone();
    },
    check_updates: async () => { await sleep(900); emit('update-status', { status: 'available', message: 'Version 2.0.1 is available.' }); return { latest: '2.0.1', url: 'https://github.com/mello/muncher/releases' }; },
    open_releases_page: async () => { emit('toast', { kind: 'info', title: 'Releases', body: 'Opening GitHub releases page.' }); },
    replay_status: async () => ({ running: false, ffmpeg: true }),
    start_replay: async () => { emit('toast', { kind: 'record', title: 'Replay buffer', body: 'Recording started.' }); },
    stop_replay: async () => {},
    save_clip_now: async (a) => {
      const path = lib.clipsDir + '\\' + (a && a.game ? a.game : 'Game') + '\\clip-' + new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-') + '.mp4';
      await sleep(500);
      const clip = { id: 'c' + Date.now(), name: path.split('\\').pop().replace(/\.mp4$/, ''), gameName: (a && a.game) || 'Unknown', path, duration: lib.replayClipSeconds };
      lib.clips.unshift(clip); save();
      emit('clip-saved', { path, game: clip.gameName });
      return path;
    },
    get_clips: async () => lib.clips.map((c) => ({ ...c })),
    delete_clip: async (a) => { lib.clips = lib.clips.filter((c) => c.path !== a.path); save(); },
    play_clip: async (a) => { emit('toast', { kind: 'clip', title: 'Now playing', body: a.path.split('\\').pop() }); },
    open_clips_folder: async () => { emit('toast', { kind: 'info', title: 'Clips folder', body: lib.clipsDir }); },
    default_clips_dir: async () => 'C:\\Users\\Mello\\Videos\\Muncher',
    set_clip_hotkey: async (a) => {
      const choices = ['CommandOrControl+Alt+C', 'CommandOrControl+Shift+C', 'CommandOrControl+Shift+K', 'CommandOrControl+Alt+X', 'CommandOrControl+Shift+F9', 'CommandOrControl+Alt+V'];
      if (!choices.includes(a.accelerator)) throw new Error('Hotkey unavailable: ' + a.accelerator);
    },
    clip_key_choices: async () => ['CommandOrControl+Alt+C', 'CommandOrControl+Shift+C', 'CommandOrControl+Shift+K', 'CommandOrControl+Alt+X', 'CommandOrControl+Shift+F9', 'CommandOrControl+Alt+V'],
    overlay_hide: async () => {},
    force_quit: async () => { console.info('[mock] force_quit'); },
  };

  return {
    invoke: (cmd, args) => {
      const fn = handlers[cmd];
      if (!fn) return Promise.reject(new Error('Unknown command: ' + cmd));
      return fn(args || {});
    },
    listen: async (event, cb) => { (listeners[event] = listeners[event] || []).push(cb); },
    convertFileSrc: (p) => p,
    // exposed for demos/tests
    __emit: emit,
    __reset: () => { localStorage.removeItem(KEY); lib = seed(); save(); },
  };
}

const api = HAS_TAURI ? realApi() : mockApi();

/* ---------------- 2. State ---------------- */

let state = null; // the Library (exact contract shape)

const ui = {
  nav: 'all',              // all | stats | clips | favorites | <folder id>
  page: 1,
  sel: new Set(),          // selected game ids
  anchor: null,            // shift-click anchor
  search: '',
  running: new Set(),      // paths with confirmed sessions
  unlocked: new Set(),     // folder ids unlocked this session
  editingId: null,         // game id in edit modal (null = new)
  cropImg: null,           // candidate artwork (url/dataURL) in edit modal
  cropZoom: 1,
  cropPan: { x: 0, y: 0 },
  cropNatural: null,       // {w,h} of loaded Image
  settingsTab: 'general',
  notesTimer: null,
};

const DEFAULT_ACCENTS = ['#E5484D', '#3DCB8E', '#4A9EFF', '#9B7BFF', '#F0A93C', '#F06A8A'];

function persist() {
  if (!state) return;
  api.invoke('save_library', { library: state }).catch((e) => toast({ kind: 'warn', title: 'Save failed', body: String(e.message || e) }));
}

function applyTheme() {
  document.documentElement.dataset.theme = state.theme === 'light' ? 'light' : 'dark';
}

function applyAccent() {
  document.documentElement.style.setProperty('--accent', state.accentColor || '#E5484D');
}

/* ---------------- 3. Formatting helpers ---------------- */

function formatPlaytime(sec) {
  sec = Math.max(0, Math.floor(sec || 0));
  if (sec < 60) return sec ? '<1 min' : 'Never played';
  const h = Math.floor(sec / 3600), m = Math.round((sec % 3600) / 60);
  if (h === 0) return `${m} min`;
  if (h >= 100) return `${Math.round(h)} h`;
  return m ? `${h} h ${m} min` : `${h} h`;
}

function formatSize(bytes) {
  if (bytes == null || isNaN(bytes)) return '—';
  const gb = bytes / 1073741824;
  if (gb >= 1) return (gb >= 10 ? Math.round(gb) : gb.toFixed(1)) + ' GB';
  const mb = bytes / 1048576;
  if (mb >= 10) return Math.round(mb) + ' MB';
  return mb >= 1 ? mb.toFixed(1) + ' MB' : Math.max(1, Math.round(bytes / 1024)) + ' KB';
}

function relTime(ts) {
  if (!ts) return '';
  const diff = Date.now() - ts;
  const mins = Math.floor(diff / 60000);
  if (mins < 1) return 'just now';
  if (mins < 60) return `${mins} min ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return hrs === 1 ? 'an hour ago' : `${hrs} hours ago`;
  const days = Math.floor(hrs / 24);
  if (days === 1) return 'yesterday';
  if (days < 7) return `${days} days ago`;
  if (days < 30) return `${Math.floor(days / 7)} wk ago`;
  if (days < 365) return `${Math.floor(days / 30)} mo ago`;
  return `${Math.floor(days / 365)} yr ago`;
}

function shortDate(ts) {
  return new Date(ts).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
}

function uid() { return 'id' + Date.now().toString(36) + Math.random().toString(36).slice(2, 7); }

function hashHue(name) {
  let hsh = 0;
  for (let i = 0; i < name.length; i++) hsh = (hsh * 31 + name.charCodeAt(i)) >>> 0;
  return hsh % 360;
}

function initials(name) {
  const words = name.trim().split(/\s+/).filter(Boolean);
  return ((words[0]?.[0] || '?') + (words[1]?.[0] || '')).toUpperCase();
}

function isLocalPath(p) {
  return typeof p === 'string' && !/^(data|blob|https?):/i.test(p) && (p.startsWith('/') || /^[a-zA-Z]:[\\/]/.test(p));
}

function artSrc(p) {
  if (!p) return '';
  return isLocalPath(p) ? api.convertFileSrc(p) : p;
}

function gameArt(g) {
  return artSrc(g.headerCustom || g.header) || '';
}

/* Steam appid from a steam:// launch path or a header CDN URL, else null. */
function steamAppId(g) {
  if (!g) return null;
  const m = /^steam:\/\/rungameid\/(\d+)/i.exec(String(g.path || ''));
  if (m) return m[1];
  const m2 = /steam\/apps\/(\d+)\//i.exec(String(g.header || ''));
  return m2 ? m2[1] : null;
}

/* High-res banner for the detail modal: library_hero.jpg (1920w) instead of the 460w header. */
function steamHeroSrc(g) {
  if (!g || g.headerCustom) return '';
  const id = steamAppId(g);
  return id ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${id}/library_hero.jpg` : '';
}

/* Portrait capsule for shelf cards: library_600x900.jpg. */
function steamCapsuleSrc(g) {
  if (!g || g.headerCustom) return '';
  const id = steamAppId(g);
  return id ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${id}/library_600x900.jpg` : '';
}

function gameById(id) { return state.games.find((g) => g.id === id) || null; }
function folderById(id) { return state.folders.find((f) => f.id === id) || null; }

function folderLocked(f) { return !!(f && f.locked && f.pinCode && !ui.unlocked.has(f.id)); }
// Locked-folder games are private: hidden everywhere except inside the unlocked folder view.
function gameLocked(g) { const f = folderById(g.folder); return !!(f && f.locked && f.pinCode); }

/* ---------------- 4. Toasts ---------------- */

const TOAST_ICONS = { clip: 'film', record: 'rec', info: 'info', warn: 'warn' };
const TOAST_COLORS = { clip: 'var(--accent)', record: '#F0A93C', info: '#4A9EFF', warn: '#F0A93C' };

function toast({ kind = 'info', title, body = '', durationMs = 4200, action = null }) {
  const wrap = $('#toasts');
  while (wrap.children.length >= 3) wrap.firstChild.remove();
  const el = document.createElement('div');
  el.className = 'toast';
  const icon = ICONS[TOAST_ICONS[kind] || 'info'];
  el.innerHTML = `
    <span class="toast-disc" style="background:${TOAST_COLORS[kind] || TOAST_COLORS.info}">${icon}</span>
    <div style="flex:1;min-width:0">
      <div class="toast-title">${esc(title)}</div>
      ${body ? `<div class="toast-body">${esc(body)}</div>` : ''}
      ${action ? `<button class="toast-action">${esc(action.label)}</button>` : ''}
    </div>
    <button class="toast-x" aria-label="Dismiss">${ICONS.x}</button>
    <span class="toast-progress" style="background:${TOAST_COLORS[kind] || TOAST_COLORS.info};animation-duration:${Math.max(1200, durationMs)}ms"></span>`;
  const dismiss = () => { el.classList.add('out'); setTimeout(() => el.remove(), 210); };
  el.querySelector('.toast-x').addEventListener('click', dismiss);
  if (action) el.querySelector('.toast-action').addEventListener('click', () => { action.fn(); dismiss(); });
  wrap.appendChild(el);
  const timer = setTimeout(dismiss, Math.max(1200, durationMs));
  el.addEventListener('mouseenter', () => clearTimeout(timer), { once: true });
  return el;
}

/* ---------------- 5. Confirm dialog ---------------- */

let confirmResolve = null;

function askConfirm({ title, body = '', ok = 'Confirm', cancel = 'Cancel', danger = false, checkbox = null }) {
  return new Promise((resolve) => {
    confirmResolve = resolve;
    $('#confirmTitle').textContent = title;
    $('#confirmBody').textContent = body;
    const okBtn = $('#confirmOk');
    okBtn.textContent = ok;
    okBtn.className = 'btn ' + (danger ? 'danger' : 'primary');
    const row = $('#confirmCheckRow');
    if (checkbox) { row.hidden = false; $('#confirmCheckLabel').textContent = checkbox; $('#confirmCheck').checked = false; }
    else row.hidden = true;
    showModal('#confirmModal');
  });
}

function settleConfirm(result) {
  if (!confirmResolve) return;
  const checkbox = !$('#confirmCheckRow').hidden && $('#confirmCheck').checked;
  const r = confirmResolve; confirmResolve = null;
  hideModal('#confirmModal');
  r(result ? { ok: true, checkbox } : { ok: false, checkbox: false });
}

/* ---------------- 6. Sidebar ---------------- */

function visibleGames() {
  return state.games.filter((g) => !gameLocked(g) && !g.hidden);
}

function navLabel(nav) {
  if (nav === 'all') return 'All Games';
  if (nav === 'favorites') return 'Favorites';
  if (nav === 'clips') return 'Clip Gallery';
  if (nav === 'stats') return 'Library Stats';
  const f = folderById(nav);
  return f ? f.name : 'All Games';
}

function renderSidebar() {
  const vis = visibleGames();
  $('#countAll').textContent = vis.length || '';
  $('#countFav').textContent = vis.filter((g) => g.favorite).length || '';
  $('#countClips').textContent = state.clips.length || '';

  const folders = [...state.folders].sort((a, b) => (b.pin ? 1 : 0) - (a.pin ? 1 : 0) || a.name.localeCompare(b.name));
  $('#folderList').innerHTML = folders.map((f) => {
    const locked = folderLocked(f);
    const count = locked ? '' : state.games.filter((g) => g.folder === f.id && !g.hidden).length || '';
    return `
    <div class="nav-item folder-item ${locked ? 'locked' : ''} ${ui.nav === f.id ? 'active' : ''}" data-folder="${esc(f.id)}" role="button" tabindex="0" aria-label="${esc(f.name)}" title="${esc(f.name)}">
      <span class="dot" style="--c:${esc(f.color)}"></span>
      <span class="nav-text">${esc(f.name)}</span>
      ${locked ? `<span class="nav-ico lock-ico">${ICONS.lock}</span>` : ''}
      <span class="nav-count">${count}</span>
      <span class="folder-tools">
        <button class="icon-btn xs" data-ft="pin" title="${f.pin ? 'Unpin' : 'Pin to top'}" aria-label="Toggle pin">${ICONS.pin}</button>
        ${locked ? `<button class="icon-btn xs" data-ft="unlock" title="Unlock" aria-label="Unlock">${ICONS.unlock}</button>` : `<button class="icon-btn xs" data-ft="lock" title="Lock" aria-label="Lock now">${ICONS.lock}</button>`}
        <button class="icon-btn xs" data-ft="edit" title="Edit folder" aria-label="Edit folder">${ICONS.pencil}</button>
      </span>
    </div>`;
  }).join('');

  $$('.nav-item[data-nav]').forEach((el) => el.classList.toggle('active', el.dataset.nav === ui.nav));
}

/* ---------------- 7. Main render dispatch + topbar ---------------- */

function render() {
  renderSidebar();
  renderMain();
}

function renderMain() {
  const isLibrary = ui.nav === 'all' || ui.nav === 'favorites' || !!folderById(ui.nav);
  $('#libraryView').hidden = !isLibrary;
  $('#statsView').hidden = ui.nav !== 'stats';
  $('#clipsView').hidden = ui.nav !== 'clips';

  const lib = $('#libraryView');
  const randomOk = isLibrary;
  $('#randomBtn').hidden = !randomOk;
  $('#addGameBtn').hidden = !isLibrary;
  $('#searchInput').parentElement.hidden = !isLibrary;
  if (!isLibrary) $('#searchInput').value = '';
  if (!isLibrary) { $('#subbar').innerHTML = ''; $('#pagebar').hidden = true; }

  if (isLibrary) {
    renderLibrary();
  } else if (ui.nav === 'stats') {
    renderStats();
  } else {
    renderClips();
  }
}

function renderTopbar() {
  const title = navLabel(ui.nav);
  $('#viewTitle').textContent = title;
  const games = currentPool();
  const favs = games.filter((g) => g.favorite).length;
  const parts = [];
  if (ui.nav === 'stats') parts.push('Your library at a glance');
  else if (ui.nav === 'clips') parts.push(`${state.clips.length} clip${state.clips.length === 1 ? '' : 's'} saved`);
  else {
    parts.push(`${games.length} game${games.length === 1 ? '' : 's'}`);
    if (favs) parts.push(`${favs} favorite${favs === 1 ? '' : 's'}`);
    if (ui.search) parts.push(`matching “${ui.search}”`);
  }
  $('#viewSub').textContent = parts.join(' · ');
}

/* ---------------- 8. Library grid ---------------- */

function currentPool() {
  if (ui.nav === 'favorites') return visibleGames().filter((g) => g.favorite);
  const f = folderById(ui.nav);
  if (f) return state.games.filter((g) => g.folder === f.id && !g.hidden);
  return visibleGames();
}

function filteredPool() {
  let games = currentPool();
  const q = ui.search.trim().toLowerCase();
  if (q) games = games.filter((g) => g.name.toLowerCase().includes(q));
  return games;
}

function sortedGames(games) {
  const arr = [...games];
  const idx = (g) => state.games.indexOf(g);
  switch (state.sortBy) {
    case 'name-asc': arr.sort((a, b) => a.name.localeCompare(b.name)); break;
    case 'name-desc': arr.sort((a, b) => b.name.localeCompare(a.name)); break;
    case 'recent-added': arr.sort((a, b) => idx(b) - idx(a)); break;
    case 'oldest-added': arr.sort((a, b) => idx(a) - idx(b)); break;
    case 'last-played': arr.sort((a, b) => (b.lastPlayed || 0) - (a.lastPlayed || 0)); break;
    case 'most-played': arr.sort((a, b) => (b.playtime || 0) - (a.playtime || 0)); break;
    default: break; // custom — array order
  }
  if (state.sortBy !== 'custom') {
    arr.sort((a, b) => (b.favorite ? 1 : 0) - (a.favorite ? 1 : 0)); // stable: favorites float
  }
  return arr;
}

function pageSlice(list) {
  if (state.perPageAll) return { list, start: 0 };
  const size = state.perPage || 24;
  const pages = Math.max(1, Math.ceil(list.length / size));
  if (ui.page > pages) ui.page = pages;
  const start = (ui.page - 1) * size;
  return { list: list.slice(start, start + size), start };
}

function cardArtHtml(g) {
  const src = gameArt(g);
  if (state.layout === 'shelf') {
    const capsule = steamCapsuleSrc(g);
    if (capsule) return `<img src="${esc(capsule)}" data-capsule-fb="${esc(src)}" alt="" loading="lazy" draggable="false" />`;
  }
  if (src) return `<img src="${esc(src)}" alt="" loading="lazy" draggable="false" />`;
  const hue = g.color ? null : hashHue(g.name);
  const bg = g.color
    ? `background:linear-gradient(145deg, ${esc(g.color)}, color-mix(in srgb, ${esc(g.color)} 40%, #0a0a0e))`
    : `background:linear-gradient(145deg, hsl(${hue},42%,30%), hsl(${(hue + 40) % 360},45%,14%))`;
  return `<div class="art-fallback" style="${bg}">${esc(initials(g.name))}</div>`;
}

function cardHtml(g) {
  const sub = g.pathMissing ? 'Executable missing' : formatPlaytime(g.playtime);
  return `
  <article class="card ${ui.sel.has(g.id) ? 'sel' : ''}" data-id="${esc(g.id)}" tabindex="0" draggable="true" aria-label="${esc(g.name)}">
    <div class="card-art">
      ${cardArtHtml(g)}
      <div class="card-shade"></div>
      <button class="card-play" data-act="launch" title="Launch ${esc(g.name)}" aria-label="Launch ${esc(g.name)}">${ICONS.play}</button>
      ${g.pathMissing ? `<span class="card-warn" title="Executable missing on disk">${ICONS.warn}</span>` : ''}
      ${ui.running.has(g.path) ? '<span class="card-run" title="Running"></span>' : ''}
    </div>
    <button class="icon-btn card-fav ${g.favorite ? 'on' : ''}" data-act="fav" title="Favorite" aria-label="Toggle favorite">${ICONS.star}</button>
    <button class="icon-btn card-kebab" data-act="menu" title="More actions" aria-label="More actions">${ICONS.kebab}</button>
    <div class="card-meta">
      <div class="card-name" title="${esc(g.name)}">${esc(g.name)}</div>
      <div class="card-sub"><span class="sub-time${g.pathMissing ? ' sub-warn' : ''}">${esc(sub)}</span>${g.lastPlayed && !g.pathMissing ? `<span class="sub-when">· ${esc(relTime(g.lastPlayed))}</span>` : ''}</div>
    </div>
  </article>`;
}

function renderGrid() {
  const games = pageSlice(sortedGames(filteredPool())).list;
  const grid = $('#grid');
  grid.classList.toggle('list-layout', state.layout === 'list');
  grid.classList.toggle('shelf-layout', state.layout === 'shelf');
  grid.innerHTML = games.map(cardHtml).join('');
  // capsule → stored-art fallback (delegated per-image, no inline handlers)
  $$('img[data-capsule-fb]', grid).forEach((img) => {
    img.addEventListener('error', () => {
      const fb = img.dataset.capsuleFb;
      img.removeAttribute('data-capsule-fb');
      if (fb) img.src = fb;
      else img.removeAttribute('src');
    }, { once: true });
  });
  // shelf: fade art in once decoded — hides progressive-JPEG tearing mid-load
  if (state.layout === 'shelf') {
    $$('img', grid).forEach((img) => {
      if (img.complete && img.naturalWidth) img.classList.add('loaded');
      else img.addEventListener('load', () => img.classList.add('loaded'), { once: true });
    });
  }
  renderEmptyState(games);
  renderPagination();
}

function renderEmptyState(games) {
  const empty = $('#emptyState');
  if (games.length) { empty.hidden = true; return; }
  empty.hidden = false;
  let icon = 'gamepad', title = 'No games here yet', body = '', cta = '';
  if (ui.search) {
    icon = 'search'; title = 'Nothing matches';
    body = 'Try a different search.';
    cta = '<button class="btn ghost" id="emptyClearBtn">Clear search</button>';
  } else if (ui.nav === 'favorites') {
    icon = 'star'; title = 'No favorites yet';
    body = 'Star the games you keep coming back to and they will float to the top.';
  } else if (folderById(ui.nav)) {
    icon = 'folder'; title = 'Empty folder';
    body = 'Edit a game and assign it to this folder to organize your library.';
  } else {
    title = 'Your library is empty';
    body = 'Add a game manually, or point Muncher at your games folder and scan — Steam titles are detected automatically.';
    cta = '<button class="btn primary" id="emptyAddBtn">Add your first game</button>';
  }
  empty.innerHTML = `
    <div class="empty-ico">${ICONS[icon]}</div>
    <h3>${esc(title)}</h3>
    <p>${esc(body)}</p>
    ${cta}`;
  const clear = $('#emptyClearBtn');
  if (clear) clear.addEventListener('click', () => { ui.search = ''; $('#searchInput').value = ''; renderLibrary(); });
  const add = $('#emptyAddBtn');
  if (add) add.addEventListener('click', () => openEdit(null));
}

function renderPagination() {
  const bar = $('#pagebar');
  if (ui.nav === 'stats' || ui.nav === 'clips') { bar.hidden = true; return; }
  const all = sortedGames(filteredPool());
  const size = state.perPageAll ? all.length : (state.perPage || 24);
  const pages = state.perPageAll ? 1 : Math.max(1, Math.ceil(all.length / size));
  if (all.length === 0) { bar.hidden = true; return; }
  bar.hidden = false;
  const start = state.perPageAll ? 0 : (ui.page - 1) * size;
  const shown = all.slice(start, start + size).length;
  bar.innerHTML = `
    <span>Showing ${all.length ? start + 1 : 0}–${start + shown} of ${all.length}</span>
    <span class="pagebar-spacer"></span>
    <span class="dd-label">Per page
      <select id="perPageSelect" aria-label="Games per page">
        ${[12, 24, 48, 96].map((n) => `<option value="${n}" ${!state.perPageAll && state.perPage === n ? 'selected' : ''}>${n}</option>`).join('')}
        <option value="all" ${state.perPageAll ? 'selected' : ''}>All</option>
      </select>
    </span>
    <span class="page-nav">
      <button class="page-btn" id="pagePrev" aria-label="Previous page" ${ui.page <= 1 ? 'disabled' : ''}>‹</button>
      <span class="page-label">Page ${ui.page} of ${pages}</span>
      <button class="page-btn" id="pageNext" aria-label="Next page" ${ui.page >= pages ? 'disabled' : ''}>›</button>
    </span>`;
  enhanceSelect($('#perPageSelect'));
}

function renderSubbar() {
  const bar = $('#subbar');
  if (ui.nav !== 'all' && ui.nav !== 'favorites' && !folderById(ui.nav)) { bar.innerHTML = ''; return; }

  if (ui.sel.size) {
    bar.innerHTML = `
      <div class="bulkbar" role="toolbar" aria-label="Bulk actions">
        <span class="bulkbar-count">${ui.sel.size} selected</span>
        <span class="bulkbar-spacer"></span>
        <button class="btn ghost sm" id="bulkFav">${ICONS.star} Favorite all</button>
        <button class="btn ghost sm" id="bulkRemove">${ICONS.trash} Remove all</button>
        <button class="btn ghost sm" id="bulkClear">Clear</button>
      </div>`;
    return;
  }

  const sortOpts = [
    ['name-asc', 'Name (A–Z)'], ['name-desc', 'Name (Z–A)'], ['recent-added', 'Recently added'],
    ['oldest-added', 'Oldest added'], ['last-played', 'Recently played'], ['most-played', 'Most played'], ['custom', 'Custom order'],
  ].map(([v, l]) => `<option value="${v}" ${state.sortBy === v ? 'selected' : ''}>${l}</option>`).join('');
  bar.innerHTML = `
    <span class="subbar-spacer"></span>
    <span class="dd-label">Sort
      <select id="sortSelect" aria-label="Sort games">${sortOpts}</select>
    </span>`;
  enhanceSelect($('#sortSelect'));
}

function renderLibrary() {
  renderTopbar();
  renderSubbar();
  renderGrid();
}

/* --- selection --- */

function clearSelection() {
  if (!ui.sel.size) return false;
  ui.sel.clear(); ui.anchor = null;
  renderGrid(); renderSubbar();
  return true;
}

function toggleSelect(id) {
  ui.sel.has(id) ? ui.sel.delete(id) : ui.sel.add(id);
  ui.anchor = id;
  renderGrid(); renderSubbar();
}

function rangeSelect(fromId, toId) {
  const list = sortedGames(filteredPool());
  const a = list.findIndex((g) => g.id === fromId);
  const b = list.findIndex((g) => g.id === toId);
  if (a < 0 || b < 0) return;
  ui.sel = new Set(list.slice(Math.min(a, b), Math.max(a, b) + 1).map((g) => g.id));
  renderGrid(); renderSubbar();
}

function selectAllVisible() {
  const list = pageSlice(sortedGames(filteredPool())).list;
  ui.sel = new Set(list.map((g) => g.id));
  renderGrid(); renderSubbar();
}

/* --- card actions --- */

async function launchGame(g) {
  if (g.pathMissing) return;
  try {
    await api.invoke('launch_game', { path: g.path });
  } catch (e) {
    toast({ kind: 'warn', title: `Could not launch ${g.name}`, body: String(e.message || e).replace(/^.*?error/i, '').trim() || 'Launch failed' });
  }
}

async function toggleFavorite(g) {
  g.favorite = !g.favorite;
  persist();
  renderGrid(); renderSidebar(); renderTopbar();
  if (!$('#detailModal').hidden && ui.detailId === g.id) openDetail(g.id, true);
}

async function deleteGames(ids, alsoFolder) {
  const removed = [];
  for (const id of ids) {
    const idx = state.games.findIndex((g) => g.id === id);
    if (idx >= 0) {
      const g = state.games[idx];
      if (alsoFolder && g.folderPath) { try { await api.invoke('delete_game_folder', { path: g.folderPath }); } catch (_) {} }
      removed.push({ g, idx });
      state.games.splice(idx, 1);
    }
  }
  ui.sel.clear();
  persist(); render();
  if (!removed.length) return;
  const names = removed.map((r) => r.g.name).join(', ');
  toast({
    kind: 'info', title: `Removed ${removed.length === 1 ? removed[0].g.name : removed.length + ' games'}`,
    body: removed.length === 1 ? 'Removed from your library.' : '', durationMs: 6000,
    action: {
      label: 'Undo',
      fn: () => {
        removed.sort((a, b) => a.idx - b.idx).forEach(({ g, idx }) => state.games.splice(Math.min(idx, state.games.length), 0, g));
        persist(); render();
      },
    },
  });
  void names;
}

function hideGame(id) {
  const g = gameById(id);
  if (!g) return;
  g.hidden = true;
  ui.sel.delete(id);
  if (ui.detailId === id) closeDetail();
  if (ui.editingId === id) { ui.editingId = null; hideModal('#editModal'); }
  persist();
  render();
  toast({ kind: 'info', title: 'Game hidden', body: 'Restore it any time in Settings → Library.' });
}

/* --- drag reorder --- */

let dragId = null;

function onDragStart(e) {
  const card = e.target.closest('.card');
  if (!card) return;
  if (state.sortBy !== 'custom') {
    state.sortBy = 'custom';
    persist();
    toast({ kind: 'info', title: 'Switched to custom order', body: 'Drag cards to arrange your library.', durationMs: 2600 });
    setTimeout(() => renderSubbar(), 0);
  }
  dragId = card.dataset.id;
  card.classList.add('dragging');
  if (e.dataTransfer) { e.dataTransfer.effectAllowed = 'move'; try { e.dataTransfer.setData('text/plain', dragId); } catch (_) {} }
}

function onDragOver(e) {
  if (!dragId) return;
  e.preventDefault();
  const card = e.target.closest('.card');
  $$('.card.drop-before, .card.drop-after').forEach((c) => c.classList.remove('drop-before', 'drop-after'));
  if (!card || card.dataset.id === dragId) return;
  const r = card.getBoundingClientRect();
  const after = e.clientX > r.left + r.width / 2;
  card.classList.add(after ? 'drop-after' : 'drop-before');
}

function onDrop(e) {
  if (!dragId) return;
  e.preventDefault();
  const card = e.target.closest('.card');
  const targetId = card && card.dataset.id;
  const indicator = card && (card.classList.contains('drop-after') ? 'after' : 'before');
  if (targetId && targetId !== dragId) moveGame(dragId, targetId, indicator === 'before');
  cleanupDrag();
  persist(); renderGrid();
}

function onDragEnd() { cleanupDrag(); renderGrid(); }

function cleanupDrag() {
  dragId = null;
  $$('.card').forEach((c) => c.classList.remove('dragging', 'drop-before', 'drop-after'));
}

function moveGame(id, targetId, before) {
  const arr = state.games;
  const from = arr.findIndex((g) => g.id === id);
  if (from < 0) return;
  const [g] = arr.splice(from, 1);
  let ti = arr.findIndex((t) => t.id === targetId);
  if (ti < 0) { arr.splice(from, 0, g); return; }
  arr.splice(before ? ti : ti + 1, 0, g);
}

/* --- grid event delegation --- */

function onGridClick(e) {
  const actBtn = e.target.closest('[data-act]');
  const card = e.target.closest('.card');
  if (!card) return;
  const id = card.dataset.id;
  const g = gameById(id);
  if (!g) return;

  if (actBtn) {
    e.stopPropagation();
    if (actBtn.dataset.act === 'launch') launchGame(g);
    else if (actBtn.dataset.act === 'fav') toggleFavorite(g);
    else if (actBtn.dataset.act === 'menu') {
      const r = actBtn.getBoundingClientRect();
      openMenu(r.left - 140, r.bottom + 6, [
        { label: 'Edit', icon: 'pencil', fn: () => openEdit(g.id) },
        { label: 'Open folder', icon: 'folder', fn: () => api.invoke('open_folder', { path: g.folderPath || g.path }).catch(() => {}) },
        { label: 'Hide from library', icon: 'eye-off', fn: () => hideGame(g.id) },
        { sep: true },
        { label: 'Delete', icon: 'trash', danger: true, fn: () => confirmDelete(g) },
      ]);
    }
    return;
  }

  if (e.ctrlKey || e.metaKey) toggleSelect(id);
  else if (e.shiftKey && ui.anchor) rangeSelect(ui.anchor, id);
  else if (ui.sel.size) { ui.sel = new Set([id]); ui.anchor = id; renderGrid(); renderSubbar(); }
  else openDetail(id);
}

function confirmDelete(g) {
  askConfirm({
    title: `Delete ${g.name}?`,
    body: 'This removes the game from your Muncher library. You can undo for a few seconds.',
    ok: 'Delete', danger: true,
    checkbox: 'Also delete the game folder from disk',
  }).then(({ ok, checkbox }) => { if (ok) deleteGames([g.id], checkbox); });
}

/* ---------------- 9. Detail modal ---------------- */

ui.detailId = null;

function chipHtml(html, cls = '') { return `<span class="d-chip ${cls}">${html}</span>`; }

function openDetail(id, keepOpen = false) {
  const g = gameById(id);
  if (!g) return;
  ui.detailId = id;

  const art = gameArt(g);
  const hero = steamHeroSrc(g);
  const want = hero || art;
  const banner = $('#detailBanner');
  const img = $('#detailBannerImg');
  banner.dataset.initials = initials(g.name);
  img.onload = () => banner.classList.remove('no-art');
  img.onerror = () => {
    // library_hero failed → fall back to stored art, then to the initials tile
    if (hero && img.dataset.art === hero && art) { img.dataset.art = art; img.src = art; }
    else { img.dataset.art = ''; img.removeAttribute('src'); banner.classList.add('no-art'); }
  };
  if (want) {
    if (img.dataset.art === want && img.complete && img.naturalWidth) banner.classList.remove('no-art');
    else { banner.classList.add('no-art'); img.dataset.art = want; img.src = want; }
  } else { img.dataset.art = ''; img.removeAttribute('src'); banner.classList.add('no-art'); }

  $('#detailName').textContent = g.name;
  const launch = $('#detailLaunch');
  launch.disabled = !!g.pathMissing;
  launch.innerHTML = ICONS.play + (g.pathMissing ? 'Missing' : ui.running.has(g.path) ? 'Running' : 'Launch');
  $('#detailFav').innerHTML = ICONS.star;
  $('#detailFav').classList.toggle('on', !!g.favorite);
  $('#detailFav').title = g.favorite ? 'Unfavorite' : 'Favorite';

  const overlay = [];
  const f = folderById(g.folder);
  if (f) overlay.push(chipHtml(`<span class="dot" style="--c:${esc(f.color)}"></span>${esc(f.name)}`, 'on-art'));
  if (g.pathMissing) overlay.push(chipHtml(`${ICONS.warn} Executable missing`, 'warn on-art'));
  $('#detailBannerChips').innerHTML = overlay.join('');

  const chips = [];
  chips.push(chipHtml(`${ICONS.clock} ${esc(formatPlaytime(g.playtime))}`));
  if (g.lastPlayed) chips.push(chipHtml('Played ' + esc(relTime(g.lastPlayed))));
  if (ui.running.has(g.path)) chips.push(chipHtml('Running now', 'accent'));
  $('#detailChips').innerHTML = chips.join('');

  const notes = $('#detailNotes');
  notes.value = g.notes || '';
  notes.oninput = () => {
    clearTimeout(ui.notesTimer);
    ui.notesTimer = setTimeout(() => {
      const cur = gameById(id);
      if (cur) { cur.notes = notes.value; persist(); }
    }, 600);
  };

  const sessions = [...(g.sessions || [])].sort((a, b) => b.start - a.start).slice(0, 10);
  $('#sessCount').textContent = (g.sessions && g.sessions.length) ? String(g.sessions.length) : '';
  $('#detailSessions').innerHTML = sessions.length
    ? sessions.map((s) => `<li><span>${esc(shortDate(s.start))} · ${esc(relTime(s.start))}</span><span class="s-dur">${esc(formatPlaytime(s.seconds))}</span></li>`).join('')
    : '<li class="session-empty">No sessions recorded yet. Launch the game to start tracking.</li>';

  if (!keepOpen) showModal('#detailModal');
  else $('#detailModal').classList.add('show');
}

function closeDetail() {
  clearTimeout(ui.notesTimer);
  hideModal('#detailModal');
  ui.detailId = null;
}

function bindDetail() {
  $('#detailLaunch').addEventListener('click', () => { const g = gameById(ui.detailId); if (g) launchGame(g); });
  $('#detailFav').addEventListener('click', () => { const g = gameById(ui.detailId); if (g) toggleFavorite(g); });
  $('#detailEdit').addEventListener('click', () => { const g = gameById(ui.detailId); if (g) { closeDetail(); openEdit(g.id); } });
  $('#detailHide').addEventListener('click', () => { const id = ui.detailId; if (id) hideGame(id); });
  $('#detailDelete').addEventListener('click', () => { const g = gameById(ui.detailId); if (g) { closeDetail(); confirmDelete(g); } });
}

/* ---------------- 10. Add/Edit modal + crop ---------------- */

function openEdit(id) {
  ui.editingId = id;
  const g = id ? gameById(id) : null;
  $('#editTitle').textContent = g ? 'Edit game' : 'Add game';
  $('#editName').value = g ? g.name : '';
  $('#editPath').value = g ? g.path : '';
  $('#editPath').title = $('#editPath').value;
  ui.cropImg = null;
  ui.cropZoom = 1;
  ui.cropPan = { x: 0, y: 0 };
  updateArtPreview();
  showModal('#editModal');
  setTimeout(() => $('#editName').focus(), 60);
}

function effectivePreviewArt() {
  return ui.cropImg || (ui.editingId ? gameArt(gameById(ui.editingId) || {}) : '');
}

function updateArtPreview() {
  const src = effectivePreviewArt();
  const el = $('#artPreview');
  if (src) { el.style.backgroundImage = `url("${src.replace(/"/g, '\\"')}")`; el.textContent = ''; }
  else { el.style.backgroundImage = ''; el.textContent = 'No artwork'; }
  setupCrop(src && ui.cropImg ? src : null);
}

function setupCrop(src) {
  const box = $('#cropBox');
  if (!src) { box.hidden = true; return; }
  box.hidden = false;
  const img = $('#cropImg');
  img.crossOrigin = 'anonymous';
  img.onload = () => {
    ui.cropNatural = { w: img.naturalWidth, h: img.naturalHeight };
    ui.cropZoom = 1;
    ui.cropPan = { x: 0, y: 0 };
    $('#cropZoom').value = '1';
    applyCropTransform();
  };
  img.src = src;
}

function applyCropTransform() {
  const img = $('#cropImg');
  img.style.transform = `translate(-50%, -50%) translate(${ui.cropPan.x}px, ${ui.cropPan.y}px) scale(${ui.cropZoom})`;
  $('#cropZoomVal').textContent = ui.cropZoom.toFixed(1) + '×';
}

function clampPan() {
  const stage = $('#cropStage').getBoundingClientRect();
  const n = ui.cropNatural;
  if (!n || !stage.width) return;
  const fit = Math.max(stage.width / n.w, stage.height / n.h);
  const dw = n.w * fit * ui.cropZoom;
  const dh = n.h * fit * ui.cropZoom;
  const maxX = Math.max(0, (dw - stage.width) / 2);
  const maxY = Math.max(0, (dh - stage.height) / 2);
  ui.cropPan.x = Math.min(maxX, Math.max(-maxX, ui.cropPan.x));
  ui.cropPan.y = Math.min(maxY, Math.max(-maxY, ui.cropPan.y));
}

function flattenCrop() {
  /* Returns a JPEG data URL (q 0.92) at 920x430, or null if nothing to flatten. */
  const src = ui.cropImg;
  if (!src) return Promise.resolve(null);
  return new Promise((resolve) => {
    const img = new Image();
    if (!src.startsWith('data:')) img.crossOrigin = 'anonymous';
    img.onload = () => {
      try {
        const stage = $('#cropStage').getBoundingClientRect();
        const zoom = ui.cropZoom;
        const fit = Math.max(stage.width / img.naturalWidth, stage.height / img.naturalHeight);
        const s = fit * zoom;
        const dw = img.naturalWidth * s;
        const tlx = stage.width / 2 + ui.cropPan.x - dw / 2;
        const tly = stage.height / 2 + ui.cropPan.y - (img.naturalHeight * s) / 2;
        const sx = -tlx / s, sy = -tly / s;
        const c = document.createElement('canvas');
        c.width = 920; c.height = 430;
        c.getContext('2d').drawImage(img, sx, sy, stage.width / s, stage.height / s, 0, 0, 920, 430);
        resolve(c.toDataURL('image/jpeg', 0.92));
      } catch (_) { resolve(src); } // tainted canvas (mock/CORS) — keep URL as-is
    };
    img.onerror = () => resolve(null);
    img.src = src;
  });
}

async function saveEdit() {
  const name = $('#editName').value.trim();
  const path = $('#editPath').value.trim();
  if (!name) { $('#editName').focus(); toast({ kind: 'warn', title: 'Name required', body: 'Give the game a name first.' }); return; }
  if (!path) { $('#editPath').focus(); toast({ kind: 'warn', title: 'Executable path required', body: 'Point Muncher at the game .exe.' }); return; }

  const flat = await flattenCrop();

  if (ui.editingId) {
    const g = gameById(ui.editingId);
    if (!g) return;
    g.name = name; g.path = path; // tags stay untouched in the model (UI retired)
    if (ui.cropImg) g.headerCustom = flat;         // new candidate chosen
    else if (ui.artReset) g.headerCustom = null;   // Reset pressed
  } else {
    state.games.push({
      id: uid(), name, path, folderPath: null, header: null, headerCustom: flat,
      folder: '', playtime: 0, tags: [], favorite: false, notes: '', sessions: [],
    });
  }
  ui.artReset = false;
  persist(); hideModal('#editModal'); render();
}

function bindEdit() {
  $('#editBrowse').addEventListener('click', async () => {
    const p = await api.invoke('pick_exe').catch(() => null);
    if (p) { const inp = $('#editPath'); inp.value = p; inp.title = p; }
  });

  $('#artFetchBtn').addEventListener('click', async () => {
    const name = $('#editName').value.trim();
    if (!name) { toast({ kind: 'warn', title: 'Enter a name first', body: 'Art is fetched by game name.' }); return; }
    const url = await api.invoke('fetch_game_banner', { name }).catch(() => '');
    if (!url) { toast({ kind: 'warn', title: 'No art found', body: `Nothing on Steam for “${name}”.` }); return; }
    ui.cropImg = url; ui.artReset = false; updateArtPreview();
  });

  $('#artHeaderBtn').addEventListener('click', async () => {
    const name = $('#editName').value.trim();
    if (!name) return;
    const url = await api.invoke('fetch_game_header', { name }).catch(() => '');
    if (!url) { toast({ kind: 'warn', title: 'No header found', body: `Nothing on Steam for “${name}”.` }); return; }
    ui.cropImg = url; ui.artReset = false; updateArtPreview();
  });

  $('#artUploadBtn').addEventListener('click', async () => {
    const url = await api.invoke('pick_image').catch(() => null);
    if (!url) return;
    ui.cropImg = url; ui.artReset = false; updateArtPreview();
  });

  $('#artResetBtn').addEventListener('click', () => {
    ui.cropImg = null; ui.artReset = true;
    updateArtPreview();
  });

  $('#editSave').addEventListener('click', saveEdit);
  $('#editPath').addEventListener('input', (e) => { e.target.title = e.target.value; });
  $('#editPath').addEventListener('keydown', (e) => { if (e.key === 'Enter') saveEdit(); });

  $('#cropZoom').addEventListener('input', (e) => { ui.cropZoom = parseFloat(e.target.value); clampPan(); applyCropTransform(); });
  $('#cropCenter').addEventListener('click', () => { ui.cropPan = { x: 0, y: 0 }; applyCropTransform(); });

  const stage = $('#cropStage');
  let dragging = null;
  stage.addEventListener('pointerdown', (e) => {
    if ($('#cropBox').hidden) return;
    dragging = { x: e.clientX, y: e.clientY, px: ui.cropPan.x, py: ui.cropPan.y };
    stage.setPointerCapture(e.pointerId);
  });
  stage.addEventListener('pointermove', (e) => {
    if (!dragging) return;
    ui.cropPan.x = dragging.px + (e.clientX - dragging.x);
    ui.cropPan.y = dragging.py + (e.clientY - dragging.y);
    clampPan(); applyCropTransform();
  });
  stage.addEventListener('pointerup', () => { dragging = null; });
  stage.addEventListener('pointercancel', () => { dragging = null; });
}

/* ---------------- 11. Folders + PIN ---------------- */

const FOLDER_COLORS = DEFAULT_ACCENTS;
let editingFolderId = null;

function openFolderModal(id) {
  editingFolderId = id || null;
  const f = id ? folderById(id) : null;
  $('#folderTitle').textContent = f ? 'Edit folder' : 'New folder';
  $('#folderName').value = f ? f.name : '';
  $('#folderPin').checked = !!(f && f.pin);
  $('#folderLock').checked = !!(f && f.locked);
  $('#folderPinCode').value = (f && f.pinCode) || '';
  $('#pinField').hidden = !(f && f.locked);
  renderColorSwatches($('#folderColors'), f ? f.color : FOLDER_COLORS[0], (c) => {}, FOLDER_COLORS);
  showModal('#folderModal');
  setTimeout(() => $('#folderName').focus(), 60);
}

function renderColorSwatches(container, selected, onPick, palette) {
  const customOn = /^#[0-9a-f]{6}$/i.test(selected) && !palette.includes(selected);
  container.innerHTML =
    palette.map((c) => `<button class="swatch ${c === selected ? 'on' : ''}" style="background:${c};--c:${c}" data-c="${c}" title="${c}" aria-label="Color ${c}"></button>`).join('') +
    `<input type="color" class="swatch-custom${customOn ? ' on' : ''}" style="${customOn ? `--c:${selected}` : ''}" value="${customOn ? selected : '#E5484D'}" title="Custom color" aria-label="Custom color" /><span class="swatch-custom-label">Custom</span>`;
  const pick = (c) => { renderColorSwatches(container, c, onPick, palette); onPick(c); };
  $$('.swatch', container).forEach((b) => b.addEventListener('click', () => pick(b.dataset.c)));
  $('input.swatch-custom', container).addEventListener('input', (e) => pick(e.target.value));
}

function saveFolder() {
  const name = $('#folderName').value.trim();
  if (!name) { $('#folderName').focus(); return; }
  const colorEl = $('#folderColors .swatch.on');
  const color = colorEl ? colorEl.dataset.c : ($('#folderColors input.swatch-custom').value || FOLDER_COLORS[0]);
  const locked = $('#folderLock').checked;
  const pinCode = $('#folderPinCode').value.trim();
  if (locked && !pinCode) { $('#folderPinCode').focus(); toast({ kind: 'warn', title: 'PIN required', body: 'Set a PIN code to lock this folder.' }); return; }

  if (editingFolderId) {
    const f = folderById(editingFolderId);
    if (f) { f.name = name; f.color = color; f.pin = $('#folderPin').checked; f.locked = locked; f.pinCode = pinCode; }
  } else {
    state.folders.push({ id: uid(), name, color, pin: $('#folderPin').checked, locked, pinCode });
  }
  persist(); hideModal('#folderModal'); render();
}

let unlockTarget = null;

function openUnlock(folderId) {
  unlockTarget = folderId;
  const f = folderById(folderId);
  $('#unlockSub').textContent = `Enter the PIN to reveal “${f ? f.name : ''}”.`;
  $('#unlockPin').value = '';
  $('#unlockError').hidden = true;
  showModal('#unlockModal');
  setTimeout(() => $('#unlockPin').focus(), 60);
}

function tryUnlock() {
  const f = folderById(unlockTarget);
  if (f && $('#unlockPin').value === f.pinCode) {
    ui.unlocked.add(f.id);
    hideModal('#unlockModal');
    ui.nav = f.id; ui.page = 1;
    render();
  } else {
    $('#unlockError').hidden = false;
    const modal = $('#unlockModal .modal');
    modal.classList.remove('shake'); void modal.offsetWidth; modal.classList.add('shake');
    $('#unlockPin').select();
  }
}

function bindFolders() {
  $('#newFolderBtn').addEventListener('click', () => openFolderModal(null));
  $('#folderSave').addEventListener('click', saveFolder);
  $('#folderLock').addEventListener('change', (e) => { $('#pinField').hidden = !e.target.checked; });
  $('#unlockGo').addEventListener('click', tryUnlock);
  $('#unlockPin').addEventListener('keydown', (e) => { if (e.key === 'Enter') tryUnlock(); });

  $('#folderList').addEventListener('click', (e) => {
    const row = e.target.closest('[data-folder]');
    if (!row) return;
    const id = row.dataset.folder;
    const tool = e.target.closest('[data-ft]');
    const f = folderById(id);
    if (!f) return;
    if (tool) {
      e.stopPropagation();
      const ft = tool.dataset.ft;
      if (ft === 'pin') { f.pin = !f.pin; persist(); renderSidebar(); }
      else if (ft === 'edit') openFolderModal(id);
      else if (ft === 'unlock') openUnlock(id);
      else if (ft === 'lock') { ui.unlocked.delete(id); if (ui.nav === id) ui.nav = 'all'; render(); }
      return;
    }
    if (folderLocked(f)) { openUnlock(id); return; }
    ui.nav = id; ui.page = 1; ui.sel.clear();
    render();
  });
}

/* ---------------- 12. Stats view ---------------- */

function statPool() {
  return visibleGames().filter((g) => !g.pathMissing);
}

function weekStart(ts) {
  const d = new Date(ts);
  const day = (d.getDay() + 6) % 7; // Monday = 0
  d.setHours(0, 0, 0, 0);
  d.setDate(d.getDate() - day);
  return d.getTime();
}

function renderStats() {
  const pool = statPool();
  const totalPlay = pool.reduce((s, g) => s + (g.playtime || 0), 0);
  const most = pool.reduce((m, g) => ((g.playtime || 0) > (m?.playtime || 0) ? g : m), null);
  const never = pool.filter((g) => !g.playtime).length;

  const w0 = weekStart(Date.now());
  const sumWeek = (ws) => pool.reduce((s, g) => s + (g.sessions || []).filter((x) => weekStart(x.start) === ws).reduce((a, b) => a + b.seconds, 0), 0);
  const thisW = sumWeek(w0), lastW = sumWeek(w0 - 7 * 86400000);
  const delta = lastW ? Math.round(((thisW - lastW) / lastW) * 100) : thisW ? 100 : 0;

  let longest = null;
  for (const g of pool) for (const s of g.sessions || []) {
    if (!longest || s.seconds > longest.seconds) longest = { ...s, game: g.name };
  }

  const tiles = [
    { label: 'Total games', value: pool.length, sub: `${state.folders.length} folders` },
    { label: 'Total playtime', value: formatPlaytime(totalPlay), sub: 'all time' },
    { label: 'Most played', value: most ? esc(most.name) : '—', sub: most ? formatPlaytime(most.playtime) : '' },
    { label: 'This week vs last', value: `${delta >= 0 ? '+' : ''}${delta}%`, sub: `${formatPlaytime(thisW)} this week`, cls: delta >= 0 ? 'up' : '' },
    { label: 'Never played', value: never, sub: 'games waiting' },
    { label: 'Longest session', value: longest ? formatPlaytime(longest.seconds) : '—', sub: longest ? `${longest.game} · ${shortDate(longest.start)}` : '' },
  ];

  const weeks = [];
  for (let i = 7; i >= 0; i--) {
    const ws = w0 - i * 7 * 86400000;
    weeks.push({ ws, secs: sumWeek(ws) });
  }
  const maxWeek = Math.max(1, ...weeks.map((w) => w.secs));
  const anyWeek = weeks.some((w) => w.secs > 0);

  const top = [...pool].sort((a, b) => (b.playtime || 0) - (a.playtime || 0)).slice(0, 5);
  const topMax = Math.max(1, ...(top.map((g) => g.playtime || 0)));

  $('#statsView').innerHTML = `
    <div class="stats-wrap">
      <div class="stats-tiles">
        ${tiles.map((t) => `
          <div class="stat-tile">
            <div class="stat-label">${t.label}</div>
            <div class="stat-value">${t.value}</div>
            <div class="stat-sub ${t.cls || ''}">${esc(t.sub)}</div>
          </div>`).join('')}
      </div>
      <div class="stats-panels">
        <div class="stats-panel">
          <h3>Playtime — last 8 weeks</h3>
          ${anyWeek ? `<div class="trend">
            ${weeks.map((w) => `
              <div class="trend-col">
                <div class="trend-bar" style="height:${Math.max(2, Math.round((w.secs / maxWeek) * 100))}%" title="${esc(shortDate(w.ws))} — ${esc(formatPlaytime(w.secs))}"></div>
                <span class="trend-label">${esc(shortDate(w.ws))}</span>
              </div>`).join('')}
          </div>` : '<div class="trend trend-empty"><span>No playtime in the last 8 weeks.</span></div>'}
        </div>
        <div class="stats-panel">
          <h3>Top 5 games</h3>
          <div class="topbar-row">
            ${top.length ? top.map((g) => `
              <div class="topbar-game">
                <div class="topbar-game-head">
                  <span class="topbar-game-name">${esc(g.name)}</span>
                  <span class="topbar-game-time">${esc(formatPlaytime(g.playtime))}</span>
                </div>
                <div class="topbar-track"><div class="topbar-fill" style="width:${Math.round(((g.playtime || 0) / topMax) * 100)}%"></div></div>
              </div>`).join('') : '<span class="session-empty">Play something to fill this in.</span>'}
          </div>
        </div>
      </div>
    </div>`;
  renderTopbar();
}

/* ---------------- 13. Clips view ---------------- */

function fmtDur(s) {
  const m = Math.floor(s / 60), sec = Math.round(s % 60);
  return m ? `${m}:${String(sec).padStart(2, '0')}` : `0:${String(sec).padStart(2, '0')}`;
}

/* Grid thumbnails: clip path -> asset URL, cached so re-renders never
   re-invoke the backend for already-generated thumbs. */
const clipThumbCache = new Map();

function loadClipThumbs() {
  for (const card of document.querySelectorAll('#clipsView .clip-card[data-path]')) {
    const img = card.querySelector('img.clip-thumb-img');
    if (!img) continue;
    const path = card.dataset.path;
    const apply = (url) => {
      if (!card.isConnected) return; // re-rendered or clip deleted mid-flight
      img.addEventListener('load', () => img.classList.add('is-loaded'), { once: true });
      img.addEventListener('error', () => img.removeAttribute('src'), { once: true });
      img.src = url;
    };
    const cached = clipThumbCache.get(path);
    if (cached) { apply(cached); continue; }
    api.invoke('clip_thumbnail', { path })
      .then((p) => {
        const url = api.convertFileSrc(p);
        clipThumbCache.set(path, url);
        apply(url);
      })
      .catch(() => {}); // ffmpeg missing or clip deleted — keep the film placeholder
  }
}

function renderClips() {
  const clips = state.clips || [];
  const isGrid = state.clipViewMode !== 'list';
  $('#clipsView').innerHTML = `
    <div class="clips-head">
      <div class="clips-head-actions" style="margin-left:auto">
        <div class="view-toggle" role="group" aria-label="Clip view mode">
          <button data-vm="grid" class="${isGrid ? 'active' : ''}" title="Grid view" aria-label="Grid view">${ICONS.grid}</button>
          <button data-vm="list" class="${!isGrid ? 'active' : ''}" title="List view" aria-label="List view">${ICONS.list}</button>
        </div>
        <button class="btn ghost" id="openClipsDirBtn">${ICONS.folder} Open folder</button>
      </div>
    </div>
    ${clips.length === 0 ? `
      <div class="empty">
        <div class="empty-ico">${ICONS.film}</div>
        <h3>No clips yet</h3>
        <p>Enable the instant replay buffer in Settings and save moments with the clip hotkey while you play.</p>
        <button class="btn primary" id="clipsEmptySettings">Open Settings → Clips</button>
      </div>`
    : isGrid ? `
      <div class="clips-grid">
        ${clips.map((c) => `
          <div class="clip-card" data-path="${esc(c.path)}" tabindex="0" role="button" aria-label="Play ${esc(c.name)}">
            <div class="clip-thumb"><img class="clip-thumb-img" alt="">${ICONS.film}
              <span class="clip-duration">${esc(fmtDur(c.duration))}</span>
              <div class="clip-hover-actions">
                <button class="icon-btn" data-cact="play" title="Play clip" aria-label="Play clip">${ICONS.play}</button>
                <button class="icon-btn danger-hover" data-cact="delete" title="Delete clip" aria-label="Delete clip">${ICONS.trash}</button>
              </div>
            </div>
            <div class="clip-meta">
              <div class="clip-name" title="${esc(c.name)}">${esc(c.name)}</div>
              <div class="clip-game">${esc(c.gameName)}</div>
            </div>
          </div>`).join('')}
      </div>`
    : `
      <div class="clips-list">
        ${clips.map((c) => `
          <div class="clip-row" data-path="${esc(c.path)}" tabindex="0" role="button" aria-label="Play ${esc(c.name)}">
            <span class="clip-row-ico">${ICONS.film}</span>
            <span class="clip-row-name" title="${esc(c.name)}">${esc(c.name)}</span>
            <span class="clip-row-game">${esc(c.gameName)}</span>
            <span class="clip-row-dur">${esc(fmtDur(c.duration))}</span>
            <span class="clip-row-actions">
              <button class="icon-btn" data-cact="play" title="Play" aria-label="Play">${ICONS.play}</button>
              <button class="icon-btn danger-hover" data-cact="delete" title="Delete" aria-label="Delete">${ICONS.trash}</button>
            </span>
          </div>`).join('')}
      </div>`}`;
  if (isGrid) loadClipThumbs();
  renderTopbar();
}

async function refreshClips() {
  try { state.clips = await api.invoke('get_clips') || []; } catch (_) {}
  if (ui.nav === 'clips') renderClips();
  renderSidebar();
}

function bindClips() {
  $('#clipsView').addEventListener('click', async (e) => {
    const vm = e.target.closest('[data-vm]');
    if (vm) {
      state.clipViewMode = vm.dataset.vm;
      persist(); renderClips(); return;
    }
    if (e.target.closest('#openClipsDirBtn')) { api.invoke('open_clips_folder').catch(() => {}); return; }
    if (e.target.closest('#clipsEmptySettings')) { openSettings('clips'); return; }

    const act = e.target.closest('[data-cact]');
    const row = e.target.closest('[data-path]');
    if (!row) return;
    const path = row.dataset.path;
    const clip = (state.clips || []).find((c) => c.path === path);
    if (act) {
      e.stopPropagation();
      if (act.dataset.cact === 'play') { api.invoke('play_clip', { path }).catch((err) => toast({ kind: 'warn', title: 'Playback failed', body: String(err.message || err) })); return; }
      if (act.dataset.cact === 'delete') {
        const { ok } = await askConfirm({ title: 'Delete this clip?', body: clip ? clip.name : path, ok: 'Delete', danger: true });
        if (ok) {
          await api.invoke('delete_clip', { path }).catch((err) => toast({ kind: 'warn', title: 'Delete failed', body: String(err.message || err) }));
          refreshClips();
        }
        return;
      }
    }
    api.invoke('play_clip', { path }).catch((err) => toast({ kind: 'warn', title: 'Playback failed', body: String(err.message || err) }));
  });
  $('#clipsView').addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    const row = e.target.closest('[data-path]');
    if (row) api.invoke('play_clip', { path: row.dataset.path }).catch(() => {});
  });
}

/* ---------------- Modal helpers ---------------- */

const MODAL_STACK = [];

function showModal(sel) {
  const el = typeof sel === 'string' ? $(sel) : sel;
  if (!el) return;
  if (!MODAL_STACK.includes(el)) MODAL_STACK.push(el);
  el.hidden = false;
  const focusable = el.querySelector('input, textarea, select, button:not(.modal-x)');
  if (focusable && !el.querySelector('textarea')) setTimeout(() => { try { focusable.focus(); } catch (_) {} }, 40);
}

function hideModal(sel) {
  const el = typeof sel === 'string' ? $(sel) : sel;
  if (!el) return;
  el.hidden = true;
  const i = MODAL_STACK.indexOf(el);
  if (i >= 0) MODAL_STACK.splice(i, 1);
}

function topModal() { return MODAL_STACK[MODAL_STACK.length - 1] || null; }

/* ---------------- 14. Settings modal ---------------- */

function openSettings(tab) {
  ui.settingsTab = tab || 'general';
  renderSettings();
  showModal('#settingsModal');
}

function renderSettings() {
  $$('.settings-tab').forEach((t) => t.classList.toggle('active', t.dataset.tab === ui.settingsTab));
  $$('.settings-pane').forEach((p) => p.classList.toggle('active', p.dataset.pane === ui.settingsTab));

  renderColorSwatches($('#accentSwatches'), state.accentColor || '#E5484D', (c) => {
    state.accentColor = c;
    applyAccent(); persist();
  }, DEFAULT_ACCENTS);
  $$('#themeSegmented button').forEach((b) => b.classList.toggle('active', b.dataset.themeOpt === (state.theme === 'light' ? 'light' : 'dark')));
  $$('#layoutSegmented button').forEach((b) => b.classList.toggle('active', b.dataset.layoutOpt === (state.layout || 'grid')));

  $('#gamesFolderWell').textContent = state.gamesFolder || 'Not set';
  $('#replayToggle').checked = !!state.replayEnabled;
  $('#audioToggle').checked = !!state.recordClipAudio;
  $('#clipLengthSelect').value = String(state.replayClipSeconds || 30);
  $('#clipsDirWell').textContent = state.clipsDir || 'Not set';
  $('#ffmpegHint').hidden = ffmpegFound !== false;
  enhanceSelect($('#clipLengthSelect'));
  enhanceSelect($('#clipHotkeySelect'));
  renderHiddenGames();
  $('#aboutVersion').textContent = 'Version ' + (appVersion || '-');
}

function renderHiddenGames() {
  const list = $('#hiddenList');
  if (!list) return;
  const hidden = state.games.filter((g) => g.hidden);
  $('#hiddenSection').hidden = !hidden.length;
  $('#hiddenCount').textContent = hidden.length ? `· ${hidden.length}` : '';
  list.innerHTML = hidden.map((g) => {
    const f = folderById(g.folder);
    return `<div class="hidden-row">
      <span class="hidden-name" title="${esc(g.name)}">${esc(g.name)}${f ? `<span class="hidden-folder">· ${esc(f.name)}</span>` : ''}</span>
      <button class="btn ghost sm" type="button" data-unhide="${esc(g.id)}">Show</button>
    </div>`;
  }).join('');
}

let appVersion = '';
let ffmpegFound = null;
let hotkeyChoices = ['CommandOrControl+Alt+C', 'CommandOrControl+Shift+C', 'CommandOrControl+Shift+K', 'CommandOrControl+Alt+X', 'CommandOrControl+Shift+F9', 'CommandOrControl+Alt+V'];

async function initSettingsData() {
  try { appVersion = await api.invoke('get_app_version'); } catch (_) {}
  try { const rs = await api.invoke('replay_status'); ffmpegFound = rs && rs.ffmpeg; } catch (_) { ffmpegFound = true; }
  try { const ch = await api.invoke('clip_key_choices'); if (Array.isArray(ch) && ch.length) hotkeyChoices = ch; } catch (_) {}
  const sel = $('#clipHotkeySelect');
  sel.innerHTML = hotkeyChoices.map((a) => `<option value="${esc(a)}">${esc(hotkeyLabel(a))}</option>`).join('');
  sel.value = state.clipHotkeyAccelerator || hotkeyChoices[0];
  renderSettings();
}

function hotkeyLabel(a) {
  return a.replace(/CommandOrControl/g, 'Ctrl').replace(/Insert/g, 'Ins');
}

function bindSettings() {
  $$('.settings-tab').forEach((t) => t.addEventListener('click', () => { ui.settingsTab = t.dataset.tab; renderSettings(); }));

  $$('#themeSegmented button').forEach((b) => b.addEventListener('click', () => {
    state.theme = b.dataset.themeOpt;
    applyTheme(); persist(); renderSettings();
  }));

  $$('#layoutSegmented button').forEach((b) => b.addEventListener('click', () => {
    state.layout = b.dataset.layoutOpt;
    persist(); renderGrid(); renderSettings();
  }));

  $('#hiddenList').addEventListener('click', (e) => {
    const b = e.target.closest('[data-unhide]');
    if (!b) return;
    const g = gameById(b.dataset.unhide);
    if (!g) return;
    g.hidden = false;
    persist(); render(); renderSettings();
  });

  $('#analyzeBtn').addEventListener('click', async () => {
    const btn = $('#analyzeBtn');
    const res = $('#storageResults');
    btn.disabled = true;
    res.hidden = false;
    $('#storageTotal').textContent = 'Measuring…';
    $('#storageList').innerHTML = '';
    $('#storageMissingHint').hidden = true;
    try {
      // local installs only — Steam-run shortcuts (steam://) have nothing to measure
      const games = state.games.filter((g) => !g.hidden && !/^steam:\/\//i.test(g.path || ''));
      const paths = games.map((g) => g.folderPath || g.path.replace(/[\\/][^\\/]+$/, ''));
      const sizes = await api.invoke('folder_sizes', { paths });
      const rows = games.map((g, i) => ({ g, size: sizes ? sizes[i] : null })).filter((r) => typeof r.size === 'number' && r.size >= 0);
      rows.sort((a, b) => b.size - a.size);
      const total = rows.reduce((s, r) => s + r.size, 0);
      const max = Math.max(1, ...rows.map((r) => r.size));
      $('#storageTotal').textContent = rows.length
        ? `${formatSize(total)} across ${rows.length} game${rows.length === 1 ? '' : 's'}`
        : 'Nothing to measure.';
      $('#storageList').innerHTML = rows.map((r) => `
        <div class="storage-row">
          <span class="storage-name" title="${esc(r.g.name)}">${esc(r.g.name)}</span>
          <span class="storage-track"><span class="storage-fill" style="width:${Math.max(2, Math.round((r.size / max) * 100))}%"></span></span>
          <span class="storage-size">${esc(formatSize(r.size))}</span>
        </div>`).join('');
      const missing = games.filter((g) => g.pathMissing).length;
      if (missing) {
        $('#storageMissingHint').textContent = `${missing} game${missing === 1 ? ' has' : 's have'} a missing executable — its folder may not exist anymore.`;
        $('#storageMissingHint').hidden = false;
      }
    } catch (e) {
      $('#storageTotal').textContent = 'Could not measure folder sizes.';
      $('#storageList').innerHTML = '';
    }
    btn.disabled = false;
  });

  $('#setFolderBtn').addEventListener('click', async () => {
    const p = await api.invoke('pick_folder', { title: 'Choose your games folder' }).catch(() => null);
    if (!p) return;
    try {
      const res = await api.invoke('set_games_folder', { path: p });
      state.gamesFolder = p;
      persist(); renderSettings();
      toast({ kind: 'info', title: 'Games folder updated', body: `${res.added} added · ${res.duplicates} duplicates · ${res.steamAdded} from Steam` });
    } catch (e) { toast({ kind: 'warn', title: 'Could not set folder', body: String(e.message || e) }); }
  });

  $('#scanBtn').addEventListener('click', async () => {
    const btn = $('#scanBtn');
    btn.disabled = true; btn.textContent = 'Scanning…';
    try {
      const res = await api.invoke('scan_library');
      toast({ kind: 'info', title: 'Scan complete', body: `${res.added} added · ${res.duplicates} duplicates · ${res.steamAdded} from Steam` });
      render();
    } catch (e) { toast({ kind: 'warn', title: 'Scan failed', body: String(e.message || e) }); }
    btn.disabled = false; btn.textContent = 'Scan library';
  });

  $('#replayToggle').addEventListener('change', (e) => { state.replayEnabled = e.target.checked; persist(); });
  $('#audioToggle').addEventListener('change', (e) => { state.recordClipAudio = e.target.checked; persist(); });
  $('#clipLengthSelect').addEventListener('change', (e) => { state.replayClipSeconds = parseInt(e.target.value, 10) || 30; persist(); });
  $('#clipHotkeySelect').addEventListener('change', async (e) => {
    const acc = e.target.value;
    try {
      await api.invoke('set_clip_hotkey', { accelerator: acc });
      state.clipHotkeyAccelerator = acc; persist();
      toast({ kind: 'info', title: 'Clip hotkey set', body: hotkeyLabel(acc) });
    } catch (err) {
      e.target.value = state.clipHotkeyAccelerator || hotkeyChoices[0];
      syncSelectDD(e.target);
      toast({ kind: 'warn', title: 'Hotkey unavailable', body: String(err.message || err) });
    }
  });
  $('#setClipsDirBtn').addEventListener('click', async () => {
    const p = await api.invoke('pick_folder', { title: 'Choose clips folder' }).catch(() => null);
    if (!p) return;
    state.clipsDir = p;
    persist(); renderSettings(); // the well itself is the confirmation
  });
  $('#resetClipsDirBtn').addEventListener('click', async () => {
    const d = await api.invoke('default_clips_dir').catch(() => null);
    if (d) { state.clipsDir = d; persist(); renderSettings(); }
  });
  $('#saveClipNowBtn').addEventListener('click', async () => {
    const target = [...state.games].sort((a, b) => (b.lastPlayed || 0) - (a.lastPlayed || 0))[0];
    try {
      await api.invoke('save_clip_now', { game: target ? target.name : null });
      refreshClips(); // backend toasts exactly once (in-app or overlay)
    } catch (e) { toast({ kind: 'warn', title: 'No clip to save', body: String(e.message || e) }); }
  });

  $('#exportBtn').addEventListener('click', async () => {
    try {
      const p = await api.invoke('export_library');
      toast(p ? { kind: 'info', title: 'Library exported', body: p } : { kind: 'warn', title: 'Export cancelled' });
    } catch (e) { toast({ kind: 'warn', title: 'Export failed', body: String(e.message || e) }); }
  });
  $('#importBtn').addEventListener('click', async () => {
    const lib = await api.invoke('import_library').catch((e) => { toast({ kind: 'warn', title: 'Import failed', body: String(e.message || e) }); return null; });
    if (!lib) return;
    const { ok } = await askConfirm({ title: 'Replace your library?', body: 'This overwrites your current games, folders and settings with the backup.', ok: 'Replace', danger: true });
    if (!ok) return;
    state = lib;
    applyTheme(); applyAccent(); persist(); render(); initSettingsData();
    toast({ kind: 'info', title: 'Library imported', body: `${state.games.length} games restored.` });
  });

  $('#checkUpdatesBtn').addEventListener('click', async () => {
    $('#updateStatusLine').textContent = 'Checking for updates…';
    try {
      const res = await api.invoke('check_updates');
      $('#updateStatusLine').textContent = res && res.latest !== (appVersion || '').replace(/ \(mock\)/, '')
        ? `Version ${res.latest} is available.`
        : 'Up to date.';
    } catch (e) { $('#updateStatusLine').textContent = 'Update check failed.'; }
  });
  $('#releasesBtn').addEventListener('click', () => api.invoke('open_releases_page').catch(() => {}));
  $('#tutorialAgainBtn').addEventListener('click', () => { hideModal('#settingsModal'); openTutorial(); });
}

/* ---------------- 15. Tutorial ---------------- */

const TUTORIAL_STEPS = [
  {
    icon: 'sparkle',
    title: 'Welcome to Muncher',
    body: 'A calm home for your games. Track playtime automatically, organize with folders, and keep your favorite moments as clips.',
  },
  {
    icon: 'folder',
    title: 'Pick your games folder',
    body: 'In <strong>Settings → Library</strong>, set your games folder and hit <strong>Scan library</strong>. Muncher finds executables and detects Steam titles for you.',
  },
  {
    icon: 'gamepad',
    title: 'Organize your library',
    body: 'Add games with <strong>+ Add game</strong>, then sort, favorite, tag and drag cards into a custom order. Press <kbd>Ctrl</kbd>+<kbd>F</kbd> to search anything.',
  },
  {
    icon: 'film',
    title: 'Save the moment',
    body: 'With the replay buffer on, press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd> in-game to save a clip. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd> summons Muncher from anywhere.',
  },
];

let tutorialStep = 0;

function openTutorial() {
  tutorialStep = 0;
  renderTutorial();
  showModal('#tutorialModal');
}

function renderTutorial() {
  const s = TUTORIAL_STEPS[tutorialStep];
  $('#tutorialStepCount').textContent = `STEP ${tutorialStep + 1} OF ${TUTORIAL_STEPS.length}`;
  $('#tutorialVisual').innerHTML = ICONS[s.icon] || ICONS.sparkle;
  $('#tutorialTitle').textContent = s.title;
  $('#tutorialBody').innerHTML = s.body;
  $('#tutorialDots').innerHTML = TUTORIAL_STEPS.map((_, i) => `<span class="${i === tutorialStep ? 'on' : ''}"></span>`).join('');
  $('#tutorialPrevBtn').disabled = tutorialStep === 0;
  $('#tutorialNextBtn').textContent = tutorialStep === TUTORIAL_STEPS.length - 1 ? 'Done' : 'Next';
}

function finishTutorial() {
  hideModal('#tutorialModal');
  state.tutorialDone = true;
  persist();
}

function bindTutorial() {
  $('#tutorialNextBtn').addEventListener('click', () => {
    if (tutorialStep < TUTORIAL_STEPS.length - 1) { tutorialStep++; renderTutorial(); }
    else finishTutorial();
  });
  $('#tutorialPrevBtn').addEventListener('click', () => { if (tutorialStep > 0) { tutorialStep--; renderTutorial(); } });
  $('#tutorialModal .modal-x').addEventListener('click', finishTutorial);
}

/* ---------------- 16. Random picker ---------------- */

function pickRandomGame() {
  const pool = visibleGames().filter((g) => !g.pathMissing);
  if (!pool.length) return null;
  const weighted = pool.map((g) => {
    let w = 1;
    if (!g.playtime) w += 3;
    else if (g.lastPlayed) w += Math.min(3, (Date.now() - g.lastPlayed) / 86400000);
    else w += 2;
    return { g, w };
  });
  const total = weighted.reduce((s, x) => s + x.w, 0);
  let r = Math.random() * total;
  for (const x of weighted) { r -= x.w; if (r <= 0) return x.g; }
  return weighted[weighted.length - 1].g;
}

function randomPick() {
  const g = pickRandomGame();
  if (!g) {
    toast({ kind: 'info', title: 'Nothing to pick from', body: 'Add some playable games first.' });
    return;
  }
  ui.sel.clear();
  openDetail(g.id);
}

/* ---------------- 17. Context menu ---------------- */

function openMenu(x, y, items) {
  const menu = $('#ctxMenu');
  menu.innerHTML = items.map((it, i) => it.sep ? '<div class="ctx-sep"></div>'
    : `<button class="ctx-item ${it.danger ? 'danger' : ''}" data-mi="${i}">${ICONS[it.icon] || ''}<span>${esc(it.label)}</span></button>`).join('');
  menu.hidden = false;
  const r = menu.getBoundingClientRect();
  menu.style.left = Math.min(x, window.innerWidth - r.width - 10) + 'px';
  menu.style.top = Math.min(y, window.innerHeight - r.height - 10) + 'px';
  $$('.ctx-item', menu).forEach((b) => b.addEventListener('click', () => {
    closeMenu();
    const it = items[+b.dataset.mi];
    if (it && it.fn) it.fn();
  }));
}

function closeMenu() { $('#ctxMenu').hidden = true; }

/* ---------------- 17.5 Custom select dropdown ---------------- */

const DD_CARET = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>';
const DD_CHECK = '<span class="dd-check">' + ICONS.check + '</span>';

/* Replaces the visual <select> with a themed dropdown; the native select stays
   in the DOM (hidden .dd-src) as the state holder so .value reads/writes and
   change listeners keep working untouched. */
function enhanceSelect(sel) {
  if (!sel) return;
  if (sel.dataset.dd) { syncSelectDD(sel); return; }
  sel.dataset.dd = '1';
  sel.classList.add('dd-src');
  const dd = document.createElement('div');
  dd.className = 'dd';
  dd.innerHTML =
    '<button type="button" class="dd-btn" aria-haspopup="listbox" aria-expanded="false">' +
      '<span class="dd-value"></span><span class="dd-caret">' + DD_CARET + '</span>' +
    '</button>' +
    '<div class="dd-menu" role="listbox"></div>';
  sel.insertAdjacentElement('afterend', dd);
  const btn = $('.dd-btn', dd);
  const menu = $('.dd-menu', dd);

  const items = () => $$('.dd-opt', menu);

  function renderMenu() {
    menu.innerHTML = [...sel.options].map((o) =>
      `<button type="button" role="option" aria-selected="${o.value === sel.value}" data-value="${esc(o.value)}" class="dd-opt${o.value === sel.value ? ' on' : ''}"><span>${esc(o.textContent)}</span>${DD_CHECK}</button>`
    ).join('');
    syncSelectDD(sel);
  }

  function open() {
    closeAllDD(dd);
    renderMenu();
    dd.classList.add('open');
    btn.setAttribute('aria-expanded', 'true');
    const cur = items().find((b) => b.classList.contains('on')) || items()[0];
    if (cur) cur.focus();
  }

  function close(refocus) {
    dd.classList.remove('open');
    btn.setAttribute('aria-expanded', 'false');
    if (refocus) btn.focus();
  }

  function pick(b) {
    if (sel.value !== b.dataset.value) {
      sel.value = b.dataset.value;
      sel.dispatchEvent(new Event('change', { bubbles: true }));
    }
    syncSelectDD(sel);
    close(true);
  }

  btn.addEventListener('click', () => (dd.classList.contains('open') ? close() : open()));
  btn.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (!dd.classList.contains('open')) open(); }
  });
  menu.addEventListener('click', (e) => { const b = e.target.closest('.dd-opt'); if (b) pick(b); });
  menu.addEventListener('keydown', (e) => {
    const list = items();
    const i = list.indexOf(document.activeElement);
    if (e.key === 'ArrowDown') { e.preventDefault(); (list[i + 1] || list[0])?.focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); (list[i - 1] || list[list.length - 1])?.focus(); }
    else if (e.key === 'Home') { e.preventDefault(); list[0]?.focus(); }
    else if (e.key === 'End') { e.preventDefault(); list[list.length - 1]?.focus(); }
    else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      if (document.activeElement && document.activeElement.classList.contains('dd-opt')) pick(document.activeElement);
    }
    else if (e.key === 'Escape') { e.stopPropagation(); close(true); }
    else if (e.key === 'Tab') close();
  });
  syncSelectDD(sel);
}

function syncSelectDD(sel) {
  if (!sel || !sel.dataset.dd) return;
  const dd = sel.nextElementSibling;
  if (!dd || !dd.classList.contains('dd')) return;
  const o = sel.selectedOptions[0];
  const val = $('.dd-value', dd);
  const label = o ? o.textContent : '';
  if (val && val.textContent !== label) val.textContent = label;
}

function closeAllDD(except) {
  $$('.dd.open').forEach((d) => {
    if (d === except) return;
    d.classList.remove('open');
    const b = $('.dd-btn', d);
    if (b) b.setAttribute('aria-expanded', 'false');
  });
}

document.addEventListener('click', (e) => { if (!e.target.closest('.dd')) closeAllDD(); });

/* ---------------- 18. Events + keyboard + init ---------------- */

function bindStatic() {
  // sidebar nav
  $$('.nav-item[data-nav]').forEach((el) => el.addEventListener('click', () => {
    ui.nav = el.dataset.nav; ui.page = 1; ui.sel.clear();
    render();
  }));
  $('#settingsBtn').addEventListener('click', () => openSettings('general'));

  // topbar
  $('#addGameBtn').addEventListener('click', () => openEdit(null));
  $('#randomBtn').addEventListener('click', randomPick);
  $('#searchInput').addEventListener('input', (e) => {
    ui.search = e.target.value; ui.page = 1;
    renderLibrary();
  });

  // subbar delegation (bulk, sort)
  $('#subbar').addEventListener('click', (e) => {
    if (e.target.closest('#bulkClear')) { clearSelection(); return; }
    if (e.target.closest('#bulkFav')) {
      ui.sel.forEach((id) => { const g = gameById(id); if (g) g.favorite = true; });
      ui.sel.clear(); persist(); renderLibrary(); renderSidebar();
      return;
    }
    if (e.target.closest('#bulkRemove')) {
      const ids = [...ui.sel];
      const n = ids.length;
      askConfirm({ title: `Remove ${n} game${n === 1 ? '' : 's'}?`, body: 'They will be removed from your library (not from disk). You can undo for a few seconds.', ok: 'Remove', danger: true })
        .then(({ ok }) => { if (ok) deleteGames(ids, false); });
    }
  });
  $('#subbar').addEventListener('change', (e) => {
    if (e.target.id === 'sortSelect') { state.sortBy = e.target.value; ui.page = 1; persist(); renderLibrary(); }
  });

  // grid events
  const grid = $('#grid');
  grid.addEventListener('click', onGridClick);
  grid.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    const card = e.target.closest('.card');
    if (card && !e.target.closest('[data-act]')) openDetail(card.dataset.id);
  });
  grid.addEventListener('dragstart', onDragStart);
  grid.addEventListener('dragover', onDragOver);
  grid.addEventListener('drop', onDrop);
  grid.addEventListener('dragend', onDragEnd);

  // pagination
  $('#pagebar').addEventListener('click', (e) => {
    if (e.target.closest('#pagePrev')) { ui.page = Math.max(1, ui.page - 1); renderGrid(); }
    if (e.target.closest('#pageNext')) { ui.page = ui.page + 1; renderGrid(); }
  });
  $('#pagebar').addEventListener('change', (e) => {
    if (e.target.id === 'perPageSelect') {
      if (e.target.value === 'all') { state.perPageAll = true; }
      else { state.perPageAll = false; state.perPage = parseInt(e.target.value, 10) || 24; }
      ui.page = 1; persist(); renderLibrary();
    }
  });

  // generic modal close buttons + backdrop
  $$('.modal-back').forEach((back) => {
    back.addEventListener('mousedown', (e) => {
      if (e.target === back && back.id !== 'quitModal') {
        if (back.id === 'confirmModal') settleConfirm(false);
        else if (back.id === 'tutorialModal') finishTutorial();
        else hideModal(back);
      }
    });
    $$('[data-close]', back).forEach((b) => b.addEventListener('click', () => {
      if (back.id === 'confirmModal') settleConfirm(false);
      else if (back.id === 'tutorialModal') finishTutorial();
      else hideModal(back);
    }));
  });

  $('#confirmCancel').addEventListener('click', () => settleConfirm(false));
  $('#confirmOk').addEventListener('click', () => settleConfirm(true));

  // quit guard
  $('#quitStayBtn').addEventListener('click', () => hideModal('#quitModal'));
  $('#quitAnywayBtn').addEventListener('click', () => { hideModal('#quitModal'); api.invoke('force_quit').catch(() => {}); });

  // close context menu on outside click / scroll
  document.addEventListener('mousedown', (e) => { if (!e.target.closest('#ctxMenu')) closeMenu(); });
  $('#viewScroll').addEventListener('scroll', closeMenu, { passive: true });

  // keyboard
  document.addEventListener('keydown', onKeydown);
}

function onKeydown(e) {
  const inField = /^(input|textarea|select)$/i.test(document.activeElement?.tagName || '');

  if (e.key === 'Escape') {
    if (!$('#ctxMenu').hidden) { closeMenu(); return; }
    if ($('.dd.open')) { closeAllDD(); return; }
    const top = topModal();
    if (top) {
      if (top.id === 'confirmModal') settleConfirm(false);
      else if (top.id === 'tutorialModal') finishTutorial();
      else if (top.id !== 'quitModal') hideModal(top);
      return;
    }
    if (document.activeElement === $('#searchInput')) { $('#searchInput').blur(); return; }
    clearSelection();
    return;
  }

  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    if (!$('#searchInput').parentElement.hidden) { $('#searchInput').focus(); $('#searchInput').select(); }
    return;
  }

  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a' && !inField) {
    const libVisible = !$('#libraryView').hidden && !topModal();
    if (libVisible) { e.preventDefault(); selectAllVisible(); }
    return;
  }

  if (!topModal() && (e.key === 'Enter' || e.key === 'ArrowRight') && !$('#tutorialModal').hidden) {
    $('#tutorialNextBtn').click();
    if (e.key === 'ArrowRight') e.preventDefault();
    return;
  }
  if (!topModal() && e.key === 'ArrowLeft' && !$('#tutorialModal').hidden) {
    $('#tutorialPrevBtn').click();
    e.preventDefault();
  }
}

function bindBackendEvents() {
  const safe = (fn) => (payload) => { try { fn(payload || {}); } catch (err) { console.error(err); } };

  api.listen('library-changed', safe((p) => {
    if (p.library) { state = p.library; applyTheme(); applyAccent(); }
    ui.page = 1;
    render();
  }));

  api.listen('launch-confirmed', safe((p) => {
    if (p.path) { ui.running.add(p.path); renderGrid(); }
    const g = state.games.find((x) => x.path === p.path);
    if (g && !$('#detailModal').hidden && ui.detailId === g.id) openDetail(g.id, true);
    // "Record audio" is on — verify the loopback capture actually survived.
    // Delay: the backend resolves the game window (up to ~3s) before the
    // buffer starts, so replay_status isn't meaningful yet.
    if (state.recordClipAudio) {
      setTimeout(async () => {
        try {
          const rs = await api.invoke('replay_status');
          if (rs && rs.running && rs.audioActive === false) {
            toast({ kind: 'warn', title: 'System audio capture unavailable', body: 'Clips will be silent.' });
          }
        } catch (_) {}
      }, 4000);
    }
  }));

  api.listen('game-session-ended', safe((p) => {
    if (p.path) ui.running.delete(p.path);
    render(); // backend already persisted playtime
  }));

  api.listen('toast', safe((p) => toast(p)));

  api.listen('clip-saved', safe(() => refreshClips()));

  api.listen('update-status', safe((p) => {
    const line = $('#updateStatusLine');
    if (p.status === 'checking') line.textContent = 'Checking for updates…';
    else if (p.status === 'available') { line.textContent = p.message || 'Update available.'; toast({ kind: 'info', title: 'Update available', body: p.message || '' }); }
    else if (p.status === 'none') line.textContent = 'You are up to date.';
    else if (p.status === 'error') { line.textContent = 'Update check failed.'; toast({ kind: 'warn', title: 'Update check failed', body: p.message || '' }); }
  }));

  api.listen('quit-guard', safe(() => showModal('#quitModal')));
}

async function init() {
  buildIcons();
  bindStatic();
  bindDetail();
  bindEdit();
  bindFolders();
  bindClips();
  bindSettings();
  bindTutorial();
  bindBackendEvents();

  try {
    state = await api.invoke('get_library');
  } catch (e) {
    document.body.innerHTML = '<p style="padding:40px;font-family:sans-serif">Could not load library: ' + esc(String(e.message || e)) + '</p>';
    return;
  }
  if (!state.folders) state.folders = [];
  if (!state.clips) state.clips = [];
  applyTheme();
  applyAccent();

  await refreshClips();
  try {
    const missing = await api.invoke('check_paths');
    if (Array.isArray(missing) && missing.length) {
      let changed = false;
      missing.forEach((id) => { const g = gameById(id); if (g && !g.pathMissing) { g.pathMissing = true; changed = true; } });
      if (changed) persist();
    }
  } catch (_) {}

  render();
  initSettingsData();

  // Preview hook: /index.html?view=stats|clips opens that view directly (dev only).
  const v = new URLSearchParams(location.search).get('view');
  if (v === 'stats' || v === 'clips') { ui.nav = v; render(); }

  if (!state.tutorialDone && !v) openTutorial();
}

function markBootError(msg) {
  let el = document.getElementById('boot-error');
  if (!el) { el = document.createElement('div'); el.id = 'boot-error'; el.hidden = true; document.body.appendChild(el); }
  el.textContent = 'JS error: ' + msg;
}
window.addEventListener('error', (e) => markBootError(e.message || 'unknown'));
window.addEventListener('unhandledrejection', (e) => markBootError(String(e.reason && e.reason.message || e.reason || 'rejection')));

// Collapsible detail sections (Notes / Session history). State persists across
// modal opens for the session — opening a game never re-collapses them.
document.querySelectorAll('.section-toggle').forEach((btn) => {
  btn.addEventListener('click', () => {
    const body = document.getElementById(btn.getAttribute('aria-controls'));
    if (!body) return;
    const open = body.hidden;
    body.hidden = !open;
    btn.classList.toggle('open', open);
    btn.setAttribute('aria-expanded', String(open));
  });
});

init();
