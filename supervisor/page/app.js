'use strict';
const TEXT = {
  fr: {
    title: 'podcontrol superviseur', machines: 'machines', containers: 'conteneurs', events: 'événements', detail: 'détail',
    online: 'en ligne', offline: 'injoignable', connecting: 'connexion…', pending: 'à autoriser', trouble: 'en échec', full: 'disque plein',
    state: 'état', name: 'nom', cpu: 'cpu', mem: 'mémoire', disk: 'disque', since: 'depuis', type: 'type', image: 'image', ports: 'ports', restarts: 'relances', load: 'charge', address: 'adresse', version: 'version', key: 'empreinte',
    add: 'Ajouter une machine', filter: 'Filtrer par nom, adresse ou conteneur', logout: 'Se déconnecter', lang: 'English',
    empty: 'Aucune machine. Ajoutez la première : il faut podcontrol installé dessus et un accès SSH à son compte.',
    none: 'Aucun conteneur sur ce compte.', nomatch: 'Aucune machine ne correspond.', noevent: 'Rien à signaler.', stale: 'Dernières valeurs reçues avant la coupure.',
    lost: 'Le superviseur ne répond plus. Nouvel essai en cours…',
    password: 'Mot de passe', again: 'Le même, encore une fois', login: 'Se connecter', setup: 'Choisir le mot de passe', save: 'Enregistrer',
    setupText: 'Premier lancement. Ce mot de passe protège la page. Il n\'est jamais envoyé ailleurs.', code: 'Code affiché dans la fenêtre du programme',
    chars: n => 'Au moins ' + n + ' caractères', differ: 'Les deux mots de passe sont différents.',
    nameHint: 'Nom affiché (facultatif)', addressHint: 'Adresse IP ou nom', port: 'Port SSH', account: 'Compte qui possède les conteneurs',
    next: 'Continuer', wait: 'Connexion à la machine…', cancel: 'Annuler', close: 'Fermer', copy: 'Copier', copied: 'Copié',
    authorize: 'Autoriser', remove: 'Retirer cette machine', removeAsk: 'Retirer cette machine du superviseur ?',
    removeText: 'Sa clé est effacée d\'ici. Les conteneurs ne sont pas touchés. Pensez à retirer aussi la ligne qui finit par ceci, dans ~/.ssh/authorized_keys sur la machine :',
    step1: '1. Vérifier que c\'est la bonne machine', step1Text: 'Sur la machine, lancez cette commande :', step1Same: 'Elle doit afficher exactement cette empreinte :',
    step2: '2. Autoriser le superviseur', step2Text: 'Sur la machine, avec le compte', step2Text2: ', lancez cette commande. Cette clé peut seulement lire l\'état : ni terminal, ni logs, ni action.',
    confirm: 'C\'est fait, commencer', testing: 'Essai de l\'accès…',
    first: 'La machine refuse encore la clé. Lancez d\'abord la commande de l\'étape 2 avec le bon compte, puis recommencez.',
    errors: { password: 'Mot de passe refusé.', code: 'Ce code n\'est pas le bon : relisez-le dans la fenêtre du programme.', short: 'Mot de passe trop court.', invalid: 'Adresse, port ou compte non valable.', duplicate: 'Cette machine est déjà dans la liste.', unreachable: 'Machine injoignable.', failed: 'Échec.', network: 'Le superviseur ne répond pas.' },
    causes: { unreachable: 'pas de réponse en SSH', denied: 'clé refusée : la machine n\'autorise pas le superviseur', identity: 'l\'identité de la machine a changé : réinstallée, ou une autre machine répond à sa place', 'no-podcontrol': 'podcontrol absent de la machine', protocol: 'version de podcontrol incompatible', 'bad-answer': 'réponse incomprise', silent: 'plus aucune nouvelle', closed: 'connexion coupée', refused: 'demande refusée par podcontrol', 'no-ssh': 'ssh introuvable sur cet ordinateur' },
    kinds: { offline: 'machine injoignable', online: 'machine revenue', failed: 'en échec', recovered: 'rétabli', restarted: 's\'est arrêté seul, relancé par systemd', 'disk-full': 'disque presque plein', 'disk-ok': 'disque revenu à la normale' },
    states: { active: 'actif', running: 'actif', failed: 'en échec', inactive: 'arrêté', exited: 'arrêté', created: 'créé', paused: 'en pause', activating: 'démarrage', deactivating: 'arrêt en cours', 'auto-restart': 'relance…', 'not-found': 'introuvable' },
    units: ['s', 'min', 'h', 'j'],
  },
  en: {
    title: 'podcontrol supervisor', machines: 'machines', containers: 'containers', events: 'events', detail: 'details',
    online: 'online', offline: 'unreachable', connecting: 'connecting…', pending: 'to authorize', trouble: 'failed', full: 'disk full',
    state: 'state', name: 'name', cpu: 'cpu', mem: 'memory', disk: 'disk', since: 'since', type: 'type', image: 'image', ports: 'ports', restarts: 'restarts', load: 'load', address: 'address', version: 'version', key: 'fingerprint',
    add: 'Add a machine', filter: 'Filter by name, address or container', logout: 'Log out', lang: 'Français',
    empty: 'No machine yet. Add the first one: it needs podcontrol installed and SSH access to its account.',
    none: 'No container in this account.', nomatch: 'No machine matches.', noevent: 'Nothing to report.', stale: 'Last values received before the connection was lost.',
    lost: 'The supervisor is not answering. Trying again…',
    password: 'Password', again: 'Same password again', login: 'Log in', setup: 'Choose the password', save: 'Save',
    setupText: 'First start. This password protects the page. It is never sent anywhere else.', code: 'Code shown in the program window',
    chars: n => 'At least ' + n + ' characters', differ: 'The two passwords are different.',
    nameHint: 'Display name (optional)', addressHint: 'IP address or name', port: 'SSH port', account: 'Account that owns the containers',
    next: 'Continue', wait: 'Connecting to the machine…', cancel: 'Cancel', close: 'Close', copy: 'Copy', copied: 'Copied',
    authorize: 'Authorize', remove: 'Remove this machine', removeAsk: 'Remove this machine from the supervisor?',
    removeText: 'Its key is deleted here. The containers are not touched. Remember to remove the line ending with this, in ~/.ssh/authorized_keys on the machine:',
    step1: '1. Check that it is the right machine', step1Text: 'On the machine, run this command:', step1Same: 'It must show exactly this fingerprint:',
    step2: '2. Authorize the supervisor', step2Text: 'On the machine, with the account', step2Text2: ', run this command. This key can only read the state: no terminal, no logs, no action.',
    confirm: 'Done, start', testing: 'Testing access…',
    first: 'The machine still refuses the key. First run the command of step 2 with the right account, then try again.',
    errors: { password: 'Wrong password.', code: 'Wrong code: read it again in the program window.', short: 'Password too short.', invalid: 'Invalid address, port or account.', duplicate: 'This machine is already in the list.', unreachable: 'Machine unreachable.', failed: 'Failed.', network: 'The supervisor is not answering.' },
    causes: { unreachable: 'no answer over SSH', denied: 'key refused: the machine does not authorize the supervisor', identity: 'the machine\'s identity has changed: reinstalled, or another machine is answering instead', 'no-podcontrol': 'podcontrol is not on the machine', protocol: 'incompatible podcontrol version', 'bad-answer': 'answer not understood', silent: 'no more news', closed: 'connection closed', refused: 'request refused by podcontrol', 'no-ssh': 'ssh not found on this computer' },
    kinds: { offline: 'machine unreachable', online: 'machine back', failed: 'failed', recovered: 'recovered', restarted: 'stopped by itself, restarted by systemd', 'disk-full': 'disk almost full', 'disk-ok': 'disk back to normal' },
    states: {},
    units: ['s', 'min', 'h', 'd'],
  },
};
let lang = localStorage.getItem('lang') || (navigator.language.startsWith('fr') ? 'fr' : 'en');
let T = TEXT[lang];
const root = document.getElementById('root');
const machines = new Map();
let events = [], selected = null, filter = '', source = null, minPassword = 10;

// Tout texte reçu passe par textContent : il n'est jamais lu comme du HTML.
function h(tag, props = {}, ...children) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'class') e.className = v;
    else if (v === true) e.setAttribute(k, '');
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  e.append(...children.flat(Infinity).filter(c => c != null));
  return e;
}

async function api(method, path, body) {
  let answer;
  try {
    answer = await fetch('/api/' + path, { method, headers: body ? { 'content-type': 'application/json' } : {}, body: body && JSON.stringify(body) });
  } catch { throw { error: 'network' }; }
  const data = await answer.json().catch(() => ({ error: 'failed' }));
  if (answer.status === 401) { start(); throw data; }
  if (!answer.ok) throw data;
  return data;
}
const explain = e => e.error === 'denied' ? T.first : (T.errors[e.error] || T.causes[e.error] || T.errors.failed) + (e.detail ? ' (' + e.detail + ')' : '');

function duration(seconds) {
  const s = Math.max(0, Math.round(seconds)), u = T.units;
  if (s < 60) return s + ' ' + u[0];
  if (s < 3600) return Math.floor(s / 60) + ' ' + u[1];
  if (s < 86400) return Math.floor(s / 3600) + ' ' + u[2] + ' ' + Math.floor(s % 3600 / 60) + ' ' + u[1];
  return Math.floor(s / 86400) + ' ' + u[3] + ' ' + Math.floor(s % 86400 / 3600) + ' ' + u[2];
}
// Mêmes unités que podcontrol : 1024 pour la machine, 1000 pour les conteneurs (Podman).
const size = (n, k = 1000) => n == null ? '' : n >= k ** 3 ? (n / k ** 3).toFixed(2) + ' G' : (n / k ** 2).toFixed(n < 10 * k ** 2 ? 1 : 0) + ' M';
const NS = 'http://www.w3.org/2000/svg';
function gauge(percent, title) {
  if (percent == null) return h('span', { class: 'soft' }, '–');
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 64 8'); svg.setAttribute('aria-hidden', 'true');
  for (const [name, width] of [['track', 64], ['fill', Math.min(100, Math.max(0, percent)) * .64]]) {
    const r = document.createElementNS(NS, 'rect');
    for (const [k, v] of Object.entries({ class: name, width, height: 8, rx: 2 })) r.setAttribute(k, v);
    svg.append(r);
  }
  return h('span', { class: 'gauge' + (percent > 90 ? ' high' : ''), title }, svg, h('span', {}, Math.round(percent) + ' %'));
}

/* Lecture d'une machine */
const list = m => Object.entries(m.containers).sort(([a, x], [b, y]) => (y.failed === true) - (x.failed === true) || a.localeCompare(b));
const failing = m => list(m).filter(([, c]) => c.failed === true).length;
const running = m => list(m).filter(([, c]) => c.state === 'active' || c.state === 'running').length;
function health(m) {
  if (m.link === 'offline') return ['bad', '✕', T.offline];
  if (m.link !== 'online') return ['wait', '◌', T[m.link]];
  if (failing(m)) return ['bad', '▲', failing(m) + ' ' + T.trouble];
  if ((m.info.machine?.disk ?? 0) > 90) return ['bad', '▲', T.full];
  return ['good', '●', T.online];
}
const state = ([kind, mark, text]) => h('span', { class: kind }, h('span', { class: 'mark', 'aria-hidden': 'true' }, mark), text);
const memory = m => m.info.machine ? m.info.machine.mem_used / m.info.machine.mem_total * 100 : null;

/* Écrans d'entrée */
function alone(title, fields, button, submit) {
  const error = h('p', { class: 'error', role: 'alert' });
  const go = h('button', { class: 'main' }, button);
  const form = h('form', { onsubmit: async e => {
    e.preventDefault(); go.disabled = true; error.textContent = '';
    try { await submit(form); } catch (x) { error.textContent = typeof x === 'string' ? x : explain(x); }
    go.disabled = false;
  } }, fields, error, go);
  root.replaceChildren(h('div', { class: 'alone' }, h('fieldset', { class: 'machines' }, h('legend', {}, title), form),
    h('button', { onclick: () => { setLang(); start(); } }, T.lang)));
  (form.querySelector('input:not([value])') || form.querySelector('input')).focus();
}
const field = (label, props) => h('label', {}, label, h('input', props));

async function start() {
  source?.close(); source = null;
  document.documentElement.lang = lang;
  document.title = T.title;
  let s;
  try { s = await api('GET', 'session'); } catch { root.replaceChildren(h('p', { class: 'lost' }, T.lost)); return setTimeout(start, 3000); }
  minPassword = s.min_password;
  if (s.setup) {
    const code = new URLSearchParams(location.hash.slice(1)).get('setup');
    return alone(T.setup, [h('p', {}, T.setupText),
      field(T.code, { name: 'code', value: code, required: true, autocomplete: 'off' }),
      field(T.password + ' (' + T.chars(minPassword) + ')', { name: 'password', type: 'password', required: true, minlength: minPassword, autocomplete: 'new-password' }),
      field(T.again, { name: 'again', type: 'password', required: true, autocomplete: 'new-password' })], T.save, async f => {
      if (f.elements.password.value !== f.elements.again.value) throw T.differ;
      await api('POST', 'setup', { code: f.elements.code.value, password: f.elements.password.value });
      history.replaceState(null, '', '/'); await start();
    });
  }
  if (!s.open) return alone(T.title, [field(T.password, { name: 'password', type: 'password', required: true, autocomplete: 'current-password' })], T.login,
    async f => { await api('POST', 'login', { password: f.elements.password.value }); await start(); });
  layout(); listen();
}

/* Nouvelles en direct : l'état complet est relu à chaque (re)connexion. */
async function reload() {
  const s = await api('GET', 'state');
  machines.clear(); s.machines.forEach(m => machines.set(m.config.id, m)); events = s.events; draw();
}
function listen() {
  source = new EventSource('/api/news');
  source.onopen = () => { $('lost').hidden = true; reload().catch(() => {}); };
  source.onerror = () => { $('lost').hidden = false; if (source.readyState === EventSource.CLOSED) setTimeout(start, 3000); };
  source.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.type === 'machine') machines.set(m.machine.config.id, m.machine);
    else if (m.type === 'removed') machines.delete(m.id);
    else if (m.type === 'event') { events.push(m.event); events = events.slice(-500); }
    else return reload().catch(() => {});
    schedule();
  };
}
let planned = false;
function schedule() { if (!planned) { planned = true; setTimeout(() => { planned = false; draw(); }, 300); } }

/* Écran principal */
const $ = id => document.getElementById(id);
const head = names => h('thead', {}, h('tr', {}, names.map(([n, c]) => h('th', { class: c || '', scope: 'col' }, n))));
function layout() {
  rows.clear();
  root.replaceChildren(
    h('div', { class: 'lost', id: 'lost', role: 'status', hidden: true }, T.lost),
    h('header', {}, h('h1', {}, T.title), h('span', { id: 'counts', class: 'soft' }), h('span', { class: 'space' }),
      h('button', { class: 'main', onclick: addDialog }, T.add),
      h('button', { onclick: () => { setLang(); document.documentElement.lang = lang; document.title = T.title; layout(); draw(); } }, T.lang),
      h('button', { onclick: async () => { await api('POST', 'logout').catch(() => {}); machines.clear(); events = []; start(); } }, T.logout)),
    h('div', { class: 'columns' },
      h('fieldset', { class: 'machines' }, h('legend', {}, T.machines),
        h('div', { class: 'tools' }, h('input', { type: 'search', placeholder: T.filter, 'aria-label': T.filter, value: filter, oninput: e => { filter = e.target.value; draw(); } })),
        h('div', { class: 'scroll' }, h('table', {}, head([[T.name], [T.state], [T.containers, 'num'], [T.cpu], [T.mem], [T.disk]]), h('tbody', { id: 'list' }))),
        h('p', { id: 'empty', class: 'soft' })),
      h('fieldset', { class: 'detail' }, h('legend', {}, T.detail), h('div', { id: 'detail' }))),
    h('fieldset', { class: 'events' }, h('legend', {}, T.events), h('div', { class: 'scroll' }, h('table', {}, h('tbody', { id: 'events' }))), h('p', { id: 'noevent', class: 'soft' }, T.noevent)));
}
function setLang() { lang = lang === 'fr' ? 'en' : 'fr'; T = TEXT[lang]; localStorage.setItem('lang', lang); }

// Les lignes sont gardées d'un affichage à l'autre, pour ne perdre ni le clavier ni le défilement.
const rows = new Map();
function row(m) {
  const id = m.config.id;
  if (!rows.has(id)) {
    const pick = () => { selected = id; draw(); };
    const name = h('button', { class: 'name', onclick: pick });
    rows.set(id, h('tr', { onclick: pick }, h('td', {}, name), h('td'), h('td', { class: 'num' }), h('td'), h('td'), h('td')));
  }
  const tr = rows.get(id), c = tr.cells, x = m.info.machine, old = m.link !== 'online';
  tr.className = id === selected ? 'on' : '';
  c[0].firstChild.textContent = m.config.name;
  c[1].replaceChildren(state(health(m)));
  c[2].textContent = m.info.protocol ? running(m) + '/' + list(m).length : '–';
  c[3].replaceChildren(gauge(old ? null : x?.cpu));
  c[4].replaceChildren(gauge(old ? null : memory(m), x && size(x.mem_used, 1024) + ' / ' + size(x.mem_total, 1024)));
  c[5].replaceChildren(gauge(old ? null : x?.disk));
  return tr;
}
function draw() {
  if (!$('list')) return;
  const all = [...machines.values()], rank = { bad: 0, wait: 1, good: 2 };
  if (!machines.has(selected)) selected = null;
  const words = filter.trim().toLowerCase();
  const shown = all.filter(m => [m.config.name, m.config.address, m.config.account, ...Object.keys(m.containers)].some(t => t.toLowerCase().includes(words)))
    .sort((a, b) => rank[health(a)[0]] - rank[health(b)[0]] || a.config.name.localeCompare(b.config.name));
  const wanted = shown.map(row), body = $('list');
  for (const [id] of rows) if (!machines.has(id)) rows.delete(id);
  wanted.forEach((tr, i) => { if (body.children[i] !== tr) body.insertBefore(tr, body.children[i] || null); });
  while (body.children.length > wanted.length) body.lastChild.remove();
  $('empty').textContent = !all.length ? T.empty : shown.length ? '' : T.nomatch;

  const sum = f => all.reduce((n, m) => n + f(m), 0), up = all.filter(m => m.link === 'online');
  $('counts').textContent = up.length + '/' + all.length + ' ' + T.online + ' · ' + sum(m => list(m).length) + ' ' + T.containers + ' · ' + sum(failing) + ' ' + T.trouble;

  const m = machines.get(selected) || shown[0];
  $('detail').replaceChildren(...(m ? detail(m) : []));
  $('events').replaceChildren(...events.slice().reverse().map(e => h('tr', {},
    h('td', { class: 'soft' }, new Date(e.time * 1000).toLocaleString(lang, { dateStyle: 'short', timeStyle: 'medium' })),
    h('td', {}, state([['recovered', 'online', 'disk-ok'].includes(e.kind) ? 'good' : e.kind === 'restarted' ? 'wait' : 'bad', ['recovered', 'online', 'disk-ok'].includes(e.kind) ? '●' : '▲', e.name])),
    h('td', { class: 'long' }, e.kind === 'offline' ? T.kinds.offline + ' : ' + (T.causes[e.subject] || e.subject) : [e.subject.replace(/^\w+\//, ''), T.kinds[e.kind] || e.kind].filter(Boolean).join(' ')))));
  $('noevent').hidden = events.length > 0;
}
function detail(m) {
  const c = m.config, x = m.info.machine;
  const facts = [[T.name, h('b', {}, c.name)], [T.state, state(health(m))], [T.since, duration(Date.now() / 1000 - m.since)], [T.address, c.account + '@' + c.address + (c.port === 22 ? '' : ':' + c.port)]];
  if (m.cause) facts.push(['', (T.causes[m.cause] || m.cause) + (m.detail && m.cause !== 'closed' ? ' (' + m.detail + ')' : '')]);
  else if (m.detail) facts.push(['', m.detail]);
  if (x) facts.push([T.mem, size(x.mem_used, 1024) + ' / ' + size(x.mem_total, 1024)], [T.load, (x.load || []).join('  ') + '  (' + x.cores + ' cpu)'], [T.version, m.info.version || '']);
  const metrics = m.info.metrics || {};
  return [
    h('dl', { class: 'facts' }, facts.flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)])),
    m.link === 'pending' ? h('p', {}, h('button', { class: 'main', onclick: () => trustDialog(m) }, T.authorize)) : null,
    m.link === 'offline' && x ? h('p', { class: 'soft' }, T.stale) : null,
    m.info.protocol ? list(m).length ? h('div', { class: 'scroll' }, h('table', {}, head([[T.containers], [T.state], [T.cpu, 'num'], [T.mem, 'num'], [T.restarts, 'num'], [T.ports], [T.image]]),
      h('tbody', {}, list(m).map(([id, k]) => { const v = metrics[id] || {}, ok = k.state === 'active' || k.state === 'running';
        return h('tr', {}, h('td', { title: id }, id.replace(/^\w+\//, '')), h('td', {}, state([k.failed ? 'bad' : ok ? 'good' : 'soft', k.failed ? '▲' : ok ? '●' : '○', T.states[k.state] || String(k.state)])),
          h('td', { class: 'num' }, v.cpu == null ? '' : v.cpu + ' %'), h('td', { class: 'num' }, size(v.mem)), h('td', { class: 'num' }, String(k.restarts ?? '')), h('td', { class: 'soft' }, String(k.ports ?? '')), h('td', { class: 'soft' }, String(k.image ?? ''))); })))) : h('p', { class: 'soft' }, T.none) : null,
    h('div', { class: 'actions' }, h('button', { onclick: () => removeDialog(m) }, T.remove)),
  ].filter(Boolean);
}

/* Fenêtres */
function dialog(title, ...content) {
  const d = h('dialog', { onclose: () => d.remove() }, h('h2', {}, title), content);
  document.body.append(d); d.showModal(); return d;
}
const closeOf = e => e.target.closest('dialog').close();
function command(text) {
  const b = h('button', { type: 'button', onclick: async () => { await navigator.clipboard.writeText(text); b.textContent = T.copied; setTimeout(() => b.textContent = T.copy, 1500); } }, T.copy);
  return [h('pre', {}, text), b];
}
function addDialog() {
  const error = h('p', { class: 'error', role: 'alert' }), go = h('button', { class: 'main' }, T.next);
  const form = h('form', { onsubmit: async e => {
    e.preventDefault(); const f = form.elements; go.disabled = true; error.textContent = ''; go.textContent = T.wait;
    try {
      const m = await api('POST', 'machines', { name: f.name.value, address: f.address.value, port: +f.port.value, account: f.account.value });
      machines.set(m.config.id, m); selected = m.config.id; draw(); d.close(); trustDialog(m);
    } catch (x) { error.textContent = explain(x); }
    go.disabled = false; go.textContent = T.next;
  } },
    h('div', { class: 'pair' }, field(T.addressHint, { name: 'address', required: true, autocomplete: 'off', spellcheck: 'false' }), field(T.port, { name: 'port', type: 'number', min: 1, max: 65535, value: 22, required: true })),
    field(T.account, { name: 'account', required: true, autocomplete: 'off', spellcheck: 'false' }), field(T.nameHint, { name: 'name', autocomplete: 'off', maxlength: 60 }), error,
    h('div', { class: 'actions' }, h('button', { type: 'button', onclick: closeOf }, T.cancel), go));
  const d = dialog(T.add, form);
}
function trustDialog(m) {
  const c = m.config, error = h('p', { class: 'error', role: 'alert' });
  const line = 'restrict,command=".local/bin/podcontrol remote" ' + c.public_key;
  dialog(c.name,
    h('h3', {}, T.step1), h('p', {}, T.step1Text), command('ssh-keygen -lf /etc/ssh/ssh_host_' + c.key_type + '_key.pub'), h('p', {}, T.step1Same), h('pre', { class: 'finger' }, c.fingerprint),
    h('h3', {}, T.step2), h('p', {}, T.step2Text + ' ', h('b', {}, c.account), T.step2Text2),
    command("mkdir -p ~/.ssh && chmod 700 ~/.ssh && printf '\\n%s\\n' '" + line + "' >> ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys"), error,
    h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.close), h('button', { class: 'main', onclick: async e => {
      const go = e.target; go.disabled = true; go.textContent = T.testing; error.textContent = '';
      try { await api('POST', 'machines/' + c.id + '/trust', { fingerprint: c.fingerprint }); closeOf(e); } catch (x) { error.textContent = explain(x); }
      go.disabled = false; go.textContent = T.confirm;
    } }, T.confirm)));
}
function removeDialog(m) {
  const error = h('p', { class: 'error', role: 'alert' });
  dialog(T.removeAsk, h('p', {}, h('b', {}, m.config.name)), h('p', {}, T.removeText), h('pre', {}, 'podcontrol-supervisor-' + m.config.id), error,
    h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.cancel), h('button', { class: 'main', onclick: async e => {
      try { await api('DELETE', 'machines/' + m.config.id); machines.delete(m.config.id); draw(); closeOf(e); } catch (x) { error.textContent = explain(x); }
    } }, T.remove)));
}
start();
