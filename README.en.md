[Français](README.md) | **English**

# podcontrol

A terminal interface to manage **rootless** Podman containers with
[Quadlet](https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html) files, in the style of btop++.

![The terminal, then the supervisor in the browser](docs/demo.en.gif)

The machines shown in the supervisor are fictitious.

> Prototype: only tested on Debian 13 with Podman 5.4.2.

The interface is available in English and French. On first start it uses the language of the account;
press `L` to switch.

## Principles

- **No root**: the tool never uses `sudo` and refuses to run as root.
- **No open port**: it is used inside an SSH session, with the rights of the logged-in account.
- **Quadlet files remain the reference**: they are in `~/.config/containers/systemd/`. Everything keeps
  working without podcontrol. Timers are in `~/.config/systemd/user/`.
- **Nothing is saved without validation**: Quadlet checks each file before it is written. Comments and
  keys that are not in the forms are kept.

## Features

- Containers: create, edit with a form or as text, start, stop, live logs, console
- CPU, memory and processes of each container, graphs of the machine
- Volumes and networks; they cannot be deleted while a container uses them
- Podman secrets, with masked input
- Login to private image registries, kept after a reboot
- Files of a container: edit or add some, without losing the changes on restart
- Images: build your own from a recipe, for example to add programs
- Memory and CPU limits per container
- Ready-made templates: nginx, MariaDB, PostgreSQL, Redis, Adminer, Uptime Kuma, Vaultwarden
- Seven days of history, and alerts to ntfy, Discord, Slack or a webhook (optional)
- Export and import of the configuration
- Editable colors, with five themes
- Panels that can be moved, resized or hidden
- Interface in English or French
- Pods: containers that share the same network and start together
- Timers: start a container at a set time, with the next run and the last result

## Requirements

- A Linux x86_64 server with systemd and Podman (Quadlet included)
- Lingering enabled for the account, so that containers run without an open session. An administrator
  does this once: `sudo loginctl enable-linger ACCOUNT`
- A terminal with 24-bit colors and braille characters, for example Windows Terminal

## Download

Ready-made programs are in the [releases](https://github.com/mbourliot-tech/podcontrol/releases): `podcontrol` for the
Linux x86_64 server, and the supervisor for Windows (`podcontrol-supervisor.exe`) or Linux
(`podcontrol-supervisor`).

## Build

Rust 1.88 or later is required. These commands produce a static binary, including from Windows:

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

Unit tests: `cargo test`

## Installation

Copy the binary to the server, into the account that runs the containers:

```sh
ssh ACCOUNT@SERVER "mkdir -p ~/.local/bin"
scp target/x86_64-unknown-linux-musl/release/podcontrol ACCOUNT@SERVER:.local/bin/
ssh ACCOUNT@SERVER "chmod +x ~/.local/bin/podcontrol"
```

Then run it:

```sh
ssh -t ACCOUNT@SERVER "~/.local/bin/podcontrol"
```

Log in directly with this account: through `su`, the systemd user session is missing.

## Keys

| Key | Action |
|---|---|
| `Tab` | containers, pods, images, volumes, networks, secrets, registries, timers |
| `F1` or `h` | help |
| `F2` or `n` | create |
| `F3` or `e` | edit with the form; inside a form, pick from a list |
| `F4` or `t` | edit the file as text (`$VISUAL`, `$EDITOR` or `nano`) |
| `F5` or `s` | start; enable a timer |
| `F6` or `x` | stop; suspend a timer |
| `F7` or `r` | restart, to apply a change; run a timer right away |
| `F8` or `l` | logs |
| `F9` or `d` | delete |
| `c` | console in the container |
| `f` | files of the container: edit, add, then confirm them into an image (`F8`) |
| `g` | history of the container |
| `m` | create a container from a template |
| `A` | monitoring and alerts |
| `E` / `I` | export / import the configuration |
| `T` | colors |
| `D` | panel layout (terminal at least 100 columns wide) |
| `L` | language: French or English |
| `P` `M` `N` | sort by CPU, memory, name |
| `F10` or `q` | quit |

## Commands without the interface

`podcontrol status`, `follow` and `logs NAME` print the state of the account as JSON; `start`, `stop` and `restart NAME`
act on a container. The supervisor uses them, with an SSH key restricted to these commands. See [docs/remote.md](docs/remote.md).

## Supervisor

![Supervisor, with example data](docs/supervisor.en.png)

`podcontrol-supervisor` shows several machines in one web page, over SSH, with 7 days of curves. It runs on Windows,
in an icon near the clock, and warns you with a notification, or on Linux, as a service without root. It can also send its alerts to ntfy, Discord, Slack or a webhook. It can read logs,
start, stop and restart, only if the machine allows it. See [docs/supervisor.md](docs/supervisor.md).

## Where the files are

| Folder | Content |
|---|---|
| `~/.config/containers/systemd/` | Quadlet files |
| `~/.config/containers/files/` | files linked to containers |
| `~/.config/containers/images/` | image recipes |
| `~/.config/podcontrol/` | colors, layout, language, alert address, and your templates in `modeles/*.container` |
| `~/.local/state/podcontrol/` | history and events |

## Limitations

- The export contains neither secrets, registry credentials, nor volume data
- Alerts are checked once a minute by a systemd timer of the account, and require `curl`
- In a pod, ports are declared on the pod, not on its containers
- Subfolders of `~/.config/containers/systemd/` are ignored
- Editing a volume or network that already exists does not change it in Podman: it must be recreated
- Podman encrypts neither secrets nor registry credentials: they are only protected by the permissions of
  the account. For a registry, prefer a read-only token
- Graphs of the main screen start from zero each time the tool is launched

## License

[MIT](LICENSE). Inspired by [quadletman](https://github.com/mikkovihonen/quadletman), without reusing its code.
