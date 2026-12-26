**Français** | [English](README.en.md)

# podcontrol

Interface terminal pour gérer des conteneurs Podman **rootless** avec des fichiers
[Quadlet](https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html), dans le style de btop++.

![Le terminal, puis le superviseur dans le navigateur](docs/demo.gif)

Les machines montrées dans le superviseur sont fictives.

> Prototype : testé uniquement sur Debian 13 avec Podman 5.4.2.

## Principes

- **Sans root** : l'outil n'utilise jamais `sudo` et refuse de se lancer en root.
- **Aucun port ouvert** : il s'utilise dans une session SSH, avec les droits du compte connecté.
- **Les fichiers Quadlet restent la référence** : ils sont dans `~/.config/containers/systemd/`. Sans
  podcontrol, tout continue de fonctionner. Les timers, eux, sont dans `~/.config/systemd/user/`.
- **Rien n'est enregistré sans validation** : Quadlet vérifie chaque fichier avant l'écriture. Les
  commentaires et les clés absentes des formulaires sont conservés.

## Fonctions

- Conteneurs : création, édition par formulaire ou en texte, lancement, arrêt, logs en direct, console
- CPU, mémoire et processus de chaque conteneur, courbes de la machine
- Volumes et réseaux, avec suppression refusée tant qu'un conteneur les utilise
- Secrets Podman, avec saisie masquée
- Connexion aux registres d'images privés, conservée au redémarrage
- Fichiers d'un conteneur : les modifier ou en ajouter, sans perdre ses changements à la relance
- Images : fabriquer la sienne à partir d'une recette, par exemple pour y ajouter des programmes
- Limites de mémoire et de processeur par conteneur
- Modèles prêts à l'emploi : nginx, MariaDB, PostgreSQL, Redis, Adminer, Uptime Kuma, Vaultwarden
- Historique sur sept jours, et alertes vers ntfy, Discord, Slack ou un webhook (facultatif)
- Export et import de la configuration
- Couleurs modifiables, avec cinq thèmes
- Panneaux à placer, agrandir ou masquer
- Interface en français ou en anglais
- Pods : des conteneurs qui partagent le même réseau et se lancent ensemble
- Timers : lancer un conteneur à heure fixe, avec la prochaine exécution et le dernier résultat

## Prérequis

- Un serveur Linux x86_64 avec systemd et Podman (Quadlet inclus)
- Le « linger » activé pour le compte, afin que les conteneurs tournent sans session ouverte. Un
  administrateur le fait une fois : `sudo loginctl enable-linger COMPTE`
- Un terminal en couleurs 24 bits avec les caractères braille, par exemple Windows Terminal

## Téléchargement

Les programmes prêts à l'emploi sont dans les [versions publiées](https://github.com/mbourliot-tech/podcontrol/releases) :
`podcontrol` pour le serveur Linux x86_64, et le superviseur pour Windows (`podcontrol-supervisor.exe`)
ou Linux (`podcontrol-supervisor`).

## Compilation

Il faut Rust 1.88 ou plus récent. Ces commandes produisent un binaire statique, y compris depuis Windows :

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

Tests unitaires : `cargo test`

## Installation

Copier le binaire (téléchargé, ou celui de la compilation comme ici) sur le serveur, dans le compte qui fait tourner les conteneurs :

```sh
ssh COMPTE@SERVEUR "mkdir -p ~/.local/bin"
scp target/x86_64-unknown-linux-musl/release/podcontrol COMPTE@SERVEUR:.local/bin/
ssh COMPTE@SERVEUR "chmod +x ~/.local/bin/podcontrol"
```

Puis le lancer :

```sh
ssh -t COMPTE@SERVEUR "~/.local/bin/podcontrol"
```

Connectez-vous directement avec ce compte : via `su`, la session systemd utilisateur est absente.

## Touches

| Touche | Action |
|---|---|
| `Tab` | conteneurs, pods, images, volumes, réseaux, secrets, registres, timers |
| `F1` ou `h` | aide |
| `F2` ou `n` | créer |
| `F3` ou `e` | éditer avec le formulaire ; dans un formulaire, choisir dans une liste |
| `F4` ou `t` | éditer le fichier en texte (`$VISUAL`, `$EDITOR` ou `nano`) |
| `F5` ou `s` | lancer ; activer un timer |
| `F6` ou `x` | arrêter ; suspendre un timer |
| `F7` ou `r` | relancer, pour appliquer une modification ; exécuter un timer tout de suite |
| `F8` ou `l` | logs |
| `F9` ou `d` | supprimer |
| `c` | console dans le conteneur |
| `f` | fichiers du conteneur : modifier, ajouter, puis valider dans une image (`F8`) |
| `g` | historique du conteneur |
| `m` | créer un conteneur à partir d'un modèle |
| `A` | surveillance et alertes |
| `E` / `I` | exporter / importer la configuration |
| `T` | couleurs |
| `D` | disposition des panneaux (terminal d'au moins 100 colonnes) |
| `L` | langue : français ou anglais (au premier lancement, celle du compte) |
| `P` `M` `N` | trier par CPU, mémoire, nom |
| `F10` ou `q` | quitter |

## Commandes sans interface

`podcontrol status`, `follow` et `logs NOM` donnent l'état du compte en JSON ; `start`, `stop` et `restart NOM` agissent
sur un conteneur. C'est ce qu'utilise le superviseur, avec une clé SSH limitée à ces commandes. Détails, en anglais :
[docs/remote.md](docs/remote.md).

## Superviseur

![Superviseur, avec des données fictives](docs/supervisor.png)

`podcontrol-supervisor` montre plusieurs machines dans une page web, à travers SSH, avec 7 jours de courbes. Il tourne
sous Windows, dans une icône près de l'horloge, et prévient par une notification, ou sous Linux, comme un
service sans root. Il peut aussi envoyer ses alertes vers ntfy, Discord, Slack ou un webhook.
Il peut lire les logs, lancer, arrêter et relancer, seulement si la machine l'autorise. Détails, en anglais : [docs/supervisor.md](docs/supervisor.md).

## Où sont les fichiers

| Dossier | Contenu |
|---|---|
| `~/.config/containers/systemd/` | fichiers Quadlet |
| `~/.config/containers/files/` | fichiers reliés aux conteneurs |
| `~/.config/containers/images/` | recettes des images |
| `~/.config/podcontrol/` | couleurs, disposition, langue, adresse des alertes, et vos modèles dans `modeles/*.container` |
| `~/.local/state/podcontrol/` | historique et événements |

## Limites

- L'export ne contient ni les secrets, ni les identifiants de registre, ni les données des volumes
- Les alertes sont vérifiées une fois par minute, par un timer systemd du compte, et demandent `curl`

- Dans un pod, les ports se déclarent sur le pod, pas sur ses conteneurs
- Les sous-dossiers de `~/.config/containers/systemd/` sont ignorés
- Modifier un volume ou un réseau déjà créé ne le change pas chez Podman : il faut le recréer
- Podman ne chiffre ni les secrets ni les identifiants de registre : ils sont seulement protégés par les
  droits du compte. Pour un registre, préférez un jeton en lecture seule
- Les courbes repartent de zéro à chaque lancement

## Licence

[MIT](LICENSE). Projet inspiré de [quadletman](https://github.com/mikkovihonen/quadletman), sans reprise de son code.
