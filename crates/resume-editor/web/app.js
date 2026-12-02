// Resume editor front-end. No framework, no build step: the server embeds
// this file as-is.

const app = document.getElementById('app');

// Editor state; `null` while the resume list is shown.
let editor = null;
let templates = null;
// The drag in progress, if any (see `onDragStart`). Declared up here because
// `renderForm` and `checkExternalChanges` read it and may run during startup.
let activeDrag = null;

// ── Utilities ───────────────────────────────────────────────────────────

const esc = (s) =>
  String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);

async function api(method, url, body, { raw = false, headers = {} } = {}) {
  const opts = { method, headers: { ...headers } };
  if (body instanceof Blob || body instanceof ArrayBuffer) {
    opts.body = body;
  } else if (body !== undefined) {
    opts.body = typeof body === 'string' ? body : JSON.stringify(body);
    opts.headers['Content-Type'] = 'application/json';
  }
  const res = await fetch(url, opts);
  if (!res.ok) {
    let message = `${res.status} ${res.statusText}`;
    let data = null;
    try {
      data = await res.json();
      message = data.error || message;
    } catch {}
    const err = new Error(message);
    err.status = res.status;
    err.data = data;
    throw err;
  }
  if (raw) return res;
  if (res.status === 204) return null;
  return res.json();
}

let toastTimer;
function toast(message, kind = '') {
  const el = document.getElementById('toast');
  el.textContent = message;
  el.className = `toast on ${kind}`;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.className = 'toast'), 2600);
}

// Inside the desktop app, downloads go through native save dialogs.
const tauri = window.__TAURI__?.core;

async function saveFile(kind, id) {
  if (tauri) {
    try {
      const path = await tauri.invoke(kind === 'pdf' ? 'save_pdf' : 'save_json', { id });
      if (path) toast(`Saved to ${path}`);
    } catch (e) {
      toast(String(e), 'error');
    }
    return;
  }
  const a = document.createElement('a');
  a.href = kind === 'pdf' ? `/api/resumes/${id}/pdf` : `/api/resumes/${id}/export.json`;
  a.download = '';
  document.body.appendChild(a);
  a.click();
  a.remove();
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
function fmtDate(v) {
  const m = /^(\d{4})-(\d{1,2})$/.exec(v || '');
  return m ? `${MONTHS[+m[2] - 1] || ''} ${m[1]}`.trim() : v || '';
}
function fmtRange(start, end, current) {
  const a = fmtDate(start);
  const b = current ? 'Present' : fmtDate(end);
  return a && b ? `${a} — ${b}` : a || b;
}

function getPath(obj, path) {
  return path.split('.').reduce((o, k) => (o == null ? o : o[k]), obj);
}
function setPath(obj, path, value) {
  const keys = path.split('.');
  const last = keys.pop();
  const target = keys.reduce((o, k) => o[k], obj);
  target[last] = value;
}

const I = {
  plus: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
  trash: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/></svg>',
  grip: '<svg viewBox="0 0 24 24" fill="currentColor"><circle cx="9" cy="6" r="1.6"/><circle cx="15" cy="6" r="1.6"/><circle cx="9" cy="12" r="1.6"/><circle cx="15" cy="12" r="1.6"/><circle cx="9" cy="18" r="1.6"/><circle cx="15" cy="18" r="1.6"/></svg>',
  up: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 15 6-6 6 6"/></svg>',
  down: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>',
  back: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 18l-6-6 6-6"/></svg>',
  download: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11m0 0-4.5-4.5M12 15l4.5-4.5M5 19h14"/></svg>',
  copy: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/></svg>',
  json: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4c-2 0-2 1.5-2 3s0 3-2 5c2 2 2 3.5 2 5s0 3 2 3M16 4c2 0 2 1.5 2 3s0 3 2 5c-2 2-2 3.5-2 5s0 3-2 3"/></svg>',
  upload: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16V5m0 0L7.5 9.5M12 5l4.5 4.5M5 19h14"/></svg>',
  camera: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M4 8h3l2-3h6l2 3h3v11H4z"/><circle cx="12" cy="13" r="3.5"/></svg>',
  spark: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M12 3l1.9 5.6L19.5 10l-5.6 1.9L12 17.5l-1.9-5.6L4.5 10l5.6-1.4z"/><path d="M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z"/></svg>',
  doc: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4M12 11v6M9 14h6" stroke-linecap="round"/></svg>',
};

// ── Router ──────────────────────────────────────────────────────────────

window.addEventListener('hashchange', route);
window.addEventListener('beforeunload', (e) => {
  if (editor && (editor.dirty || editor.saving)) {
    e.preventDefault();
    e.returnValue = '';
  }
});
route();

async function route() {
  if (editor) await flushSave();
  const m = /^#\/r\/([\w-]+)/.exec(location.hash);
  if (m) openEditor(m[1]);
  else showHome();
}

// ── Home ────────────────────────────────────────────────────────────────

async function showHome() {
  closeEditor();
  document.title = 'Resume Editor';
  let resumes = [];
  try {
    resumes = await api('GET', '/api/resumes');
  } catch (e) {
    toast(e.message, 'error');
  }
  app.innerHTML = `
    <div class="home">
      <div class="home-header">
        <h1>Resumes</h1>
        <label class="btn">${I.upload} Import JSON<input type="file" accept="application/json,.json" hidden data-import></label>
        <button class="btn" data-mcp>${I.spark} Connect AI assistant</button>
        <button class="btn primary" data-new>${I.plus} New resume</button>
      </div>
      <div class="cards">
        ${resumes.map(cardHtml).join('')}
        <div class="card">
          <div class="thumb new" data-new><span>${I.plus}New resume</span></div>
        </div>
      </div>
    </div>`;

  app.querySelectorAll('[data-new]').forEach((el) =>
    el.addEventListener('click', async () => {
      const r = await api('POST', '/api/resumes');
      location.hash = `#/r/${r.id}`;
    }),
  );
  app.querySelector('[data-mcp]').addEventListener('click', showMcpDialog);
  app.querySelector('[data-import]').addEventListener('change', async (e) => {
    const file = e.target.files[0];
    if (!file) return;
    try {
      const r = await api('POST', '/api/resumes', await file.text());
      location.hash = `#/r/${r.id}`;
    } catch (err) {
      toast(`Import failed: ${err.message}`, 'error');
    }
  });
  app.querySelectorAll('[data-card-action]').forEach((el) =>
    el.addEventListener('click', async (e) => {
      e.stopPropagation();
      const { cardAction: action, id } = el.dataset;
      if (action === 'edit') location.hash = `#/r/${id}`;
      if (action === 'pdf' || action === 'json') saveFile(action, id);
      if (action === 'duplicate') {
        await api('POST', `/api/resumes/${id}/duplicate`);
        showHome();
      }
      if (action === 'delete') {
        const name = el.dataset.name;
        if (!confirm(`Delete "${name}"? This cannot be undone.`)) return;
        await api('DELETE', `/api/resumes/${id}`);
        toast('Resume deleted');
        showHome();
      }
    }),
  );
}

function cardHtml(r) {
  const updated = r.updated_at ? new Date(r.updated_at).toLocaleString() : '';
  return `
    <div class="card">
      <div class="thumb" data-card-action="edit" data-id="${esc(r.id)}">
        <img loading="lazy" alt="" src="/api/resumes/${esc(r.id)}/thumbnail.png?v=${encodeURIComponent(r.updated_at)}">
      </div>
      <div>
        <h3 title="${esc(r.name)}">${esc(r.name)}</h3>
        <div class="meta">${esc([r.full_name, r.job_title].filter(Boolean).join(' · ') || 'Empty resume')}</div>
        <div class="meta">Edited ${esc(updated)}</div>
      </div>
      <div class="actions">
        <button class="btn ghost small" data-card-action="edit" data-id="${esc(r.id)}">Edit</button>
        <button class="btn ghost small" data-card-action="pdf" data-id="${esc(r.id)}">${I.download} PDF</button>
        <button class="btn ghost small" data-card-action="duplicate" data-id="${esc(r.id)}">${I.copy} Duplicate</button>
        <button class="btn ghost small" data-card-action="json" data-id="${esc(r.id)}">${I.json} JSON</button>
        <button class="btn ghost small danger" data-card-action="delete" data-id="${esc(r.id)}" data-name="${esc(r.name)}">${I.trash}</button>
      </div>
    </div>`;
}

// ── Editor state ────────────────────────────────────────────────────────

const ACCENTS = ['#1e2532', '#2b4c7e', '#1a91f0', '#1f6f5c', '#7a2e3a', '#5b3f8c', '#b4532a'];

const SKILL_LEVELS = ['', 'Novice', 'Beginner', 'Skillful', 'Experienced', 'Expert'];
const LANGUAGE_LEVELS = ['Native', 'Fluent', 'Proficient (C2)', 'Advanced (C1)', 'Upper intermediate (B2)', 'Intermediate (B1)', 'Elementary (A2)', 'Beginner (A1)'];

const SECTION_LABELS = {
  profile: 'Profile',
  employment: 'Employment History',
  education: 'Education',
  courses: 'Courses',
  custom: 'Custom sections',
};

const BLANK = {
  employment: () => ({ title: '', organization: '', city: '', start: '', end: '', current: false, description: '' }),
  education: () => ({ title: '', organization: '', city: '', start: '', end: '', current: false, description: '' }),
  courses: () => ({ title: '', institution: '', start: '', end: '' }),
  links: () => ({ label: '', url: '' }),
  skills: () => ({ name: '', level: null }),
  languages: () => ({ name: '', level: '' }),
  custom: () => ({ title: '', organization: '', city: '', start: '', end: '', current: false, description: '' }),
};

function closeEditor() {
  if (!editor) return;
  clearInterval(editor.pollTimer);
  clearTimeout(editor.saveTimer);
  clearTimeout(editor.previewTimer);
  editor.pageUrls.forEach(URL.revokeObjectURL);
  editor = null;
}

async function openEditor(id) {
  closeEditor();
  let resume;
  try {
    [resume, templates] = await Promise.all([
      api('GET', `/api/resumes/${id}`),
      templates ? Promise.resolve(templates) : api('GET', '/api/templates'),
    ]);
  } catch (e) {
    toast(e.message, 'error');
    location.hash = '#/';
    return;
  }
  editor = {
    id,
    resume,
    open: new WeakSet(),
    showMore: false,
    dirty: false,
    saving: false,
    saveQueued: false,
    previewing: false,
    previewQueued: false,
    pageUrls: [],
    photoVersion: Date.now(),
  };
  document.title = `${resume.name} · Resume Editor`;
  renderEditorShell();
  renderForm();
  renderToolbar();
  refreshPreview();
  editor.pollTimer = setInterval(checkExternalChanges, 2500);
}

/** Replace the editor contents with `resume` (e.g. after an outside change). */
function loadResume(resume) {
  editor.resume = resume;
  editor.open = new WeakSet();
  editor.photoVersion = Date.now();
  const name = app.querySelector('.doc-name');
  if (name) name.value = resume.name;
  document.title = `${resume.name} · Resume Editor`;
  renderForm();
  renderToolbar();
  refreshPreview();
}

/** Pick up edits made outside this window (MCP server, another tab, CLI). */
async function checkExternalChanges() {
  const ed = editor;
  if (!ed || ed.dirty || ed.saving || ed.checking || activeDrag || document.visibilityState !== 'visible') return;
  ed.checking = true;
  try {
    const { updated_at } = await api('GET', `/api/resumes/${ed.id}/version`);
    if (editor !== ed || ed.dirty || ed.saving || updated_at === ed.resume.updated_at) return;
    const latest = await api('GET', `/api/resumes/${ed.id}`);
    if (editor !== ed || ed.dirty || ed.saving || activeDrag) return;
    loadResume(latest);
    setSaveState('All changes saved');
    toast('Updated with changes made outside the editor');
  } catch (e) {
    if (e.status === 404 && editor === ed) {
      toast('This resume was deleted', 'error');
      closeEditor();
      location.hash = '#/';
    }
  } finally {
    ed.checking = false;
  }
}

function changed({ preview = true } = {}) {
  editor.dirty = true;
  setSaveState('Unsaved changes');
  clearTimeout(editor.saveTimer);
  editor.saveTimer = setTimeout(save, 700);
  if (preview) {
    clearTimeout(editor.previewTimer);
    editor.previewTimer = setTimeout(refreshPreview, 250);
  }
}

async function save() {
  if (!editor) return;
  const ed = editor;
  if (ed.saving) {
    ed.saveQueued = true;
    return;
  }
  clearTimeout(ed.saveTimer);
  ed.saving = true;
  ed.dirty = false;
  setSaveState('Saving…');
  try {
    const saved = await api('PUT', `/api/resumes/${ed.id}`, ed.resume, {
      headers: { 'X-Base-Version': ed.resume.updated_at || '' },
    });
    ed.resume.updated_at = saved.updated_at;
    ed.resume.personal.photo = saved.personal.photo;
    if (editor === ed) setSaveState(ed.dirty ? 'Unsaved changes' : 'All changes saved');
  } catch (e) {
    if (e.status === 409 && e.data?.current && editor === ed) {
      const reload = confirm(
        'This resume was changed outside the editor (for example by an AI assistant) while you were editing.\n\n' +
          'OK: load the latest version (your recent edits are discarded).\n' +
          'Cancel: keep your version and overwrite the other changes.',
      );
      if (reload) {
        ed.dirty = false;
        ed.saveQueued = false;
        loadResume(e.data.current);
        setSaveState('All changes saved');
      } else {
        ed.resume.updated_at = e.data.current.updated_at;
        ed.dirty = true;
        ed.saveQueued = true;
      }
    } else {
      ed.dirty = true;
      if (editor === ed) setSaveState(`Save failed: ${e.message}`, true);
    }
  } finally {
    ed.saving = false;
    if (ed.saveQueued) {
      ed.saveQueued = false;
      await save();
    }
  }
}

async function flushSave() {
  if (!editor) return;
  clearTimeout(editor.saveTimer);
  while (editor && (editor.dirty || editor.saving)) {
    if (editor.saving) await new Promise((r) => setTimeout(r, 50));
    else await save();
    if (editor && editor.dirty && !editor.saving) break; // save failed; don't spin
  }
}

function setSaveState(text, error = false) {
  const el = document.querySelector('.save-state');
  if (!el) return;
  el.textContent = text;
  el.classList.toggle('error', error);
}

// ── Editor shell ────────────────────────────────────────────────────────

function renderEditorShell() {
  app.innerHTML = `
    <div class="editor">
      <div class="form-pane">
        <div class="form-inner">
          <div class="topbar">
            <a class="icon-btn" href="#/" title="All resumes">${I.back}</a>
            <input class="doc-name" data-path="name" value="${esc(editor.resume.name)}" aria-label="Resume name">
            <span class="save-state">All changes saved</span>
          </div>
          <div id="form"></div>
        </div>
      </div>
      <div class="preview-pane">
        <div class="preview-toolbar" id="toolbar"></div>
        <div class="preview-scroll">
          <div class="preview-status">Updating…</div>
          <div class="preview-error" hidden></div>
          <div class="pages"></div>
        </div>
      </div>
    </div>`;

  const pane = app.querySelector('.form-pane');
  pane.addEventListener('input', onInput);
  pane.addEventListener('change', onInput);
  pane.addEventListener('click', onClick);
  pane.addEventListener('pointerdown', onDragStart);
  pane.addEventListener('keydown', onHandleKey);
  const toolbar = app.querySelector('#toolbar');
  toolbar.addEventListener('input', onInput);
  toolbar.addEventListener('change', onInput);
  toolbar.addEventListener('click', onClick);
}

function readValue(el) {
  if (el.type === 'checkbox') return el.checked;
  if (el.dataset.type === 'level') return el.value === '' ? null : Number(el.value);
  if (el.dataset.type === 'number') return Number(el.value);
  return el.value;
}

function onInput(e) {
  const el = e.target;
  const path = el.dataset.path;
  if (!path) return;
  // Text fields fire both `input` and `change`; only handle `change` for the rest.
  const isText = el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && !['checkbox', 'color', 'file'].includes(el.type));
  if (e.type === 'change' && isText) return;
  setPath(editor.resume, path, readValue(el));

  if (path === 'name') {
    document.title = `${editor.resume.name} · Resume Editor`;
    changed({ preview: false });
    return;
  }
  const item = el.closest('.item');
  if (item) {
    const summary = item.querySelector('.summary');
    if (summary) summary.innerHTML = itemSummary(item.dataset.kind, getPath(editor.resume, item.dataset.path));
  }
  if (el.dataset.rerender === 'form') renderForm();
  if (el.dataset.rerender === 'toolbar') renderToolbar();
  changed();
}

function onClick(e) {
  // The grip sits inside the card header; pressing it must not open or close the card.
  if (e.target.closest('[data-drag]')) return;
  const btn = e.target.closest('[data-action]');
  if (!btn) return;
  const { action, path, kind } = btn.dataset;
  const r = editor.resume;

  switch (action) {
    case 'toggle': {
      const obj = getPath(r, path);
      if (editor.open.has(obj)) editor.open.delete(obj);
      else editor.open.add(obj);
      btn.closest('.item').classList.toggle('open');
      return;
    }
    case 'add': {
      const list = getPath(r, path);
      const obj = BLANK[kind]();
      list.push(obj);
      editor.open.add(obj);
      renderForm();
      const items = document.querySelectorAll(`[data-list="${path}"] > .item, [data-list="${path}"] > .row-item`);
      items[items.length - 1]?.querySelector('input, textarea')?.focus();
      changed();
      return;
    }
    case 'remove': {
      const { list, index } = splitPath(path);
      getPath(r, list).splice(index, 1);
      renderForm();
      changed();
      return;
    }
    case 'more':
      editor.showMore = !editor.showMore;
      renderForm();
      return;
    case 'add-custom': {
      r.custom_sections.push({ id: crypto.randomUUID(), title: 'Custom section', items: [] });
      renderForm();
      changed();
      return;
    }
    case 'remove-custom': {
      const idx = Number(btn.dataset.index);
      const section = r.custom_sections[idx];
      if (section.items.length && !confirm(`Remove the section "${section.title}" and its items?`)) return;
      r.custom_sections.splice(idx, 1);
      renderForm();
      changed();
      return;
    }
    case 'accent':
      r.settings.accent_color = btn.dataset.color;
      renderToolbar();
      changed();
      return;
    case 'photo-upload':
      document.getElementById('photo-input').click();
      return;
    case 'photo-remove':
      removePhoto();
      return;
    case 'rte':
      richTextCommand(btn.dataset.cmd, document.querySelector(`textarea[data-path="${path}"]`));
      return;
    case 'download':
      downloadPdf();
      return;
  }
}

function splitPath(path) {
  const i = path.lastIndexOf('.');
  return { list: path.slice(0, i), index: Number(path.slice(i + 1)) };
}

/// Moves `list[from]` to position `to`, shifting the items in between.
function moveItem(list, from, to) {
  if (to < 0 || to >= list.length || from === to) return false;
  list.splice(to, 0, list.splice(from, 1)[0]);
  return true;
}

// ── Drag to reorder ─────────────────────────────────────────────────────
//
// Pointer events rather than the HTML5 drag API: they behave the same in every
// browser and in the desktop app's WebView, and work with touch. The dragged
// row is moved in the DOM as the pointer passes its neighbours' midpoints; the
// data is only reordered (and saved) once, on drop.

const ROW = '.item, .row-item, .order-row';

function onDragStart(e) {
  const handle = e.target.closest('[data-drag]');
  if (!handle || e.button !== 0 || !e.isPrimary || activeDrag) return;
  e.preventDefault();
  handle.focus({ preventScroll: true }); // keeps ↑/↓ working after a mouse press
  const row = handle.closest(ROW);
  const container = row.parentElement;
  const pane = app.querySelector('.form-pane');
  const { list, index } = splitPath(handle.dataset.drag);
  const pointerId = e.pointerId;
  let lastY = e.clientY;
  let moved = false;
  let frame = 0;
  row.classList.add('dragging');
  container.classList.add('sorting');

  // Moves the row before the first neighbour whose midpoint is below the pointer.
  const place = () => {
    const after = [...container.children].find((el) => {
      if (el === row || !el.matches(ROW)) return false;
      const r = el.getBoundingClientRect();
      return lastY < r.top + r.height / 2;
    });
    if (after !== row.nextElementSibling) {
      container.insertBefore(row, after ?? null);
      moved = true;
    }
  };
  // Scrolls while the pointer rests near the pane's top or bottom edge.
  const autoScroll = () => {
    const box = pane.getBoundingClientRect();
    const step = lastY < box.top + 48 ? -12 : lastY > box.bottom - 48 ? 12 : 0;
    if (step) {
      pane.scrollTop += step;
      place();
    }
    frame = requestAnimationFrame(autoScroll);
  };
  const onMove = (ev) => {
    if (ev.pointerId !== pointerId) return;
    lastY = ev.clientY;
    place();
  };
  const cleanup = () => {
    cancelAnimationFrame(frame);
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('pointercancel', onCancel);
    window.removeEventListener('keydown', onKey, true);
    row.classList.remove('dragging');
    container.classList.remove('sorting');
    activeDrag = null;
  };
  // Ends without saving. `restore` re-renders to undo the moved row; renderForm
  // passes false because it is about to rebuild the form anyway.
  const abort = (restore = true) => {
    cleanup();
    if (restore && moved && row.isConnected) renderForm();
  };
  const onUp = (ev) => {
    if (ev.pointerId !== pointerId) return;
    cleanup();
    // The click that follows a drag must not toggle the card under the pointer.
    if (moved) {
      const swallow = (c) => c.stopPropagation();
      window.addEventListener('click', swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener('click', swallow, true), 0);
    }
    if (!row.isConnected) return;
    const to = [...container.children].filter((el) => el.matches(ROW)).indexOf(row);
    if (moveItem(getPath(editor.resume, list), index, to)) {
      renderForm();
      changed();
    }
  };
  const onCancel = (ev) => {
    if (ev.pointerId === pointerId) abort();
  };
  const onKey = (ev) => {
    if (ev.key !== 'Escape') return;
    ev.preventDefault();
    ev.stopPropagation();
    abort();
  };
  activeDrag = { abort };
  frame = requestAnimationFrame(autoScroll);
  // On the window, so the drag keeps tracking when the pointer leaves the handle.
  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('pointercancel', onCancel);
  window.addEventListener('keydown', onKey, true);
}

function onHandleKey(e) {
  const handle = e.target.closest('[data-drag]');
  if (!handle || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
  e.preventDefault();
  const { list, index } = splitPath(handle.dataset.drag);
  const to = index + (e.key === 'ArrowUp' ? -1 : 1);
  if (!moveItem(getPath(editor.resume, list), index, to)) return;
  renderForm();
  changed();
  document.querySelector(`[data-drag="${list}.${to}"]`)?.focus();
}

// ── Form rendering ──────────────────────────────────────────────────────

function renderForm() {
  // A rebuilt form invalidates the dragged row and its index.
  if (activeDrag) activeDrag.abort(false);
  const pane = app.querySelector('.form-pane');
  const scroll = pane.scrollTop;
  const r = editor.resume;
  document.getElementById('form').innerHTML = [
    personalSection(r),
    profileSection(r),
    entriesSection('Employment History', 'employment', 'employment', 'Show your relevant experience (last 10 years). Use bullet points to note your achievements, if possible - use numbers/facts (Achieved X, measured by Y, by doing Z).', 'Add employment'),
    entriesSection('Education', 'education', 'education', 'A varied education on your resume sums up the value that your learnings and background will bring to job.', 'Add education'),
    linksSection(r),
    skillsSection(r),
    languagesSection(r),
    coursesSection(r),
    customSections(r),
    layoutSection(r),
  ].join('');
  pane.scrollTop = scroll;

  document.getElementById('photo-input').addEventListener('change', (e) => {
    const file = e.target.files[0];
    if (file) uploadPhoto(file);
    e.target.value = '';
  });
}

function field(label, path, { type = 'text', placeholder = '', full = false, attrs = '' } = {}) {
  const value = getPath(editor.resume, path) ?? '';
  return `
    <label class="field ${full ? 'full' : ''}">
      <span>${esc(label)}</span>
      <input type="${type}" data-path="${path}" value="${esc(value)}" placeholder="${esc(placeholder)}" ${attrs}>
    </label>`;
}

function richText(label, path, placeholder = '') {
  const value = getPath(editor.resume, path) ?? '';
  const b = (cmd, title, inner) =>
    `<button type="button" data-action="rte" data-cmd="${cmd}" data-path="${path}" title="${title}">${inner}</button>`;
  return `
    <div class="field full">
      ${label ? `<span>${esc(label)}</span>` : ''}
      <div>
        <div class="rte-toolbar">
          ${b('bold', 'Bold (Ctrl+B)', '<b>B</b>')}
          ${b('italic', 'Italic (Ctrl+I)', '<i>I</i>')}
          <span class="sep"></span>
          ${b('ul', 'Bullet list', '•≡')}
          ${b('ol', 'Numbered list', '1.')}
          <span class="sep"></span>
          ${b('link', 'Link', '🔗')}
        </div>
        <textarea data-path="${path}" placeholder="${esc(placeholder)}" data-rte>${esc(value)}</textarea>
        <div class="rte-help">Start a line with <code>-</code> for bullets · <code>**bold**</code> · <code>*italic*</code> · blank line = new paragraph</div>
      </div>
    </div>`;
}

function section(title, body, hint = '') {
  return `
    <section class="section">
      <div class="section-head"><h2>${esc(title)}</h2></div>
      ${hint ? `<p class="hint">${esc(hint)}</p>` : ''}
      ${body}
    </section>`;
}

function personalSection(r) {
  const photoUrl = r.personal.photo ? `/api/resumes/${editor.id}/photo?v=${editor.photoVersion}` : '';
  const more = editor.showMore
    ? `
      ${field('Address', 'personal.address', { full: true })}
      ${field('Postal code', 'personal.postal_code')}
      ${field('Nationality', 'personal.nationality')}
      ${field('Driving license', 'personal.driving_license')}
      ${field('Place of birth', 'personal.place_of_birth')}
      ${field('Date of birth', 'personal.date_of_birth', { placeholder: 'e.g. 12 March 1995' })}`
    : '';
  return section(
    'Personal Details',
    `
    <div class="grid">
      ${field('Wanted job title', 'personal.job_title', { placeholder: 'e.g. Software Engineer' })}
      <div class="field">
        <span>Photo</span>
        <div class="photo-field">
          <div class="photo" data-action="photo-upload" title="Upload photo" style="${photoUrl ? `background-image:url('${photoUrl}')` : ''}">
            ${photoUrl ? '' : I.camera}
          </div>
          <div class="photo-actions">
            <button class="btn ghost small" data-action="photo-upload">${photoUrl ? 'Change photo' : 'Upload photo'}</button>
            ${photoUrl ? `<button class="btn ghost small danger" data-action="photo-remove">Remove</button>` : ''}
          </div>
          <input type="file" id="photo-input" accept="image/jpeg,image/png,image/webp,image/gif" hidden>
        </div>
      </div>
      ${field('First name', 'personal.first_name')}
      ${field('Last name', 'personal.last_name')}
      ${field('Email', 'personal.email', { type: 'email' })}
      ${field('Phone', 'personal.phone', { type: 'tel' })}
      ${field('Country', 'personal.country')}
      ${field('City', 'personal.city')}
      ${more}
    </div>
    <button class="btn ghost toggle-more" data-action="more">
      ${editor.showMore ? 'Hide additional details' : 'Edit additional details'} ${editor.showMore ? I.up : I.down}
    </button>`,
  );
}

function profileSection() {
  return section(
    'Professional Summary',
    richText('', 'profile', 'e.g. Passionate software engineer with 5+ years of experience…'),
    'Write 2-4 short & energetic sentences to interest the reader! Mention your role, experience & most importantly - your biggest achievements, best qualities and skills.',
  );
}

function itemSummary(kind, item) {
  if (!item) return '';
  let title;
  if (kind === 'employment') title = [item.title, item.organization].filter(Boolean).join(' at ');
  else if (kind === 'courses') title = [item.title, item.institution].filter(Boolean).join(', ');
  else title = [item.title, item.organization].filter(Boolean).join(', ');
  const dates = fmtRange(item.start, item.end, item.current);
  return `<strong>${esc(title || '(Not specified)')}</strong><small>${esc(dates)}</small>`;
}

function itemControls(path) {
  return `<button class="icon-btn danger" data-action="remove" data-path="${path}" title="Delete">${I.trash}</button>`;
}

// Grip that reorders its row: drag it, or focus it and press ↑/↓ (see `onDragStart`).
function dragHandle(path) {
  return `<button type="button" class="icon-btn drag-handle" data-drag="${path}" title="Drag to reorder (or focus and press ↑/↓)" aria-label="Reorder">${I.grip}</button>`;
}

function dateFields(path, { allowCurrent = true, currentLabel = 'Currently here' } = {}) {
  const item = getPath(editor.resume, path);
  return `
    <div class="field">
      <span>Start & end date</span>
      <div class="dates">
        <input type="month" data-path="${path}.start" value="${esc(item.start)}" placeholder="YYYY-MM">
        <input type="month" data-path="${path}.end" value="${esc(item.end)}" placeholder="YYYY-MM" ${item.current ? 'disabled' : ''}>
      </div>
      ${allowCurrent ? `<label class="check"><input type="checkbox" data-path="${path}.current" data-rerender="form" ${item.current ? 'checked' : ''}> ${esc(currentLabel)}</label>` : ''}
    </div>`;
}

function entryItem(kind, listPath, index, list) {
  const path = `${listPath}.${index}`;
  const item = list[index];
  const labels = {
    employment: ['Job title', 'Employer', 'I currently work here'],
    education: ['Degree', 'School', 'I currently study here'],
    custom: ['Title', 'Organization', 'Ongoing'],
  }[kind];
  return `
    <div class="item ${editor.open.has(item) ? 'open' : ''}" data-kind="${kind}" data-path="${path}">
      <div class="item-head" data-action="toggle" data-path="${path}">
        ${dragHandle(path)}
        <div class="summary">${itemSummary(kind, item)}</div>
        ${itemControls(path)}
        <span class="icon-btn chev">${I.down}</span>
      </div>
      <div class="item-body">
        <div class="grid">
          ${field(labels[0], `${path}.title`)}
          ${field(labels[1], `${path}.organization`)}
          ${dateFields(path, { currentLabel: labels[2] })}
          ${field('City', `${path}.city`)}
          ${richText('Description', `${path}.description`, 'Responsibilities:\n- …\n\nKey accomplishments:\n- …')}
        </div>
      </div>
    </div>`;
}

function entriesSection(title, kind, listPath, hint, addLabel) {
  const list = getPath(editor.resume, listPath);
  return section(
    title,
    `
    <div class="items" data-list="${listPath}">
      ${list.map((_, i) => entryItem(kind, listPath, i, list)).join('')}
    </div>
    <button class="btn ghost add-btn" data-action="add" data-kind="${kind}" data-path="${listPath}">${I.plus} ${esc(addLabel)}</button>`,
    hint,
  );
}

function linksSection(r) {
  return section(
    'Websites & Social Links',
    `
    <div class="items" data-list="links">
      ${r.links
        .map(
          (_, i) => `
        <div class="row-item">
          ${dragHandle(`links.${i}`)}
          ${field('Label', `links.${i}.label`, { placeholder: 'LinkedIn' })}
          ${field('Link', `links.${i}.url`, { type: 'url', placeholder: 'https://linkedin.com/in/you' })}
          <div class="row-actions">${itemControls(`links.${i}`)}</div>
        </div>`,
        )
        .join('')}
    </div>
    <button class="btn ghost add-btn" data-action="add" data-kind="links" data-path="links">${I.plus} Add link</button>`,
    'You can add links to websites you want hiring managers to see! Perhaps a link to your portfolio, LinkedIn profile, or personal website.',
  );
}

function skillsSection(r) {
  return section(
    'Skills',
    `
    <div class="items" data-list="skills">
      ${r.skills
        .map(
          (s, i) => `
        <div class="row-item">
          ${dragHandle(`skills.${i}`)}
          ${field('Skill', `skills.${i}.name`)}
          <label class="field">
            <span>Level</span>
            <select data-path="skills.${i}.level" data-type="level">
              ${SKILL_LEVELS.map((name, lvl) => `<option value="${lvl || ''}" ${(s.level ?? '') === (lvl || '') ? 'selected' : ''}>${name || '— Not shown —'}</option>`).join('')}
            </select>
          </label>
          <div class="row-actions">${itemControls(`skills.${i}`)}</div>
        </div>`,
        )
        .join('')}
    </div>
    <button class="btn ghost add-btn" data-action="add" data-kind="skills" data-path="skills">${I.plus} Add skill</button>`,
    'Choose 5 important skills that show you fit the position. Levels appear when "Skill levels" is enabled in the preview toolbar.',
  );
}

function languagesSection(r) {
  return section(
    'Languages',
    `
    <datalist id="language-levels">${LANGUAGE_LEVELS.map((l) => `<option value="${esc(l)}">`).join('')}</datalist>
    <div class="items" data-list="languages">
      ${r.languages
        .map(
          (_, i) => `
        <div class="row-item">
          ${dragHandle(`languages.${i}`)}
          ${field('Language', `languages.${i}.name`)}
          ${field('Level', `languages.${i}.level`, { placeholder: 'Optional', attrs: 'list="language-levels"' })}
          <div class="row-actions">${itemControls(`languages.${i}`)}</div>
        </div>`,
        )
        .join('')}
    </div>
    <button class="btn ghost add-btn" data-action="add" data-kind="languages" data-path="languages">${I.plus} Add language</button>`,
  );
}

function coursesSection(r) {
  return section(
    'Courses & Certifications',
    `
    <div class="items" data-list="courses">
      ${r.courses
        .map((item, i) => {
          const path = `courses.${i}`;
          return `
          <div class="item ${editor.open.has(item) ? 'open' : ''}" data-kind="courses" data-path="${path}">
            <div class="item-head" data-action="toggle" data-path="${path}">
              ${dragHandle(path)}
              <div class="summary">${itemSummary('courses', item)}</div>
              ${itemControls(path)}
              <span class="icon-btn chev">${I.down}</span>
            </div>
            <div class="item-body">
              <div class="grid">
                ${field('Course', `${path}.title`)}
                ${field('Institution', `${path}.institution`)}
                ${dateFields(path, { allowCurrent: false })}
              </div>
            </div>
          </div>`;
        })
        .join('')}
    </div>
    <button class="btn ghost add-btn" data-action="add" data-kind="courses" data-path="courses">${I.plus} Add course</button>`,
  );
}

function customSections(r) {
  const sections = r.custom_sections
    .map((cs, si) => {
      const listPath = `custom_sections.${si}.items`;
      return `
      <section class="section">
        <div class="section-head">
          <input class="title-edit" data-path="custom_sections.${si}.title" value="${esc(cs.title)}" aria-label="Section title">
          <button class="icon-btn danger" data-action="remove-custom" data-index="${si}" title="Remove section">${I.trash}</button>
        </div>
        <div class="items" data-list="${listPath}">
          ${cs.items.map((_, i) => entryItem('custom', listPath, i, cs.items)).join('')}
        </div>
        <button class="btn ghost add-btn" data-action="add" data-kind="custom" data-path="${listPath}">${I.plus} Add item</button>
      </section>`;
    })
    .join('');
  return `
    ${sections}
    <section class="section">
      <div class="section-head"><h2>Add Section</h2></div>
      <p class="hint">Projects, volunteering, publications, awards… anything that deserves its own heading.</p>
      <button class="btn" data-action="add-custom">${I.plus} Custom section</button>
    </section>`;
}

function layoutSection(r) {
  const order = r.sections.order;
  const titles = r.sections.titles;
  const rows = order
    .map(
      (key, i) => `
      <div class="order-row">
        ${dragHandle(`sections.order.${i}`)}
        <b>${esc(SECTION_LABELS[key])}</b>
        ${key === 'custom' ? '<span class="hint" style="margin:0">Titles are edited in each section</span>' : `<input data-path="sections.titles.${key}" value="${esc(titles[key])}" placeholder="Default heading">`}
      </div>`,
    )
    .join('');
  const side = ['details', 'links', 'skills', 'languages']
    .map((k) => field(k[0].toUpperCase() + k.slice(1), `sections.titles.${k}`, { placeholder: 'Default heading' }))
    .join('');
  return section(
    'Layout & Headings',
    `
    <div class="order-list">${rows}</div>
    <p class="hint" style="margin-top:22px">Sidebar headings</p>
    <div class="grid">${side}</div>`,
    'Reorder the main sections and rename any heading. Leave a heading empty to use the default for the selected language.',
  );
}

// ── Toolbar ─────────────────────────────────────────────────────────────

function renderToolbar() {
  const s = editor.resume.settings;
  const opt = (value, label, current) => `<option value="${esc(value)}" ${String(current) === String(value) ? 'selected' : ''}>${esc(label)}</option>`;
  const custom = !ACCENTS.includes(s.accent_color.toLowerCase());
  document.getElementById('toolbar').innerHTML = `
    <label>Template
      <select data-path="template">${templates.map((t) => opt(t.id, t.name, editor.resume.template)).join('')}</select>
    </label>
    <div class="swatches" title="Accent color">
      ${ACCENTS.map((c) => `<button class="swatch ${s.accent_color.toLowerCase() === c ? 'active' : ''}" style="background:${c}" data-action="accent" data-color="${c}" title="${c}"></button>`).join('')}
      <input type="color" data-path="settings.accent_color" value="${esc(s.accent_color.length === 7 ? s.accent_color : '#1e2532')}" title="Custom color" class="${custom ? 'active' : ''}">
    </div>
    <label>Size
      <select data-path="settings.font_scale" data-type="number">
        ${opt(0.9, 'Small', s.font_scale)}${opt(1, 'Normal', s.font_scale)}${opt(1.1, 'Large', s.font_scale)}
      </select>
    </label>
    <label>Paper
      <select data-path="settings.page_size">${opt('a4', 'A4', s.page_size)}${opt('us-letter', 'US Letter', s.page_size)}</select>
    </label>
    <label>Language
      <select data-path="settings.locale">${opt('en', 'English', s.locale)}${opt('es', 'Español', s.locale)}${opt('ca', 'Català', s.locale)}</select>
    </label>
    <label class="check"><input type="checkbox" data-path="settings.show_photo" ${s.show_photo ? 'checked' : ''}> Photo</label>
    <label class="check"><input type="checkbox" data-path="settings.show_skill_levels" ${s.show_skill_levels ? 'checked' : ''}> Skill levels</label>
    <span class="grow"></span>
    <button class="btn primary" data-action="download">${I.download} Download PDF</button>`;
}

// ── Preview ─────────────────────────────────────────────────────────────

async function refreshPreview() {
  const ed = editor;
  if (!ed) return;
  if (ed.previewing) {
    ed.previewQueued = true;
    return;
  }
  ed.previewing = true;
  const status = app.querySelector('.preview-status');
  const statusTimer = setTimeout(() => status?.classList.add('on'), 400);
  try {
    const { pages } = await api('POST', `/api/resumes/${ed.id}/preview`, ed.resume);
    if (editor !== ed) return;
    showPages(pages);
    app.querySelector('.preview-error').hidden = true;
  } catch (e) {
    if (editor !== ed) return;
    const box = app.querySelector('.preview-error');
    box.textContent = `Could not render the preview:\n${e.message}`;
    box.hidden = false;
  } finally {
    clearTimeout(statusTimer);
    status?.classList.remove('on');
    ed.previewing = false;
    if (ed.previewQueued && editor === ed) {
      ed.previewQueued = false;
      refreshPreview();
    }
  }
}

function showPages(pages) {
  const container = app.querySelector('.pages');
  const old = editor.pageUrls;
  editor.pageUrls = pages.map((svg) => URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' })));
  const imgs = [...container.querySelectorAll('img')];
  editor.pageUrls.forEach((url, i) => {
    let img = imgs[i];
    if (!img) {
      img = document.createElement('img');
      img.alt = `Page ${i + 1}`;
      container.appendChild(img);
    }
    img.src = url;
  });
  imgs.slice(pages.length).forEach((img) => img.remove());
  // Give the browser a moment to decode the new images before freeing the old ones.
  setTimeout(() => old.forEach(URL.revokeObjectURL), 1000);
}

async function downloadPdf() {
  await flushSave();
  if (editor?.dirty) {
    toast('Save failed; the PDF would be out of date.', 'error');
    return;
  }
  saveFile('pdf', editor.id);
}

// ── Photo ───────────────────────────────────────────────────────────────

async function uploadPhoto(file) {
  try {
    await flushSave();
    const saved = await api('PUT', `/api/resumes/${editor.id}/photo`, file);
    editor.resume.personal.photo = saved.personal.photo;
    editor.resume.updated_at = saved.updated_at;
    editor.photoVersion = Date.now();
    renderForm();
    refreshPreview();
    toast('Photo updated');
  } catch (e) {
    toast(e.message, 'error');
  }
}

async function removePhoto() {
  try {
    await flushSave();
    const saved = await api('DELETE', `/api/resumes/${editor.id}/photo`);
    editor.resume.personal.photo = saved.personal.photo;
    editor.resume.updated_at = saved.updated_at;
    renderForm();
    refreshPreview();
  } catch (e) {
    toast(e.message, 'error');
  }
}

// ── Rich text helpers ───────────────────────────────────────────────────

document.addEventListener('keydown', (e) => {
  const ta = e.target;
  if (!(ta instanceof HTMLTextAreaElement) || !ta.hasAttribute('data-rte')) return;
  if (!(e.metaKey || e.ctrlKey)) return;
  const key = e.key.toLowerCase();
  if (key === 'b' || key === 'i') {
    e.preventDefault();
    richTextCommand(key === 'b' ? 'bold' : 'italic', ta);
  }
});

function richTextCommand(cmd, ta) {
  if (!ta) return;
  const { selectionStart: start, selectionEnd: end, value } = ta;
  const selected = value.slice(start, end);
  let replacement;
  let selStart;
  let selEnd;

  if (cmd === 'bold' || cmd === 'italic') {
    const mark = cmd === 'bold' ? '**' : '*';
    replacement = `${mark}${selected}${mark}`;
    selStart = start + mark.length;
    selEnd = selStart + selected.length;
  } else if (cmd === 'link') {
    const url = prompt('Link URL', 'https://');
    if (!url) return;
    const label = selected || 'link';
    replacement = `[${label}](${url})`;
    selStart = start + 1;
    selEnd = selStart + label.length;
  } else {
    // Expand to whole lines and toggle the list prefix.
    const lineStart = value.lastIndexOf('\n', start - 1) + 1;
    let lineEnd = value.indexOf('\n', end);
    if (lineEnd === -1) lineEnd = value.length;
    const lines = value.slice(lineStart, lineEnd).split('\n');
    const pattern = cmd === 'ul' ? /^\s*[-*•]\s+/ : /^\s*\d+[.)]\s+/;
    const allListed = lines.every((l) => pattern.test(l) || !l.trim());
    const out = lines.map((l, i) => {
      if (!l.trim()) return l;
      const bare = l.replace(/^\s*([-*•]|\d+[.)])\s+/, '');
      if (allListed) return bare;
      return cmd === 'ul' ? `- ${bare}` : `${i + 1}. ${bare}`;
    });
    ta.setRangeText(out.join('\n'), lineStart, lineEnd, 'select');
    ta.dispatchEvent(new Event('input', { bubbles: true }));
    ta.focus();
    return;
  }

  ta.setRangeText(replacement, start, end, 'end');
  ta.setSelectionRange(selStart, selEnd);
  ta.dispatchEvent(new Event('input', { bubbles: true }));
  ta.focus();
}

// ── MCP dialog ──────────────────────────────────────────────────────────

async function showMcpDialog() {
  let info;
  try {
    info = await api('GET', '/api/mcp');
  } catch (e) {
    toast(e.message, 'error');
    return;
  }
  const launch = info.launch;
  const clients = launch ? mcpClients(launch) : [];
  const overlay = document.createElement('div');
  overlay.className = 'modal-backdrop';
  overlay.innerHTML = `
    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="mcp-title">
      <div class="modal-head">
        <h2 id="mcp-title">Connect an AI assistant</h2>
        <button class="icon-btn" data-close title="Close">✕</button>
      </div>
      <p class="hint">Resume Editor includes an <a href="https://modelcontextprotocol.io" target="_blank" rel="noreferrer">MCP</a> server.
        Connect it to Claude, Codex, Cursor or any MCP client to create, edit, preview and export your resumes by chatting.
        Everything stays on this computer, and changes show up here live.</p>
      ${
        launch
          ? `<div class="tabs" role="tablist">${clients
              .map((c, i) => `<button class="tab${i ? '' : ' active'}" role="tab" data-client="${i}">${esc(c.name)}</button>`)
              .join('')}</div>
             <div data-client-body></div>`
          : '<p class="hint">Could not determine the path of this program.</p>'
      }
      <p class="hint small">Try: “Tailor my resume for this job posting and export a PDF.”</p>
    </div>`;
  const body = overlay.querySelector('[data-client-body]');
  const showClient = (i) => {
    overlay.querySelectorAll('[data-client]').forEach((t) => t.classList.toggle('active', +t.dataset.client === i));
    body.innerHTML = clients[i].steps
      .map(
        (step) => `<p class="hint">${step.text}</p>
          ${step.code ? `<div class="code"><pre>${esc(step.code)}</pre><button class="btn small" data-copy="${esc(step.code)}">Copy</button></div>` : ''}`
      )
      .join('');
  };
  if (launch) showClient(0);
  const close = () => overlay.remove();
  overlay.addEventListener('click', async (e) => {
    if (e.target === overlay || e.target.closest('[data-close]')) close();
    const tab = e.target.closest('[data-client]');
    if (tab) showClient(+tab.dataset.client);
    const copy = e.target.closest('[data-copy]');
    if (copy) {
      await navigator.clipboard.writeText(copy.dataset.copy);
      toast('Copied');
    }
  });
  document.addEventListener('keydown', function onKey(e) {
    if (e.key === 'Escape') {
      close();
      document.removeEventListener('keydown', onKey);
    }
  });
  document.body.appendChild(overlay);
}

/// Setup instructions for popular MCP clients, given how to launch this program's MCP server.
function mcpClients(launch) {
  const argv = [launch.command, ...launch.args];
  const quote = (s) => (/[\s"'()&]/.test(s) ? `"${s.replace(/"/g, '\\"')}"` : s);
  const shell = argv.map(quote).join(' ');
  const server = { command: launch.command, args: launch.args };
  const mcpServers = JSON.stringify({ mcpServers: { 'resume-editor': server } }, null, 2);
  const toml = `[mcp_servers.resume-editor]\ncommand = ${JSON.stringify(launch.command)}\nargs = ${JSON.stringify(launch.args)}`;
  const vscode = JSON.stringify({ servers: { 'resume-editor': { type: 'stdio', ...server } } }, null, 2);
  return [
    {
      name: 'Claude Code',
      steps: [{ text: 'Run this in a terminal:', code: `claude mcp add --scope user resume-editor -- ${shell}` }],
    },
    {
      name: 'Codex',
      steps: [
        { text: 'Run this in a terminal (works for the Codex CLI, IDE extension and app):', code: `codex mcp add resume-editor -- ${shell}` },
        { text: 'Or add this to <code>~/.codex/config.toml</code>:', code: toml },
      ],
    },
    {
      name: 'Claude Desktop',
      steps: [
        {
          text: 'Open Settings → Developer → Edit Config, add this to <code>claude_desktop_config.json</code> and restart Claude:',
          code: mcpServers,
        },
      ],
    },
    {
      name: 'Cursor',
      steps: [{ text: 'Add this to <code>~/.cursor/mcp.json</code> (or Settings → MCP → Add new MCP server):', code: mcpServers }],
    },
    {
      name: 'VS Code',
      steps: [
        {
          text: 'For GitHub Copilot agent mode: run <b>MCP: Open User Configuration</b> from the command palette and add:',
          code: vscode,
        },
      ],
    },
    {
      name: 'Gemini CLI',
      steps: [{ text: 'Run this in a terminal:', code: `gemini mcp add --scope user resume-editor ${shell}` }],
    },
    {
      name: 'Windsurf',
      steps: [{ text: 'Add this to <code>~/.codeium/windsurf/mcp_config.json</code>:', code: mcpServers }],
    },
    {
      name: 'Other',
      steps: [
        {
          text: 'Any MCP client can run the server over stdio. Most accept this configuration format:',
          code: mcpServers,
        },
        { text: 'Or point it at this command:', code: shell },
      ],
    },
  ];
}
