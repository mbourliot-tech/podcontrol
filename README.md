# podcontrol

Interface terminal pour gérer des conteneurs Podman **rootless** avec des fichiers
[Quadlet](https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html), dans le style de btop++.

![Liste des conteneurs](docs/capture.png)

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
- Pods : des conteneurs qui partagent le même réseau et se lancent ensemble
- Timers : lancer un conteneur à heure fixe, avec la prochaine exécution et le dernier résultat

## Prérequis

- Un serveur Linux x86_64 avec systemd et Podman (Quadlet inclus)
- Le « linger » activé pour le compte, afin que les conteneurs tournent sans session ouverte. Un
  administrateur le fait une fois : `sudo loginctl enable-linger COMPTE`
- Un terminal en couleurs 24 bits avec les caractères braille, par exemple Windows Terminal

## Compilation

Il faut Rust 1.88 ou plus récent. Ces commandes produisent un binaire statique, y compris depuis Windows :

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

Tests unitaires : `cargo test`

## Installation

Copier le binaire sur le serveur, dans le compte qui fait tourner les conteneurs :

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
| `Tab` | conteneurs, pods, volumes, réseaux, secrets, registres, timers |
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
| `P` `M` `N` | trier par CPU, mémoire, nom |
| `F10` ou `q` | quitter |

## Limites

- Dans un pod, les ports se déclarent sur le pod, pas sur ses conteneurs
- Les sous-dossiers de `~/.config/containers/systemd/` sont ignorés
- Modifier un volume ou un réseau déjà créé ne le change pas chez Podman : il faut le recréer
- Podman ne chiffre ni les secrets ni les identifiants de registre : ils sont seulement protégés par les
  droits du compte. Pour un registre, préférez un jeton en lecture seule
- Les courbes repartent de zéro à chaque lancement

## Licence

[MIT](LICENSE). Projet inspiré de [quadletman](https://github.com/mikkovihonen/quadletman), sans reprise de son code.
