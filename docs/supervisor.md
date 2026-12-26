# Supervisor

![Supervisor, with example data](supervisor.en.png)

`podcontrol-supervisor` shows several podcontrol machines in one web page. It runs on Windows and is meant
to run on Linux too (it compiles there, but has not been tried yet).

Download `podcontrol-supervisor.exe` from the [releases](https://github.com/mbourliot-tech/podcontrol/releases), or build it:

```
cargo build --release -p podcontrol-supervisor
podcontrol-supervisor [--port N] [--data DIR] [--no-browser]
```

The page opens at <http://127.0.0.1:8095/> and is only served to the computer the supervisor runs on, unless you open it to
the [local network](#access-from-the-local-network). The first start
asks you to choose a password.

The program is not signed: Windows may show a warning the first time. `SHA256SUMS` in the release lets you check the file.

## On Windows

There is no window: the supervisor lives in an icon near the clock, whose top block turns red when something is wrong.
Click it to open the page; right-click for the menu: open, notifications, start with Windows (off by default), quit.

Windows notifications tell you, even with the page closed, when a container fails, stops by itself or recovers, when a
machine is unreachable or back, and when a disk is almost full. Events that come together make a single notification.

## Adding a machine

The machine needs [podcontrol](../README.en.md) in `~/.local/bin` and an SSH server. Nothing else is installed and no
port is opened. The page gives the two commands to run on the machine:

1. one to check the machine's SSH fingerprint;
2. one to authorize the supervisor's key. There is one key per machine, restricted to
   [read-only commands](remote.md): no terminal, no logs, no action.

## Open podcontrol

"Open podcontrol", on the page of a machine, opens a terminal on this PC with podcontrol running on the machine, for
everything the page does not do: create, edit, files, volumes, timers. It uses your own SSH access, never the key of the
supervisor, which stays restricted. Under "Edit", you can choose the SSH key to use; without one, your SSH configuration
or the password of the account is used. podcontrol must be in `~/.local/bin`.

At the top of the page, a green dot beats at each sign of life from the supervisor, at least every 5 seconds, with the
time of the last one. It turns red when the supervisor stops answering.

## Groups

A machine can belong to a group (production, tests, a client…), chosen when you add it or under "Edit". Buttons above the
list then show one group at a time, with the number of machines and of problems in each.

When several machines become unreachable, or come back, at about the same time, they form a single notification and a single
line in the events.

## Access from the local network

Off by default. "Settings" on the supervisor's PC opens the page to the other devices of the local network, on the next port
(8096), and gives the address to use. This choice is kept after a restart, and can only be changed on that PC.

- The connection is encrypted (HTTPS) with a certificate made by the supervisor. Browsers show a warning the first time:
  compare the SHA-256 fingerprint of the certificate with the one in "Settings" before you continue.
- Only private IPv4 addresses are accepted. Do not publish this port on the Internet: from outside, use a VPN.
- Anyone who has the password has the same rights as you, including actions on the machines that allow them.
- "Open podcontrol" gives a command to run instead of opening a terminal.
- Windows Firewall may ask for a permission. It must cover the type of your network, private or public, in the Windows settings.

## Changes

- **Edit** changes the name, group, address, port or account of a machine and keeps its curves. After a change of address, the
  machine must still have the identity you verified. Another account must be authorized again.
- **Reinstalled machine**: the supervisor refuses it because its identity has changed. "Check the new identity" shows the
  new fingerprint; verify it and authorize the supervisor again, as for a new machine.
- **Password**: changing it closes all other sessions.
- **Update**: run the new version. It offers to replace the one that is running.

## Logs and actions

Reading logs and starting, stopping or restarting containers are off for each new machine. Under "Permissions", the page
gives a command to run on the machine: it changes the line of the supervisor's key. The supervisor cannot give itself
these rights. This needs podcontrol 0.2.0 or later on the machine.

Stop and restart ask for a confirmation. Every action is kept in the events, here and on the machine.

## What it shows

- what needs attention: failed containers, disk almost full (over 90 %), machines that are unreachable and why;
- one card per machine, or a list: processor, memory, disk, and one block per container;
- a page per machine: curves over 2 hours, 24 hours or 7 days, containers with their state, use, restarts, ports and image;
- events, the last 500 of which are kept.

Beyond 2 hours, curves show averages over 5 minutes. Light and dark themes, French and English.

One SSH connection per machine stays open and only carries changes and measurements, compressed. After a cut, the
supervisor tries again after 5 seconds, then less and less often, up to about every minute.

## Files

In `%LOCALAPPDATA%\podcontrol-supervisor` on Windows, `~/.local/state/podcontrol-supervisor` on Linux:

| File | Content |
|---|---|
| `machines.json` | list of machines |
| `keys/` | private SSH keys and known identities of the machines: keep it private |
| `password` | Argon2 hash of the password. Delete it and restart to choose a new one |
| `events.jsonl` | events and actions |
| `network`, `tls.crt`, `tls.key` | access from the local network and its certificate: keep the key private |
| `history/` | 7 days of averages for each machine |
