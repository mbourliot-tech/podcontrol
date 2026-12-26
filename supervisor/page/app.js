'use strict';
const TEXT = {
  fr: {
    alerts: 'Alertes sur votre téléphone ou votre messagerie', alertsWhat: 'Un message part quand un conteneur ou une machine tombe en panne ou revient, et quand un disque est presque plein, même si cette page est fermée.', alertsUrl: 'Adresse ntfy, Discord, Slack ou webhook', alertsHint: 'Par exemple https://ntfy.sh/ suivi d\'un nom long et difficile à deviner : ceux qui le connaissent peuvent lire vos alertes.', alertsOn: 'Envoyées vers', alertsSave: 'Essayer et enregistrer', alertsTest: 'Envoyer un essai', alertsOff: 'Ne plus envoyer', alertsSent: 'Essai envoyé', alertsFail: 'Le dernier envoi a échoué :',
    settings: 'Réglages', network: 'Accès depuis le réseau local', netOff: 'Coupé : la page ne s\'ouvre que sur ce PC.', netOn: 'Ouvert : la page s\'ouvre aussi depuis les autres appareils de votre réseau, à cette adresse :', netWho: 'La connexion est chiffrée et les adresses d\'Internet sont refusées. Toute personne du réseau qui a votre mot de passe aura les mêmes droits que vous.', netFire: 'Windows peut demander une autorisation : acceptez pour les réseaux privés. Si la page ne s\'ouvre pas depuis un autre appareil, vérifiez dans les paramètres de Windows que votre réseau est classé « privé ».', netWarn: 'La première fois, le navigateur affiche un avertissement : c\'est normal, le certificat est fait par ce programme. Avant de continuer, vérifiez dans le navigateur que son empreinte SHA-256 est celle-ci :', netOpen: 'Ouvrir au réseau local', netClose: 'Couper l\'accès', netHere: 'Se règle seulement sur la machine du superviseur. Sous Linux : podcontrol-supervisor install', netFail: 'Ouverture impossible :',
    alive: 'En marche', dead: 'Ne répond plus', aliveText: 'Le superviseur fonctionne. Dernier signe de vie :', deadText: 'Aucun signe de vie du superviseur depuis :',
    group: 'Groupe (facultatif)', groupHint: 'production, essais, client…', allGroups: 'Toutes', noGroup: 'Sans groupe', groups: 'Groupes', manyOffline: n => n + ' machines injoignables', manyOnline: n => n + ' machines revenues',
    open: 'Ouvrir podcontrol', opened: 'podcontrol s\'ouvre dans un terminal', openText: 'Lancez cette commande dans un terminal de votre ordinateur :', linkHow: 'Pour que le terminal s\'ouvre tout seul, il faut podcontrol-supervisor sur ce PC : clic droit sur son icône près de l\'horloge, puis « Ouvrir le terminal depuis un autre superviseur ». À faire une seule fois.', linkOr: 'Sinon, lancez cette commande vous-même :', linkAsked: 'Ouverture demandée à ce PC.', linkNot: 'Rien ne s\'ouvre ?', openWhy: 'Une page web n\'a pas le droit d\'ouvrir elle-même un terminal sur votre ordinateur. La commande utilise votre accès SSH ; la clé du superviseur, limitée, ne permet pas d\'ouvrir de terminal.', wrongAccount: 'Rien n\'est fait. Lancez cette commande avec le compte ', edit: 'Modifier', editTitle: 'Modifier la machine', userKey: 'Votre clé SSH pour ouvrir podcontrol (facultatif)', userKeyText: 'Chemin de la clé sur ce PC, par exemple ~/.ssh/id_ed25519. Vide : votre configuration SSH, ou le mot de passe du compte.', accountText: 'Avec un autre compte, il faudra autoriser le superviseur à nouveau.',
    renew: 'Vérifier la nouvelle identité', renewTitle: 'La machine a changé d\'identité', renewText: 'C\'est normal si vous l\'avez réinstallée. Sinon, arrêtez-vous là : une autre machine répond peut-être à sa place.', renewText2: 'Si vous continuez, vous devrez vérifier sa nouvelle empreinte et autoriser le superviseur, comme pour une nouvelle machine. Les courbes sont gardées.', renewGo: 'Je l\'ai réinstallée, continuer',
    changePassword: 'Changer le mot de passe', oldPassword: 'Mot de passe actuel', newPassword: 'Nouveau mot de passe', passwordDone: 'Mot de passe changé, les autres sessions sont fermées',
    ranges: { 7200: '2 heures', 86400: '24 heures', 604800: '7 jours' }, average: p => 'moyenne ' + p, period: 'Période des courbes',
    logs: 'Logs', refresh: 'Actualiser', search: 'Chercher dans les logs', nologs: 'Aucune ligne.', loading: 'Lecture des logs…', actionsCol: 'Actions',
    verbs: { start: 'Lancer', stop: 'Arrêter', restart: 'Relancer' }, sure: { stop: n => 'Arrêter ' + n + ' ?', restart: n => 'Relancer ' + n + ' ?' }, sureText: { stop: 'Il ne répondra plus jusqu\'à ce que vous le relanciez.', restart: 'Il ne répondra plus pendant quelques secondes.' },
    asked: { start: n => 'Lancement de ' + n + ' demandé', stop: n => n + ' est arrêté', restart: n => 'Relance de ' + n + ' demandée' }, working: 'En cours…',
    rights: 'Autorisations', rightLogs: 'Lire les logs', rightActions: 'Lancer, arrêter, relancer', yes: 'autorisé', no: 'non autorisé', change: 'Changer',
    rightsText: 'C\'est la machine qui décide, dans la ligne de la clé du superviseur. Choisissez, puis lancez cette commande sur la machine avec le compte', logsWarn: 'Les logs peuvent contenir des adresses ou des identifiants.', check: 'C\'est fait, vérifier', checking: 'Vérification…', notyet: 'La machine n\'a pas pris ce choix en compte : vérifiez que la commande a été lancée avec le bon compte.', saved: 'Autorisations à jour',
    old: 'Installez d\'abord podcontrol 0.2.0 ou plus récent sur cette machine.',
    role: 'Superviseur', fine: 'Tout fonctionne', fineText: 'Aucune machine ni aucun conteneur en panne.', look: n => n > 1 ? n + ' points à regarder' : '1 point à regarder', more: n => 'et ' + n + ' de plus',
    machinesUp: 'Machines en ligne', containersUp: 'Conteneurs actifs', day: 'Événements sur 24 heures', offlineN: 'injoignable', pendingN: 'en attente', failedN: 'en échec', stoppedN: 'arrêté', activeN: 'actif', unknownN: 'sans nouvelles',
    cards: 'Cartes', list: 'Liste', theme: 'Changer de thème', back: 'Toutes les machines', processor: 'Processeur', values: 'Voir les valeurs', time: 'Heure', ago: d => 'il y a ' + d, now: 'maintenant', first1: 'Aucune machine pour l\'instant',
    drawing: 'La courbe se dessine au fil des mesures, une toutes les 30 secondes.', connected: 'Connectée depuis', cores: n => n + ' cœurs', about: 'Machine',
    title: 'podcontrol superviseur', machines: 'Machines', containers: 'Conteneurs', events: 'Événements',
    online: 'en ligne', offline: 'injoignable', connecting: 'connexion…', pending: 'à autoriser', trouble: 'en échec', full: 'disque plein',
    state: 'État', name: 'Nom', mem: 'Mémoire', disk: 'Disque', image: 'Image', ports: 'Ports', restarts: 'Relances', load: 'Charge', address: 'Adresse', version: 'Version',
    add: 'Ajouter une machine', filter: 'Filtrer par nom, adresse, groupe ou conteneur', logout: 'Se déconnecter', lang: 'English',
    empty: 'Ajoutez la première : il faut podcontrol installé dessus et un accès SSH à son compte.',
    none: 'Aucun conteneur sur ce compte.', nomatch: 'Aucune machine ne correspond.', noevent: 'Rien à signaler.', stale: 'Dernières valeurs reçues avant la coupure.',
    lost: 'Le superviseur ne répond plus. Nouvel essai en cours…',
    password: 'Mot de passe', again: 'Le même, encore une fois', login: 'Se connecter', setup: 'Choisir le mot de passe', save: 'Enregistrer',
    setupText: 'Premier lancement. Ce mot de passe protège la page. Il n\'est jamais envoyé ailleurs.', code: 'Code du premier lancement',
    chars: n => 'Au moins ' + n + ' caractères', differ: 'Les deux mots de passe sont différents.',
    nameHint: 'Nom affiché (facultatif)', addressHint: 'Adresse IP ou nom', port: 'Port SSH', account: 'Compte qui possède les conteneurs',
    next: 'Continuer', wait: 'Connexion à la machine…', cancel: 'Annuler', close: 'Fermer', copy: 'Copier', copied: 'Copié',
    authorize: 'Autoriser', remove: 'Retirer cette machine', removeAsk: 'Retirer cette machine du superviseur ?',
    removeText: 'Sa clé est effacée d\'ici. Les conteneurs ne sont pas touchés. Pensez à retirer aussi la ligne qui finit par ceci, dans ~/.ssh/authorized_keys sur la machine :',
    step1: '1. Vérifier que c\'est la bonne machine', step1Text: 'Sur la machine, lancez cette commande :', step1Same: 'Elle doit afficher exactement cette empreinte :',
    step2: '2. Autoriser le superviseur', step2Text: 'Sur la machine, avec le compte', step2Text2: ', lancez cette commande. Cette clé peut seulement lire l\'état : ni terminal, ni logs, ni action. Vous pourrez autoriser les logs et les actions plus tard.',
    confirm: 'C\'est fait, commencer', testing: 'Essai de l\'accès…',
    first: 'La machine refuse encore la clé. Lancez d\'abord la commande de l\'étape 2 avec le bon compte, puis recommencez.',
    errors: { password: 'Mot de passe refusé.', code: 'Ce code n\'est pas le bon : ouvrez la page depuis l\'icône près de l\'horloge, il se remplit tout seul.', short: 'Mot de passe trop court.', invalid: 'Adresse, port ou compte non valable.', duplicate: 'Cette machine est déjà dans la liste.', unreachable: 'Machine injoignable.', failed: 'Échec.', 'alert-address': 'Indiquez une adresse complète, qui commence par https://', 'alert-failed': 'Le message n\'est pas parti.', network: 'Le superviseur ne répond pas.', 'no-key': 'Ce fichier de clé n\'existe pas sur ce PC. Indiquez un chemin complet.', 'logs-not-allowed': 'La machine n\'autorise pas la lecture des logs.', 'actions-not-allowed': 'La machine n\'autorise pas les actions.', 'unknown-container': 'Ce conteneur n\'existe plus.', 'bad-request': 'podcontrol est trop ancien sur cette machine.' },
    causes: { unreachable: 'pas de réponse en SSH', denied: 'clé refusée : la machine n\'autorise pas le superviseur', identity: 'l\'identité de la machine a changé : réinstallée, ou une autre machine répond à sa place', 'no-podcontrol': 'podcontrol absent de la machine', protocol: 'version de podcontrol incompatible', 'bad-answer': 'réponse incomprise', silent: 'plus aucune nouvelle', closed: 'connexion coupée', refused: 'demande refusée par podcontrol', 'no-ssh': 'ssh introuvable sur cet ordinateur' },
    kinds: { identity: 'nouvelle identité à vérifier', start: 'lancé depuis le superviseur', stop: 'arrêté depuis le superviseur', restart: 'relancé depuis le superviseur', 'action-failed': ': l\'action demandée a échoué', offline: 'machine injoignable', online: 'machine revenue', failed: 'en échec', recovered: 'rétabli', restarted: 's\'est arrêté seul, relancé par systemd', 'disk-full': 'disque presque plein', 'disk-ok': 'disque revenu à la normale' },
    states: { active: 'actif', running: 'actif', failed: 'en échec', inactive: 'arrêté', exited: 'arrêté', created: 'créé', paused: 'en pause', activating: 'démarrage', deactivating: 'arrêt en cours', 'auto-restart': 'relance…', 'not-found': 'introuvable' },
    units: ['s', 'min', 'h', 'j'],
  },
  en: {
    alerts: 'Alerts on your phone or chat', alertsWhat: 'A message is sent when a container or a machine fails or recovers, and when a disk is almost full, even if this page is closed.', alertsUrl: 'ntfy, Discord, Slack or webhook address', alertsHint: 'For example https://ntfy.sh/ followed by a long name that is hard to guess: anyone who knows it can read your alerts.', alertsOn: 'Sent to', alertsSave: 'Test and save', alertsTest: 'Send a test', alertsOff: 'Stop sending', alertsSent: 'Test sent', alertsFail: 'The last message could not be sent:',
    settings: 'Settings', network: 'Access from the local network', netOff: 'Off: the page only opens on this PC.', netOn: 'On: the page also opens from the other devices of your network, at this address:', netWho: 'The connection is encrypted and Internet addresses are refused. Anyone on the network who has your password will have the same rights as you.', netFire: 'Windows may ask for a permission: accept for private networks. If the page does not open from another device, check in the Windows settings that your network is set to "private".', netWarn: 'The first time, the browser shows a warning: this is normal, the certificate is made by this program. Before you continue, check in the browser that its SHA-256 fingerprint is this one:', netOpen: 'Open to the local network', netClose: 'Turn off access', netHere: 'Can only be changed on the supervisor\'s machine. On Linux: podcontrol-supervisor install', netFail: 'Could not open:',
    alive: 'Running', dead: 'Not responding', aliveText: 'The supervisor is running. Last sign of life:', deadText: 'No sign of life from the supervisor since:',
    group: 'Group (optional)', groupHint: 'production, tests, client…', allGroups: 'All', noGroup: 'No group', groups: 'Groups', manyOffline: n => n + ' machines unreachable', manyOnline: n => n + ' machines back',
    open: 'Open podcontrol', opened: 'podcontrol is opening in a terminal', openText: 'Run this command in a terminal on your computer:', linkHow: 'For the terminal to open by itself, podcontrol-supervisor must be on this PC: right-click its icon near the clock, then "Open the terminal from another supervisor". Only once.', linkOr: 'Or run this command yourself:', linkAsked: 'Asked this PC to open the terminal.', linkNot: 'Nothing opens?', openWhy: 'A web page is not allowed to open a terminal on your computer by itself. The command uses your own SSH access; the key of the supervisor is restricted and cannot open a terminal.', wrongAccount: 'Nothing done. Run this command with the account ', edit: 'Edit', editTitle: 'Edit the machine', userKey: 'Your SSH key to open podcontrol (optional)', userKeyText: 'Path of the key on this PC, for example ~/.ssh/id_ed25519. Empty: your SSH configuration, or the password of the account.', accountText: 'With another account, the supervisor must be authorized again.',
    renew: 'Check the new identity', renewTitle: 'The machine\'s identity has changed', renewText: 'This is normal if you reinstalled it. If not, stop here: another machine may be answering instead.', renewText2: 'If you continue, you will have to check its new fingerprint and authorize the supervisor, as for a new machine. The curves are kept.', renewGo: 'I reinstalled it, continue',
    changePassword: 'Change the password', oldPassword: 'Current password', newPassword: 'New password', passwordDone: 'Password changed, other sessions are closed',
    ranges: { 7200: '2 hours', 86400: '24 hours', 604800: '7 days' }, average: p => 'average ' + p, period: 'Period of the curves',
    logs: 'Logs', refresh: 'Refresh', search: 'Search the logs', nologs: 'No line.', loading: 'Reading the logs…', actionsCol: 'Actions',
    verbs: { start: 'Start', stop: 'Stop', restart: 'Restart' }, sure: { stop: n => 'Stop ' + n + '?', restart: n => 'Restart ' + n + '?' }, sureText: { stop: 'It will not answer until you start it again.', restart: 'It will not answer for a few seconds.' },
    asked: { start: n => 'Start of ' + n + ' requested', stop: n => n + ' is stopped', restart: n => 'Restart of ' + n + ' requested' }, working: 'Working…',
    rights: 'Permissions', rightLogs: 'Read the logs', rightActions: 'Start, stop, restart', yes: 'allowed', no: 'not allowed', change: 'Change',
    rightsText: 'The machine decides, in the line of the supervisor\'s key. Choose, then run this command on the machine with the account', logsWarn: 'Logs may contain addresses or credentials.', check: 'Done, check', checking: 'Checking…', notyet: 'The machine did not take this choice into account: check that the command was run with the right account.', saved: 'Permissions updated',
    old: 'First install podcontrol 0.2.0 or later on this machine.',
    role: 'Supervisor', fine: 'Everything is running', fineText: 'No machine or container is down.', look: n => n > 1 ? n + ' things to look at' : '1 thing to look at', more: n => 'and ' + n + ' more',
    machinesUp: 'Machines online', containersUp: 'Containers running', day: 'Events over 24 hours', offlineN: 'unreachable', pendingN: 'waiting', failedN: 'failed', stoppedN: 'stopped', activeN: 'running', unknownN: 'no news',
    cards: 'Cards', list: 'List', theme: 'Change theme', back: 'All machines', processor: 'Processor', values: 'Show values', time: 'Time', ago: d => d + ' ago', now: 'now', first1: 'No machine yet',
    drawing: 'The curve is drawn as measurements arrive, one every 30 seconds.', connected: 'Connected for', cores: n => n + ' cores', about: 'Machine',
    title: 'podcontrol supervisor', machines: 'Machines', containers: 'Containers', events: 'Events',
    online: 'online', offline: 'unreachable', connecting: 'connecting…', pending: 'to authorize', trouble: 'failed', full: 'disk full',
    state: 'State', name: 'Name', mem: 'Memory', disk: 'Disk', image: 'Image', ports: 'Ports', restarts: 'Restarts', load: 'Load', address: 'Address', version: 'Version',
    add: 'Add a machine', filter: 'Filter by name, address, group or container', logout: 'Log out', lang: 'Français',
    empty: 'Add the first one: it needs podcontrol installed and SSH access to its account.',
    none: 'No container in this account.', nomatch: 'No machine matches.', noevent: 'Nothing to report.', stale: 'Last values received before the connection was lost.',
    lost: 'The supervisor is not answering. Trying again…',
    password: 'Password', again: 'Same password again', login: 'Log in', setup: 'Choose the password', save: 'Save',
    setupText: 'First start. This password protects the page. It is never sent anywhere else.', code: 'First start code',
    chars: n => 'At least ' + n + ' characters', differ: 'The two passwords are different.',
    nameHint: 'Display name (optional)', addressHint: 'IP address or name', port: 'SSH port', account: 'Account that owns the containers',
    next: 'Continue', wait: 'Connecting to the machine…', cancel: 'Cancel', close: 'Close', copy: 'Copy', copied: 'Copied',
    authorize: 'Authorize', remove: 'Remove this machine', removeAsk: 'Remove this machine from the supervisor?',
    removeText: 'Its key is deleted here. The containers are not touched. Remember to remove the line ending with this, in ~/.ssh/authorized_keys on the machine:',
    step1: '1. Check that it is the right machine', step1Text: 'On the machine, run this command:', step1Same: 'It must show exactly this fingerprint:',
    step2: '2. Authorize the supervisor', step2Text: 'On the machine, with the account', step2Text2: ', run this command. This key can only read the state: no terminal, no logs, no action. You can allow logs and actions later.',
    confirm: 'Done, start', testing: 'Testing access…',
    first: 'The machine still refuses the key. First run the command of step 2 with the right account, then try again.',
    errors: { password: 'Wrong password.', code: 'Wrong code: open the page from the icon near the clock, it is filled in for you.', short: 'Password too short.', invalid: 'Invalid address, port or account.', duplicate: 'This machine is already in the list.', unreachable: 'Machine unreachable.', failed: 'Failed.', 'alert-address': 'Enter a full address, starting with https://', 'alert-failed': 'The message was not sent.', network: 'The supervisor is not answering.', 'no-key': 'This key file does not exist on this PC. Enter a full path.', 'logs-not-allowed': 'The machine does not allow reading logs.', 'actions-not-allowed': 'The machine does not allow actions.', 'unknown-container': 'This container no longer exists.', 'bad-request': 'podcontrol is too old on this machine.' },
    causes: { unreachable: 'no answer over SSH', denied: 'key refused: the machine does not authorize the supervisor', identity: 'the machine\'s identity has changed: reinstalled, or another machine is answering instead', 'no-podcontrol': 'podcontrol is not on the machine', protocol: 'incompatible podcontrol version', 'bad-answer': 'answer not understood', silent: 'no more news', closed: 'connection closed', refused: 'request refused by podcontrol', 'no-ssh': 'ssh not found on this computer' },
    kinds: { identity: 'new identity to check', start: 'started from the supervisor', stop: 'stopped from the supervisor', restart: 'restarted from the supervisor', 'action-failed': ': the requested action failed', offline: 'machine unreachable', online: 'machine back', failed: 'failed', recovered: 'recovered', restarted: 'stopped by itself, restarted by systemd', 'disk-full': 'disk almost full', 'disk-ok': 'disk back to normal' },
    states: {},
    units: ['s', 'min', 'h', 'd'],
  },
};
let lang = localStorage.getItem('lang') || (navigator.language.startsWith('fr') ? 'fr' : 'en');
let T = TEXT[lang];
const root = document.getElementById('root'), $ = id => document.getElementById(id);
const machines = new Map();
let events = [], filter = '', source = null, minPassword = 10, local = true, view = null, version = '';
if (localStorage.getItem('theme')) document.documentElement.dataset.theme = localStorage.getItem('theme');

/* Outils. Tout texte reçu passe par textContent : il n'est jamais lu comme du HTML. */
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
function svg(tag, props, ...children) {
  const e = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [k, v] of Object.entries(props)) e.setAttribute(k, v);
  e.append(...children); return e;
}
const PATHS = {
  good: 'M4 8.5l2.7 2.7L12 5.5', bad: 'M8 4v5M8 11.8v.2', off: 'M5 8h6', wait: 'M8 5v3.2l2 1.2M13.5 8a5.5 5.5 0 11-11 0 5.5 5.5 0 0111 0z',
  back: 'M9.5 3.5L5 8l4.5 4.5', theme: 'M13 9.5A5.5 5.5 0 116.5 3 4.5 4.5 0 0013 9.5z', plus: 'M8 3.5v9M3.5 8h9', terminal: 'M3 4.5L6.5 8 3 11.5M8 12h5',
  logs: 'M3.5 4h9M3.5 8h9M3.5 12h5', start: 'M5.5 3.5l6 4.5-6 4.5z', stop: 'M4.5 4.5h7v7h-7z', restart: 'M12.5 8a4.5 4.5 0 11-1.4-3.2M12.6 2.6v2.7H9.9',
};
const icon = name => svg('svg', { viewBox: '0 0 16 16', class: 'icon', 'aria-hidden': 'true' }, svg('path', { d: PATHS[name] }));
const logo = () => svg('svg', { viewBox: '0 0 32 32', class: 'logo', 'aria-hidden': 'true' },
  ...[[3, 17, 'a'], [17, 17, 'b'], [10, 4, 'c']].map(([x, y, c]) => svg('rect', { x, y, width: 12, height: 11, rx: 2.5, class: c })));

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
  if (s < 86400) return Math.floor(s / 3600) + ' ' + u[2];
  return Math.floor(s / 86400) + ' ' + u[3];
}
const dated = t => new Date(t * 1000).toLocaleString(lang, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
const clock = t => new Date(t * 1000).toLocaleTimeString(lang, { hour: '2-digit', minute: '2-digit' });
const moment = t => new Date(t * 1000).toLocaleString(lang, { dateStyle: 'medium', timeStyle: 'medium' });
// Mêmes unités que podcontrol : 1024 pour la machine, 1000 pour les conteneurs (Podman).
const size = (n, k = 1000) => n == null ? '–' : n >= k ** 3 ? (n / k ** 3).toFixed(2) + ' G' : (n / k ** 2).toFixed(n < 10 * k ** 2 ? 1 : 0) + ' M';
const percent = n => n == null ? '–' : (n < 10 ? Math.round(n * 10) / 10 : Math.round(n)).toLocaleString(lang) + ' %';

/* Lecture d'une machine */
const RUNNING = ['active', 'running', 'activating', 'reloading', 'auto-restart'];
const kindOf = c => c.failed === true ? 'bad' : RUNNING.includes(c.state) ? 'good' : 'off';
const RANK = { bad: 0, wait: 1, good: 2, off: 2 };
const list = m => Object.entries(m.containers).sort(([a, x], [b, y]) => RANK[kindOf(x)] - RANK[kindOf(y)] || a.localeCompare(b));
const count = (m, kind) => Object.values(m.containers).filter(c => kindOf(c) === kind).length;
const plural = (n, word) => lang === 'fr' && n > 1 && /(actif|arrêté|injoignable)$/.test(word) ? word + 's' : word;
const short = id => id.replace(/^\w+\//, '');
const full = m => m.link === 'online' && (m.info.machine?.disk ?? 0) > 90;
const stateText = c => T.states[c.state] || String(c.state);
const where = c => c.account + '@' + c.address + (c.port === 22 ? '' : ':' + c.port);
const whereIn = c => (c.group ? c.group + ' · ' : '') + where(c);
const reason = m => (T.causes[m.cause] || m.cause) + (m.detail && !['closed', 'denied'].includes(m.cause) ? ' (' + m.detail + ')' : '');
function health(m) {
  if (m.link === 'offline') return ['bad', T.offline];
  if (m.link !== 'online') return ['wait', T[m.link]];
  if (count(m, 'bad')) return ['bad', count(m, 'bad') + ' ' + T.failedN];
  if (full(m)) return ['bad', T.full];
  return ['good', T.online];
}
function problems() {
  return [...machines.values()].flatMap(m => m.link === 'offline' ? [[m, T.offline]]
    : m.link !== 'online' ? []
    : [...list(m).filter(([, c]) => c.failed === true).map(([id]) => [m, short(id) + ' ' + T.kinds.failed]), ...(full(m) ? [[m, T.kinds['disk-full']]] : [])]);
}
// La page prolonge elle-même l'historique reçu à l'ouverture.
function learn(m) {
  const history = m.history || machines.get(m.config.id)?.history || [], x = m.info.machine, t = m.info.time;
  if (!m.history && x && t > (history.at(-1)?.[0] ?? 0)) history.push([t, x.cpu, Math.round(x.mem_used / x.mem_total * 1000) / 10]);
  m.history = history.slice(-240);
  machines.set(m.config.id, m);
}

/* Éléments graphiques */
const pill = ([kind, text]) => h('span', { class: 'pill ' + kind }, icon(kind), h('span', {}, text));
function bar(value, max = 100, kind = '') {
  const fill = h('i'); fill.style.width = Math.min(100, Math.max(0, value || 0) / max * 100) + '%';
  return h('span', { class: 'bar ' + kind, 'aria-hidden': 'true' }, fill);
}
const diskBar = disk => bar(disk, 100, disk > 90 ? 'bad' : '');
function split(parts) {
  const shown = parts.filter(([n]) => n > 0);
  return [h('div', { class: 'split', 'aria-hidden': 'true' }, shown.map(([n, kind, name]) => { const e = h('i', { class: kind, 'data-tip': n + ' ' + plural(n, name) }); e.style.flexGrow = n; return e; })),
    h('div', { class: 'legend' }, shown.map(([n, kind, name]) => h('span', {}, h('i', { class: kind }), n + ' ' + plural(n, name))))];
}
// Un bloc par conteneur. La forme change avec l'état, pas seulement la couleur.
function blocks(m) {
  const known = m.link === 'online', all = list(m), label = all.length + ' ' + T.containers.toLowerCase();
  return h('div', { class: 'blocks', role: 'img', 'aria-label': label }, all.slice(0, 60).map(([id, c]) => h('i', { class: known ? kindOf(c) : 'unknown', 'data-tip': short(id) + '\n' + (known ? stateText(c) : T.unknownN) })),
    all.length > 60 ? h('small', {}, '+' + (all.length - 60)) : null);
}
// Écart entre deux points au-delà duquel la courbe s'interrompt : mesures de 30 s, ou moyennes de 5 minutes.
const GAP = 100, WIDE = 700;
/* Courbe d'une mesure en %. Petite : échelle fixe 0 à 100, pour comparer les machines. Grande : échelle ajustée. */
function chart(series, name, big) {
  const area = svg('path', { class: 'area' }), line = svg('path', { class: 'line' });
  const grid = big ? [0, 50, 100].map(y => svg('line', { x1: 0, x2: 1000, y1: y, y2: y, class: 'grid' })) : [];
  const dot = h('b', { class: 'dot' }), cursor = h('b', { class: 'cursor', hidden: true });
  const plot = h('div', { class: 'plot', tabindex: big ? 0 : null, role: 'img' }, svg('svg', { viewBox: '0 0 1000 100', preserveAspectRatio: 'none' }, ...grid, area, line), cursor, dot);
  const ys = h('div', { class: 'ys', 'aria-hidden': 'true' }), xs = h('div', { class: 'xs', 'aria-hidden': 'true' });
  let points = [], from = 0, span = 1, max = 100, at = -1, stamp = clock;
  const x = t => (t - from) / span * 100, y = v => 100 - Math.min(v, max) / max * 100;
  const put = p => { dot.style.left = x(p[0]) + '%'; dot.style.top = y(p[1]) + '%'; };
  function show(i) {
    at = Math.max(0, Math.min(points.length - 1, i)); const p = points[at]; if (!p) return;
    const box = plot.getBoundingClientRect();
    put(p); cursor.hidden = false; cursor.style.left = x(p[0]) + '%';
    tip(percent(p[1]) + '\n' + stamp(p[0]), box.left + box.width * x(p[0]) / 100, box.top);
  }
  function hide() { at = -1; cursor.hidden = true; tip(); if (points.length) put(points.at(-1)); }
  if (big) {
    plot.addEventListener('pointermove', e => {
      const box = plot.getBoundingClientRect(), t = from + (e.clientX - box.left) / box.width * span;
      show(points.reduce((best, p, i) => Math.abs(p[0] - t) < Math.abs(points[best][0] - t) ? i : best, 0));
    });
    plot.addEventListener('pointerleave', hide); plot.addEventListener('blur', hide);
    plot.addEventListener('focus', () => { if (plot.matches(':focus-visible')) show(points.length - 1); });
    plot.addEventListener('keydown', e => { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (d) { e.preventDefault(); show(at + d); } });
  }
  return { el: h('div', { class: 'chart ' + series + (big ? ' big' : '') }, big ? ys : null, plot, big ? xs : null), update(history, column, range = 0, fine = 0) {
    points = history.map(p => [p[0], p[column]]);
    const last = points.at(-1)?.[0] ?? 0;
    span = range > 7200 ? range : Math.min(7200, Math.max(600, last - (points[0]?.[0] ?? 0))); from = last - span; stamp = range > 7200 ? dated : clock;
    const cut = (a, b) => b[0] - a[0] > (a[0] < fine ? WIDE : GAP);
    if (big) max = [10, 20, 50, 100].find(n => n >= Math.max(...points.map(p => p[1]), 0) * 1.1) || 100;
    let l = '', a = '', start = 0;
    points.forEach(([t, v], i) => {
      const px = (x(t) * 10).toFixed(1), py = y(v).toFixed(1), fresh = !i || cut(points[i - 1], points[i]), end = i === points.length - 1 || cut(points[i], points[i + 1]);
      if (fresh) { start = px; a += 'M' + px + ' 100'; }
      l += (fresh ? 'M' : 'L') + px + ' ' + py; a += 'L' + px + ' ' + py; if (end) a += 'L' + px + ' 100L' + start + ' 100Z';
    });
    line.setAttribute('d', l); area.setAttribute('d', a); dot.hidden = !points.length;
    plot.setAttribute('aria-label', name + ' : ' + percent(points.at(-1)?.[1]));
    if (at >= 0) show(at); else if (points.length) put(points.at(-1));
    ys.replaceChildren(...[max, max / 2, 0].map(v => h('span', {}, v + ' %')));
    xs.replaceChildren(h('span', {}, points.length ? stamp(from) : ''), h('span', {}, points.length && big ? stamp(from + span / 2) : ''), h('span', {}, T.now));
  } };
}
/* Bulle d'aide, commune à toute la page */
const bubble = h('div', { id: 'tip', role: 'status', hidden: true }); document.body.append(bubble);
function tip(text, x, y) {
  bubble.hidden = !text; if (!text) return;
  const [first, ...rest] = text.split('\n');
  bubble.replaceChildren(h('strong', {}, first), ...rest.map(r => h('span', {}, r)));
  const w = bubble.offsetWidth, t = y - bubble.offsetHeight - 8;
  bubble.style.left = Math.max(6, Math.min(innerWidth - w - 6, x - w / 2)) + 'px'; bubble.style.top = (t < 6 ? y + 26 : t) + 'px';
}
document.addEventListener('pointerover', e => {
  const target = e.target.closest?.('[data-tip]');
  if (target) { const b = target.getBoundingClientRect(); tip(target.dataset.tip, b.left + b.width / 2, b.top); } else if (!e.target.closest?.('.big')) tip();
});

/* Écrans d'entrée */
function setLang() { lang = lang === 'fr' ? 'en' : 'fr'; T = TEXT[lang]; localStorage.setItem('lang', lang); document.documentElement.lang = lang; document.title = T.title; }
function setTheme() {
  const dark = document.documentElement.dataset.theme ? document.documentElement.dataset.theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
  localStorage.setItem('theme', document.documentElement.dataset.theme = dark ? 'light' : 'dark');
}
const themeButton = () => h('button', { class: 'quiet round', onclick: setTheme, 'aria-label': T.theme, title: T.theme }, icon('theme'));
const brand = () => h('div', { class: 'brand' }, logo(), h('div', {}, h('b', {}, 'podcontrol'), h('span', {}, T.role)));
function alone(title, fields, button, submit) {
  const error = h('p', { class: 'error', role: 'alert' });
  const go = h('button', { class: 'main' }, button);
  const form = h('form', { onsubmit: async e => {
    e.preventDefault(); go.disabled = true; error.textContent = '';
    try { await submit(form); } catch (x) { error.textContent = typeof x === 'string' ? x : explain(x); }
    go.disabled = false;
  } }, title ? h('h2', {}, title) : null, fields, error, go);
  view = null;
  root.replaceChildren(h('div', { class: 'alone' }, brand(), h('div', { class: 'panel' }, form),
    h('div', { class: 'row' }, h('button', { class: 'quiet', onclick: () => { setLang(); start(); } }, T.lang), themeButton())));
  (form.querySelector('input:not([value])') || form.querySelector('input')).focus();
}
const field = (label, props) => h('label', {}, label, h('input', props));
const groupNames = () => [...new Set([...machines.values()].map(m => m.config.group).filter(Boolean))].sort((a, b) => a.localeCompare(b));
const groupField = value => [field(T.group, { name: 'group', value: value || '', list: 'groups', placeholder: T.groupHint, maxlength: 60, autocomplete: 'off' }), h('datalist', { id: 'groups' }, groupNames().map(g => h('option', { value: g })))];

async function start() {
  source?.close(); source = null;
  document.documentElement.lang = lang; document.title = T.title;
  let s;
  try { s = await api('GET', 'session'); } catch { root.replaceChildren(h('p', { class: 'lost' }, T.lost)); return setTimeout(start, 3000); }
  // Superviseur mis à jour : cet onglet a encore l'ancienne page.
  if (version && version !== s.version) return location.reload();
  version = s.version; minPassword = s.min_password; local = s.local;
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
  if (!s.open) return alone('', [field(T.password, { name: 'password', type: 'password', required: true, autocomplete: 'current-password' })], T.login,
    async f => { await api('POST', 'login', { password: f.elements.password.value }); await start(); });
  shell(); listen();
}

/* Nouvelles en direct : l'état complet est relu à chaque (re)connexion. */
async function reload() {
  const s = await api('GET', 'state');
  machines.clear(); s.machines.forEach(learn); events = s.events;
  if (view) draw(); else route();
}
function listen() {
  source = new EventSource('/api/news');
  source.onopen = () => { sign(); $('lost').hidden = true; reload().catch(() => {}); };
  source.onerror = () => { $('lost').hidden = false; if (source.readyState === EventSource.CLOSED) setTimeout(start, 3000); };
  source.addEventListener('alive', sign);
  source.onmessage = e => {
    sign();
    const m = JSON.parse(e.data);
    if (m.type === 'machine') learn(m.machine);
    else if (m.type === 'removed') machines.delete(m.id);
    else if (m.type === 'event') { events.push(m.event); events = events.slice(-500); }
    else return reload().catch(() => {});
    schedule();
  };
}
/* Témoin : il bat à chaque signe de vie du programme, qui en envoie au moins un toutes les 5 s. */
let seen = 0;
function sign() { seen = Date.now(); witness(true); }
function witness(beat) {
  const e = $('alive'); if (!e || !seen) return;
  const ok = Date.now() - seen < 12000, at = new Date(seen).toLocaleTimeString(lang);
  e.className = 'alive ' + (ok ? 'good' : 'bad'); e.title = (ok ? T.aliveText : T.deadText) + ' ' + at;
  e.children[1].textContent = ok ? T.alive : T.dead; e.children[2].textContent = at;
  if (beat && !matchMedia('(prefers-reduced-motion: reduce)').matches) e.firstChild.animate([{ boxShadow: '0 0 0 0 currentColor' }, { boxShadow: '0 0 0 9px transparent' }], 900);
}
setInterval(witness, 1000);
let planned = false;
function schedule() { if (!planned) { planned = true; setTimeout(() => { planned = false; draw(); }, 300); } }
setInterval(() => draw(), 30000);

/* Cadre commun, et choix entre la vue d'ensemble et la page d'une machine */
function shell() {
  view = null;
  root.replaceChildren(h('header', {}, brand(), h('span', { class: 'alive', id: 'alive' }, h('i'), h('b'), h('small')), h('span', { class: 'space' }),
    h('button', { class: 'main', onclick: addDialog }, icon('plus'), T.add),
    h('button', { class: 'quiet', onclick: () => { setLang(); shell(); route(); } }, T.lang), themeButton(),
    h('button', { class: 'quiet', onclick: settingsDialog }, T.settings),
    h('button', { class: 'quiet', onclick: async () => { await api('POST', 'logout').catch(() => {}); machines.clear(); events = []; start(); } }, T.logout)),
    h('div', { class: 'lost', id: 'lost', role: 'status', hidden: true }, T.lost), h('main', { id: 'view' }));
}
const wanted = () => new URLSearchParams(location.hash.slice(1)).get('m');
function route() {
  if (!$('view')) return;
  tip();
  view = machines.has(wanted()) ? machineView(wanted()) : overview();
  $('view').replaceChildren(...view.els); view.update(); scrollTo(0, 0);
}
addEventListener('hashchange', route);
function draw() {
  if (!view || !$('view')) return;
  if (view.id && !machines.has(view.id)) return route();
  view.update();
}
const panel = (title, ...content) => h('section', { class: 'panel' }, title ? h('h2', {}, title) : null, content);
const head = names => h('thead', {}, h('tr', {}, names.map(([n, c]) => h('th', { class: c || '', scope: 'col' }, n))));
/* Du plus récent au plus ancien. Des machines qui tombent ou reviennent à moins de 2 minutes d'écart forment une ligne. */
function together(some) {
  const all = [], open = {};
  for (const e of [...some].reverse()) {
    const group = open[e.kind];
    if (['offline', 'online'].includes(e.kind) && !['denied', 'identity'].includes(e.subject)) {
      if (group && group.last - e.time < 120) { group.last = e.time; group.events.push(e); continue; }
      all.push(open[e.kind] = { last: e.time, events: [e] });
    } else all.push({ events: [e] });
  }
  return all.flatMap(g => { const names = [...new Set(g.events.map(e => e.name))]; return names.length > 2 ? [{ e: g.events[0], names }] : g.events.map(e => ({ e, names: [e.name] })); });
}
function eventList(some, withName) {
  const good = ['recovered', 'online', 'disk-ok'];
  return some.length ? together(some).slice(0, 60).map(({ e, names }) => {
    if (names.length > 2) return h('li', {}, h('span', { class: 'badge ' + (e.kind === 'online' ? 'good' : 'bad') }, icon(e.kind === 'online' ? 'good' : 'bad')), h('div', {},
      h('p', { class: 'plain' }, (e.kind === 'online' ? T.manyOnline : T.manyOffline)(names.length)), h('small', { title: moment(e.time) + '\n' + names.join(', ') }, T.ago(duration(Date.now() / 1000 - e.time)) + ' · ' + names.slice(0, 3).join(', ') + (names.length > 3 ? '…' : ''))));
    const kind = good.includes(e.kind) ? 'good' : e.kind in T.verbs ? 'off' : e.kind === 'restarted' ? 'wait' : 'bad', mark = e.kind in T.verbs ? e.kind : kind, plain = !e.subject.includes('/');
    return h('li', {}, h('span', { class: 'badge ' + kind }, icon(mark)), h('div', {},
      h('p', { class: plain ? 'plain' : null }, plain ? T.kinds[e.kind] || e.kind : [h('b', {}, short(e.subject)), ' ' + (T.kinds[e.kind] || e.kind)]),
      h('small', { title: moment(e.time) }, [withName ? e.name : null, T.ago(duration(Date.now() / 1000 - e.time)), plain ? T.causes[e.subject] || e.subject : null].filter(Boolean).join(' · '))));
  }) : [h('li', { class: 'soft' }, T.noevent)];
}

/* Vue d'ensemble */
let mode = localStorage.getItem('mode'), chosen = localStorage.getItem('group') || '';
const NONE = '\n';
function overview() {
  const hero = h('section', { class: 'panel hero' }), up = h('section', { class: 'panel' }), running = h('section', { class: 'panel' }), day = h('section', { class: 'panel' });
  const cards = h('div', { class: 'cards', id: 'list' }), rows = h('tbody'), feed = h('ul', { class: 'feed', id: 'events' }), none = h('div', { class: 'none' });
  const table = h('div', { class: 'panel scroll' }, h('table', {}, head([[T.name], [T.state], [T.containers], [T.processor], [T.mem], [T.disk]]), rows));
  const search = h('input', { type: 'search', placeholder: T.filter, 'aria-label': T.filter, value: filter, oninput: e => { filter = e.target.value; update(); } });
  const choice = ['cards', 'list'].map(name => h('button', { onclick: () => { localStorage.setItem('mode', mode = name); update(); } }, T[name]));
  const known = new Map(), made = new Map(), groups = h('div', { class: 'groups', role: 'group', 'aria-label': T.groups });
  function update() {
    const all = [...machines.values()], sum = f => all.reduce((n, m) => n + f(m), 0), bad = problems(), listed = (mode || (all.length > 24 ? 'list' : 'cards')) === 'list';
    hero.className = 'panel hero ' + (bad.length ? 'bad' : 'good');
    hero.replaceChildren(h('span', { class: 'badge ' + (bad.length ? 'bad' : 'good') }, icon(bad.length ? 'bad' : 'good')), h('div', {}, h('h1', {}, bad.length ? T.look(bad.length) : T.fine),
      bad.length ? h('ul', {}, bad.slice(0, 3).map(([m, text]) => h('li', {}, h('a', { href: '#m=' + m.config.id }, m.config.name), ' ' + text)), bad.length > 3 ? h('li', { class: 'soft' }, T.more(bad.length - 3)) : null) : h('p', {}, T.fineText)));
    const online = sum(m => m.link === 'online'), off = sum(m => m.link === 'offline');
    up.replaceChildren(h('h2', {}, T.machinesUp), h('p', { class: 'number', id: 'counts' }, online + '/' + all.length), ...split([[online, 'good', T.online], [off, 'bad', T.offlineN], [all.length - online - off, 'wait', T.pendingN]]));
    const [ok, ko, stopped] = ['good', 'bad', 'off'].map(k => sum(m => m.link === 'online' ? count(m, k) : 0)), lost = sum(m => m.link === 'online' ? 0 : list(m).length);
    running.replaceChildren(h('h2', {}, T.containersUp), h('p', { class: 'number' }, ok + '/' + (ok + ko + stopped + lost)), ...split([[ok, 'good', T.activeN], [ko, 'bad', T.failedN], [stopped, 'off', T.stoppedN], [lost, 'wait', T.unknownN]]));
    const hour = Math.floor(Date.now() / 3.6e6), slots = Array(24).fill(0);
    for (const e of events) { const i = 23 - (hour - Math.floor(e.time / 3600)); if (i >= 0 && i < 24) slots[i]++; }
    const top = Math.max(1, ...slots), total = slots.reduce((a, b) => a + b, 0);
    day.replaceChildren(h('h2', {}, T.day), h('p', { class: 'number' }, total), h('div', { class: 'hours', role: 'img', 'aria-label': T.day + ' : ' + total }, slots.map((n, i) => {
      const e = h('i'); e.style.height = n ? Math.max(12, n / top * 100) + '%' : '2px'; const t = (hour - 23 + i) * 3600;
      return h('span', { 'data-tip': n + '\n' + clock(t) + ' – ' + clock(t + 3600) }, e); })));

    const words = filter.trim().toLowerCase();
    const names = groupNames(), within = (m, g) => !g || (g === NONE ? !m.config.group : m.config.group === g);
    if (chosen && !all.some(m => within(m, chosen))) chosen = '';
    groups.hidden = !names.length;
    const tabs = (names.length ? ['', ...names, ...(all.some(m => !m.config.group) ? [NONE] : [])] : []).map(g => {
      const some = all.filter(m => within(m, g));
      return [g, some.length, some.filter(m => health(m)[0] === 'bad').length, g === chosen];
    });
    // Refaits seulement s'ils changent : un bouton remplacé pendant un clic perdrait ce clic.
    if (groups.dataset.now !== JSON.stringify(tabs)) {
      groups.dataset.now = JSON.stringify(tabs);
      const focus = [...groups.children].indexOf(document.activeElement);
      groups.replaceChildren(...tabs.map(([g, total, ko]) => h('button', { 'aria-pressed': String(g === chosen), onclick: () => { localStorage.setItem('group', chosen = g); update(); } }, g === NONE ? T.noGroup : g || T.allGroups, h('span', { class: 'soft' }, total), ko ? h('span', { class: 'pill bad' }, icon('bad'), ko) : null)));
      groups.children[focus]?.focus();
    }
    const shown = all.filter(m => within(m, chosen) && [m.config.name, m.config.address, m.config.account, m.config.group || '', ...Object.keys(m.containers)].some(t => t.toLowerCase().includes(words)))
      .sort((a, b) => RANK[health(a)[0]] - RANK[health(b)[0]] || a.config.name.localeCompare(b.config.name));
    choice.forEach((b, i) => b.setAttribute('aria-pressed', String(!!i === listed)));
    for (const kept of [known, made]) for (const [id] of kept) if (!machines.has(id)) kept.delete(id);
    // Les cartes sont gardées d'un affichage à l'autre, pour ne perdre ni le clavier ni la bulle d'aide.
    if (!listed) shown.forEach((m, i) => {
      if (!known.has(m.config.id)) known.set(m.config.id, card());
      const c = known.get(m.config.id); c.update(m);
      if (cards.children[i] !== c.el) cards.insertBefore(c.el, cards.children[i] || null);
    });
    while (cards.children.length > (listed ? 0 : shown.length)) cards.lastChild.remove();
    // Même raison : seule la ligne d'une machine qui a changé est refaite.
    if (listed) shown.forEach((m, i) => {
      const old = made.get(m.config.id);
      if (old?.m !== m) { const el = row(m); old?.el.replaceWith(el); made.set(m.config.id, { m, el }); }
      const el = made.get(m.config.id).el;
      if (rows.children[i] !== el) rows.insertBefore(el, rows.children[i] || null);
    });
    while (rows.children.length > (listed ? shown.length : 0)) rows.lastChild.remove();
    cards.hidden = listed || !shown.length; table.hidden = !listed || !shown.length; none.hidden = shown.length > 0;
    none.replaceChildren(...(all.length ? [h('p', {}, T.nomatch)] : [logo(), h('h2', {}, T.first1), h('p', {}, T.empty), h('button', { class: 'main', onclick: addDialog }, icon('plus'), T.add)]));
    feed.replaceChildren(...eventList(events, true));
  }
  return { els: [h('div', { class: 'tiles' }, hero, up, running, day),
    h('div', { class: 'columns' }, h('div', {}, h('div', { class: 'tools' }, search, h('div', { class: 'switch', role: 'group' }, choice)), groups, cards, table, none), panel(T.events, feed))], update };
}
function card() {
  const name = h('a', { class: 'name' }), address = h('small'), status = h('span'), body = h('div', { class: 'body' });
  const metric = (series, title) => { const c = chart(series, title), v = h('b'); return { c, v, el: h('div', { class: 'metric' }, h('span', {}, title), v, c.el) }; };
  const cpu = metric('cpu', T.processor), mem = metric('mem', T.mem), disk = h('div', { class: 'disk' }), boxes = h('div');
  const live = [h('div', { class: 'metrics' }, cpu.el, mem.el), disk, boxes];
  return { el: h('article', { class: 'card' }, h('div', { class: 'title' }, h('div', {}, name, address), status), body), update(m) {
    const x = m.info.machine;
    name.textContent = m.config.name; name.href = '#m=' + m.config.id; address.textContent = whereIn(m.config); status.replaceChildren(pill(health(m)));
    if (m.link === 'online' && x) {
      const last = m.history.at(-1) || [];
      cpu.v.textContent = percent(last[1]); mem.v.textContent = percent(last[2]); cpu.c.update(m.history, 1); mem.c.update(m.history, 2);
      disk.replaceChildren(h('span', {}, T.disk), diskBar(x.disk), h('b', {}, percent(x.disk)));
      boxes.replaceChildren(list(m).length ? blocks(m) : h('small', {}, T.none));
      if (body.firstChild !== live[0]) body.replaceChildren(...live);
    } else body.replaceChildren(h('p', { class: 'why' }, m.link === 'offline' ? reason(m) : ''),
      m.link === 'pending' ? h('button', { class: 'main', onclick: () => trustDialog(m) }, T.authorize) : blocks(m));
  } };
}
function row(m) {
  const x = m.link === 'online' ? m.info.machine : null, last = m.history.at(-1) || [];
  const cell = (v, b) => h('td', {}, x ? h('span', { class: 'measure' }, b, h('span', {}, percent(v))) : h('span', { class: 'soft' }, '–'));
  return h('tr', {}, h('td', {}, h('a', { href: '#m=' + m.config.id }, m.config.name), h('small', {}, whereIn(m.config))), h('td', {}, pill(health(m))), h('td', {}, m.link === 'online' ? count(m, 'good') + '/' + list(m).length : '–'),
    cell(last[1], bar(last[1])), cell(last[2], bar(last[2], 100, 'mem')), cell(x?.disk, diskBar(x?.disk)));
}

/* Page d'une machine */
let range = +localStorage.getItem('range') || 7200;
function machineView(id) {
  const title = h('div', { class: 'heading' }), note = h('div'), facts = h('dl'), boxes = h('div'), feed = h('ul', { class: 'feed' }), disk = h('div', { class: 'disk' });
  const cpu = chart('cpu', T.processor, true), mem = chart('mem', T.mem, true), cpuNow = h('p', { class: 'number' }), memNow = h('p', { class: 'number' }), wait = h('p', { class: 'soft' }, T.drawing);
  const values = h('tbody'), table = h('details', { class: 'values', ontoggle: () => { shown = null; update(); } }, h('summary', {}, T.values), h('div', { class: 'scroll' }, h('table', {}, head([[T.time], [T.processor, 'num'], [T.mem, 'num']]), values)));
  let shown = null, averages = [], fetched = 0;
  const ranges = h('div', { class: 'switch', role: 'group', 'aria-label': T.period }, Object.entries(T.ranges).map(([seconds, name]) => h('button', { 'data-range': seconds, onclick: () => { range = +seconds; localStorage.setItem('range', seconds); shown = null; update(); } }, name)));
  const rights = h('div'), cpuMean = h('small'), memMean = h('small');
  function curve(m) {
    const fine = m.history[0]?.[0] ?? Infinity, now = Date.now() / 1000;
    const old = averages.filter(p => p[0] > now - range && (range > 7200 || p[0] < fine));
    return [range > 7200 ? [...old, ...m.history.slice(-1).filter(p => p[0] > (old.at(-1)?.[0] ?? 0))] : [...old, ...m.history], range > 7200 ? Infinity : fine];
  }
  function update() {
    if (Date.now() - fetched > 300000) { fetched = Date.now(); api('GET', 'machines/' + id + '/history').then(a => { averages = a; shown = null; if (view?.id === id && machines.has(id)) update(); }).catch(() => {}); }
    const m = machines.get(id), c = m.config, x = m.info.machine, metrics = m.info.metrics || {}, all = list(m);
    feed.replaceChildren(...eventList(events.filter(e => e.machine === id), false));
    facts.replaceChildren(...[[T.address, where(c)], [T.connected, m.link === 'online' ? duration(Date.now() / 1000 - m.since) : '–'],
      ...(x ? [[T.processor, T.cores(x.cores)], [T.load, (x.load || []).map(n => n.toLocaleString(lang)).join('   ')], [T.mem, size(x.mem_used, 1024) + ' / ' + size(x.mem_total, 1024)], [T.version, 'podcontrol ' + (m.info.version || '')]] : [])]
      .flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));
    if (m === shown) return;
    shown = m;
    title.replaceChildren(...[h('a', { href: '#', class: 'button quiet round', 'aria-label': T.back, title: T.back }, icon('back')), h('h1', {}, c.name), pill(health(m)), h('span', { class: 'space' }), c.trusted ? h('button', { onclick: () => openTerminal(machines.get(id)) }, icon('terminal'), T.open) : null].filter(Boolean));
    note.replaceChildren(...(m.link === 'offline' ? [h('p', { class: 'notice' }, reason(m) + '. ' + (x ? T.stale : '')), ...(m.cause === 'identity' ? [h('p', {}, h('button', { class: 'main', onclick: () => renewDialog(machines.get(id)) }, T.renew))] : [])] : m.link === 'pending' ? [h('button', { class: 'main', onclick: () => trustDialog(m) }, T.authorize)] : m.detail ? [h('p', { class: 'notice' }, m.detail)] : []));
    const last = m.history.at(-1) || [];
    const [points, fine] = curve(m), mean = i => points.length > 1 ? T.average(percent(points.reduce((s, p) => s + p[i], 0) / points.length)) : '';
    cpuNow.textContent = percent(last[1]); memNow.textContent = percent(last[2]); cpuMean.textContent = mean(1); memMean.textContent = mean(2);
    cpu.update(points, 1, range, fine); mem.update(points, 2, range, fine); wait.hidden = points.length > 3;
    ranges.childNodes.forEach(b => b.setAttribute('aria-pressed', String(+b.dataset.range === range)));
    const live = m.link === 'online', logsOk = live && m.info.logs_allowed, actOk = live && m.info.actions_allowed;
    rights.replaceChildren(...(x ? [h('dl', {}, [[T.rightLogs, m.info.logs_allowed], [T.rightActions, m.info.actions_allowed]].flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v ? T.yes : T.no)])), h('button', { class: 'remove', onclick: () => rightsDialog(machines.get(id)) }, T.change)] : [h('p', { class: 'soft' }, '–')]));
    const focus = document.activeElement?.dataset?.key;
    if (table.open) values.replaceChildren(...points.slice().reverse().map(p => h('tr', {}, h('td', {}, (range > 7200 ? dated : clock)(p[0])), h('td', { class: 'num' }, percent(p[1])), h('td', { class: 'num' }, percent(p[2])))));
    disk.replaceChildren(h('span', {}, T.disk), diskBar(x?.disk), h('b', {}, percent(x?.disk)));
    // Barres comparées au conteneur le plus gourmand.
    const most = key => Math.max(...all.map(([i]) => metrics[i]?.[key] || 0)), topCpu = Math.max(5, most('cpu')), topMem = Math.max(1, most('mem'));
    boxes.replaceChildren(all.length ? h('div', { class: 'scroll' }, h('table', {}, head([[T.name], [T.state], [T.processor], [T.mem], [T.restarts, 'num'], [T.ports], [T.image], ...(logsOk || actOk ? [[T.actionsCol]] : [])]), h('tbody', {}, all.map(([i, k]) => {
      const v = metrics[i], kind = kindOf(k);
      return h('tr', {}, h('td', {}, h('b', { title: i }, short(i))), h('td', {}, pill([kind, stateText(k)])),
        h('td', {}, v ? h('span', { class: 'measure' }, bar(v.cpu, topCpu), h('span', {}, percent(v.cpu))) : ''), h('td', {}, v ? h('span', { class: 'measure' }, bar(v.mem, topMem, 'mem'), h('span', {}, size(v.mem))) : ''),
        h('td', { class: 'num' }, String(k.restarts ?? '')), h('td', { class: 'long' }, String(k.ports ?? '')), h('td', { class: 'long' }, String(k.image ?? '')), logsOk || actOk ? h('td', {}, h('div', { class: 'buttons' }, (logsOk ? ['logs'] : []).concat(actOk ? kind === 'off' ? ['start'] : ['restart', 'stop'] : []).map(name => {
          const label = (T.verbs[name] || T.logs) + ' : ' + short(i);
          return h('button', { class: 'round', 'data-key': name + i, 'data-tip': T.verbs[name] || T.logs, 'aria-label': label, onclick: () => name === 'logs' ? logsDialog(id, i) : act(id, i, name) }, icon(name)); }))) : null); })))) : h('p', { class: 'soft' }, m.info.protocol ? T.none : '–'));
    if (focus) [...boxes.querySelectorAll('[data-key]')].find(b => b.dataset.key === focus)?.focus();
  }
  return { id, els: [title, note, h('div', { class: 'columns' }, h('div', { id: 'detail' },
    h('div', { class: 'tools' }, ranges), h('div', { class: 'charts' }, panel(T.processor, h('div', { class: 'headline' }, cpuNow, cpuMean), cpu.el), panel(T.mem, h('div', { class: 'headline' }, memNow, memMean), mem.el)), wait, panel(T.containers, boxes), table),
    h('div', {}, panel(T.about, facts, disk, h('button', { class: 'remove edit', onclick: () => editDialog(machines.get(id)) }, T.edit), h('button', { class: 'remove delete', onclick: () => removeDialog(machines.get(id)) }, T.remove)), panel(T.rights, rights), panel(T.events, feed)))], update };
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
/* La clé ajoutée au mauvais compte ne servirait à rien : la commande le vérifie. Les numéros, car un compte peut avoir plusieurs noms. */
function commandFor(account, text) {
  return command('if [ "$(id -u)" = "$(id -u ' + account + ')" ]; then ' + text + '; else echo "' + T.wrongAccount + account + '"; fi');
}
function addDialog() {
  const error = h('p', { class: 'error', role: 'alert' }), go = h('button', { class: 'main' }, T.next);
  const form = h('form', { onsubmit: async e => {
    e.preventDefault(); const f = form.elements; go.disabled = true; error.textContent = ''; go.textContent = T.wait;
    try {
      const m = await api('POST', 'machines', { name: f.name.value, address: f.address.value, port: +f.port.value, account: f.account.value, group: f.group.value });
      learn(m); draw(); d.close(); trustDialog(m);
    } catch (x) { error.textContent = explain(x); }
    go.disabled = false; go.textContent = T.next;
  } },
    h('div', { class: 'pair' }, field(T.addressHint, { name: 'address', required: true, autocomplete: 'off', spellcheck: 'false' }), field(T.port, { name: 'port', type: 'number', min: 1, max: 65535, value: 22, required: true })),
    field(T.account, { name: 'account', required: true, autocomplete: 'off', spellcheck: 'false' }), field(T.nameHint, { name: 'name', autocomplete: 'off', maxlength: 60 }), groupField(chosen === NONE ? '' : chosen), error,
    h('div', { class: 'actions' }, h('button', { type: 'button', onclick: closeOf }, T.cancel), go));
  const d = dialog(T.add, form);
}
function trustDialog(m) {
  const c = m.config, error = h('p', { class: 'error', role: 'alert' });
  const line = 'restrict,command=".local/bin/podcontrol remote" ' + c.public_key;
  dialog(c.name,
    h('h3', {}, T.step1), h('p', {}, T.step1Text), command('ssh-keygen -lf /etc/ssh/ssh_host_' + c.key_type + '_key.pub'), h('p', {}, T.step1Same), h('pre', { class: 'finger' }, c.fingerprint),
    h('h3', {}, T.step2), h('p', {}, T.step2Text + ' ', h('b', {}, c.account), T.step2Text2),
    commandFor(c.account, "mkdir -p ~/.ssh && chmod 700 ~/.ssh && printf '\\n%s\\n' '" + line + "' >> ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys"), error,
    h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.close), h('button', { class: 'main', onclick: async e => {
      const go = e.target; go.disabled = true; go.textContent = T.testing; error.textContent = '';
      try { await api('POST', 'machines/' + c.id + '/trust', { fingerprint: c.fingerprint }); closeOf(e); } catch (x) { error.textContent = explain(x); }
      go.disabled = false; go.textContent = T.confirm;
    } }, T.confirm)));
}
async function openTerminal(m) {
  try {
    const answer = await api('POST', 'machines/' + m.config.id + '/terminal');
    if (!answer.command) return toast(T.opened);
    const c = m.config, windows = navigator.userAgent.includes('Windows');
    const show = () => dialog(T.open, windows ? h('p', {}, T.linkHow) : null, h('p', {}, windows ? T.linkOr : T.openText), command(answer.command), h('p', { class: 'soft' }, T.openWhy), h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.close)));
    if (!windows) return show();
    // Le navigateur confie ce lien au programme installé sur ce PC. La page ne peut pas savoir s'il y est.
    const link = h('a', { href: 'podcontrol:open/' + c.account + '/' + c.port + '/' + c.address, hidden: true });
    document.body.append(link); link.click(); link.remove();
    toast([T.linkAsked, h('button', { onclick: e => { e.target.closest('.toast').remove(); show(); } }, T.linkNot)], false, 15000);
  } catch (x) { toast(explain(x), true); }
}
/* Fenêtre avec un formulaire : l'erreur reste affichée, la fenêtre se ferme si tout va bien. */
function formDialog(title, button, fields, submit) {
  const error = h('p', { class: 'error', role: 'alert' }), go = h('button', { class: 'main' }, button);
  const d = dialog(title, h('form', { onsubmit: async e => {
    e.preventDefault(); go.disabled = true; error.textContent = '';
    try { const next = await submit(e.target.elements); d.close(); next?.(); } catch (x) { error.textContent = typeof x === 'string' ? x : explain(x); }
    go.disabled = false;
  } }, fields, error, h('div', { class: 'actions' }, h('button', { type: 'button', onclick: closeOf }, T.cancel), go)));
}
function editDialog(m) {
  const c = m.config;
  formDialog(T.editTitle, T.save, [field(T.name, { name: 'name', value: c.name, maxlength: 60, autocomplete: 'off' }), groupField(c.group),
    h('div', { class: 'pair' }, field(T.addressHint, { name: 'address', value: c.address, required: true, autocomplete: 'off', spellcheck: 'false' }), field(T.port, { name: 'port', type: 'number', min: 1, max: 65535, value: c.port, required: true })),
    field(T.account, { name: 'account', value: c.account, required: true, autocomplete: 'off', spellcheck: 'false' }), h('p', { class: 'soft' }, T.accountText),
    field(T.userKey, { name: 'user_key', value: c.user_key, autocomplete: 'off', spellcheck: 'false' }), h('p', { class: 'soft' }, T.userKeyText)], async f => {
    const changed = await api('POST', 'machines/' + c.id + '/edit', { name: f.name.value, address: f.address.value, port: +f.port.value, account: f.account.value, user_key: f.user_key.value, group: f.group.value });
    if (c.trusted && !changed.config.trusted) return () => trustDialog(changed);
  });
}
function renewDialog(m) {
  formDialog(T.renewTitle, T.renewGo, [h('p', {}, h('b', {}, T.renewText)), h('p', {}, T.renewText2)], async () => {
    const renewed = await api('POST', 'machines/' + m.config.id + '/identity');
    return () => trustDialog(renewed);
  });
}
/* Adresse des alertes : elle vaut un mot de passe, le superviseur n'en renvoie que le début. */
function alertsBox() {
  const box = h('div', { id: 'alerts' }), error = h('p', { class: 'error', role: 'alert' });
  const send = body => async e => {
    e.preventDefault(); const go = e.submitter || e.target; go.disabled = true; error.textContent = '';
    try { show(await api('POST', 'alerts', body(e.target))); if (body(e.target).url !== '') toast(T.alertsSent); } catch (x) { error.textContent = explain(x); }
    go.disabled = false;
  };
  const show = a => {
    box.replaceChildren(h('p', { class: 'soft' }, T.alertsWhat), ...(a.host
      ? [h('p', {}, T.alertsOn + ' ', h('b', {}, a.host)), h('div', { class: 'tools' }, h('button', { onclick: send(() => ({ url: '' })) }, T.alertsOff), h('button', { onclick: send(() => ({})) }, T.alertsTest))]
      : [h('form', { onsubmit: send(f => ({ url: f.elements.url.value, fr: lang === 'fr' })) }, field(T.alertsUrl, { name: 'url', required: true, autocomplete: 'off', spellcheck: 'false', maxlength: 1000 }), h('p', { class: 'soft' }, T.alertsHint), h('button', {}, T.alertsSave))]));
    error.textContent = a.host && a.error ? T.alertsFail + ' ' + a.error : '';
  };
  api('GET', 'alerts').then(show, x => error.textContent = explain(x));
  return [box, error];
}
async function settingsDialog() {
  const box = h('div'), error = h('p', { class: 'error', role: 'alert' });
  const show = n => {
    const change = on => async e => { e.target.disabled = true; error.textContent = ''; try { show(await api('POST', 'network', { on })); } catch (x) { error.textContent = explain(x); e.target.disabled = false; } };
    box.replaceChildren(h('p', {}, n.on ? T.netOn : T.netOff),
      ...(n.on ? [...n.addresses.flatMap(a => command(a)), h('p', { class: 'soft' }, T.netFire), h('p', { class: 'soft' }, T.netWarn), h('pre', { class: 'finger' }, n.fingerprint)] : [h('p', { class: 'soft' }, T.netWho), h('p', { class: 'soft' }, T.netFire)]),
      local ? h('button', { class: n.on ? null : 'main', id: 'network', onclick: change(!n.on) }, n.on ? T.netClose : T.netOpen) : h('p', { class: 'soft' }, T.netHere));
    error.textContent = n.error ? T.netFail + ' ' + n.error : '';
  };
  const d = dialog(T.settings, h('h3', {}, T.alerts), alertsBox(), h('h3', {}, T.network), box, error, h('h3', {}, T.password), h('button', { onclick: () => { d.close(); passwordDialog(); } }, T.changePassword), h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.close)));
  try { show(await api('GET', 'network')); } catch (x) { error.textContent = explain(x); }
}
function passwordDialog() {
  formDialog(T.changePassword, T.save, [field(T.oldPassword, { name: 'old', type: 'password', required: true, autocomplete: 'current-password' }),
    field(T.newPassword + ' (' + T.chars(minPassword) + ')', { name: 'password', type: 'password', required: true, minlength: minPassword, autocomplete: 'new-password' }),
    field(T.again, { name: 'again', type: 'password', required: true, autocomplete: 'new-password' })], async f => {
    if (f.password.value !== f.again.value) throw T.differ;
    await api('POST', 'password', { old: f.old.value, password: f.password.value });
    return () => toast(T.passwordDone);
  });
}
function toast(text, bad, time = bad ? 9000 : 4000) {
  const e = h('div', { class: 'toast' + (bad ? ' bad' : ''), role: 'status' }, text);
  document.querySelector('.toast')?.remove(); document.body.append(e); setTimeout(() => e.remove(), time);
}
/* Lancer part tout de suite ; arrêter et relancer coupent un service, donc demandent confirmation. */
function act(id, container, verb) {
  const name = short(container), run = () => api('POST', 'machines/' + id + '/action', { action: verb, container });
  if (verb === 'start') { toast(T.working); return run().then(() => toast(T.asked.start(name)), x => toast(explain(x), true)); }
  const error = h('p', { class: 'error', role: 'alert' });
  dialog(T.sure[verb](name), h('p', {}, T.sureText[verb]), h('p', { class: 'soft' }, machines.get(id).config.name), error,
    h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.cancel), h('button', { class: 'main', onclick: async e => {
      const go = e.target; go.disabled = true; go.textContent = T.working; error.textContent = '';
      try { await run(); closeOf(e); toast(T.asked[verb](name)); } catch (x) { error.textContent = explain(x); go.disabled = false; go.textContent = T.verbs[verb]; }
    } }, T.verbs[verb])));
}
function logsDialog(id, container) {
  let lines = [];
  const text = h('pre', { class: 'logs', tabindex: 0 }), search = h('input', { type: 'search', placeholder: T.search, 'aria-label': T.search, oninput: () => show() }), again = h('button', { onclick: () => load() }, icon('restart'), T.refresh);
  const show = () => {
    const words = search.value.toLowerCase(), found = lines.filter(l => l.toLowerCase().includes(words));
    text.textContent = found.join('\n') || T.nologs; text.scrollTop = text.scrollHeight;
  };
  async function load() {
    again.disabled = true; if (!lines.length) text.textContent = T.loading;
    try { lines = (await api('GET', 'machines/' + id + '/logs/' + container)).lines.map(String); show(); } catch (x) { text.textContent = explain(x); }
    again.disabled = false;
  }
  dialog(short(container) + ' · ' + machines.get(id).config.name, h('div', { class: 'tools' }, search, again), text, h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.close))).classList.add('wide');
  load();
}
function rightsDialog(m) {
  const c = m.config, error = h('p', { class: 'error', role: 'alert' });
  if (m.info.actions_allowed === undefined) return dialog(T.rights, h('p', {}, T.old), h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.close)));
  const box = (label, on) => { const input = h('input', { type: 'checkbox', checked: on === true, onchange: () => show() }); return [input, h('label', { class: 'check' }, input, label)]; };
  const [logs, logsLine] = box(T.rightLogs, m.info.logs_allowed), [actions, actionsLine] = box(T.rightActions, m.info.actions_allowed), place = h('div');
  const show = () => place.replaceChildren(...commandFor(c.account, "sed -i '/podcontrol-supervisor-" + c.id + '$/s|podcontrol remote[^"]*"|podcontrol remote' + (logs.checked ? ' --logs' : '') + (actions.checked ? ' --actions' : '') + "\"|' ~/.ssh/authorized_keys"));
  show();
  dialog(T.rights + ' · ' + c.name, logsLine, h('p', { class: 'soft' }, T.logsWarn), actionsLine, h('p', {}, T.rightsText + ' ', h('b', {}, c.account), lang === 'fr' ? ' :' : ':'), place, error,
    h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.cancel), h('button', { class: 'main', onclick: async e => {
      const go = e.target, done = () => { const n = machines.get(c.id); return n?.link === 'online' && !!n.info.logs_allowed === logs.checked && !!n.info.actions_allowed === actions.checked; };
      go.disabled = true; go.textContent = T.checking; error.textContent = '';
      try {
        await api('POST', 'machines/' + c.id + '/reconnect');
        const moved = machines.get(c.id); moved.link = 'connecting';
        for (let i = 0; i < 40 && !done() && !(i > 4 && machines.get(c.id)?.link === 'online'); i++) await new Promise(r => setTimeout(r, 500));
        if (done()) { closeOf(e); return toast(T.saved); }
        error.textContent = T.notyet;
      } catch (x) { error.textContent = explain(x); }
      go.disabled = false; go.textContent = T.check;
    } }, T.check)));
}
function removeDialog(m) {
  const error = h('p', { class: 'error', role: 'alert' });
  dialog(T.removeAsk, h('p', {}, h('b', {}, m.config.name)), h('p', {}, T.removeText), h('pre', {}, 'podcontrol-supervisor-' + m.config.id), error,
    h('div', { class: 'actions' }, h('button', { onclick: closeOf }, T.cancel), h('button', { class: 'main', onclick: async e => {
      try { await api('DELETE', 'machines/' + m.config.id); machines.delete(m.config.id); closeOf(e); location.hash = ''; draw(); } catch (x) { error.textContent = explain(x); }
    } }, T.remove)));
}
start();
