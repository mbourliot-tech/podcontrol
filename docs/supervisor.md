# Supervisor

![Supervisor, with example data](supervisor.en.png)

`podcontrol-supervisor` shows several podcontrol machines in one web page. It runs on Windows or on
Linux x86_64 (tried on Debian 13).

Download `podcontrol-supervisor.exe` (Windows) or `podcontrol-supervisor` (Linux) from the [releases](https://github.com/mbourliot-tech/podcontrol/releases), or build it:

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
Click it to open the page; right-click for the menu: open, notifications, start with Windows (off by default),
[terminal from another supervisor](#open-podcontrol) (off by default), quit.

Windows notifications tell you, even with the page closed, when a container fails, stops by itself or recovers, when a
machine is unreachable or back, and when a disk is almost full. Events that come together make a single notification.

## On Linux

The supervisor runs as a service of an ordinary account, without root, even when nobody is logged in. It needs systemd and
the `openssh-client` package. Log in with that account (not through `sudo`), then:

```
chmod +x podcontrol-supervisor
./podcontrol-supervisor install
```

It asks for the password of the page and whether to open it to the [local network](#access-from-the-local-network), copies
itself to `~/.local/bin`, starts the service and prints the address to open. Without network access, it prints the SSH
tunnel to use instead.

- **Update**, or change the network access: run `install` again, from the new program for an update. Machines and password
  are kept.
- **Logs**: `journalctl --user -u podcontrol-supervisor`
- **Remove**: `~/.local/bin/podcontrol-supervisor uninstall`. Settings and keys stay in `~/.local/state/podcontrol-supervisor`.
- **Forgotten password**: delete the `password` file in that folder, then run `install` again.

There are no desktop notifications on Linux: use [alerts](#alerts).

## Adding a machine

The machine needs [podcontrol](../README.en.md) in `~/.local/bin` and an SSH server. Nothing else is installed and no
port is opened. The page gives the two commands to run on the machine:

1. one to check the machine's SSH fingerprint;
2. one to authorize the supervisor's key. There is one key per machine, restricted to
   [read-only commands](remote.md): no terminal, no logs, no action. Run with another account, the command changes nothing.

## Open podcontrol

"Open podcontrol", on the page of a machine, opens a terminal on this PC with podcontrol running on the machine, for
everything the page does not do: create, edit, files, volumes, timers. It uses your own SSH access, never the key of the
supervisor, which stays restricted. Under "Edit", you can choose the SSH key to use; without one, your SSH configuration
or the password of the account is used. podcontrol must be in `~/.local/bin`.

On Linux, this works when the browser runs on the desktop of the supervisor's machine, with the same account. From another
device, the page gives the command to run instead: a web page cannot open a terminal on your computer.

On a Windows PC, one click can still be enough. Install `podcontrol-supervisor.exe` on that PC, start it, right-click its icon
and choose "Open the terminal from another supervisor". The browser then hands `podcontrol:` links to this program, after asking
you. This is off by default and only for your Windows account. The program asks before opening a machine for the first time,
accepts nothing but an account, a port and an address, and always runs the same command. If that PC also follows the machine, the
SSH key and the verified identity it knows are used. It does not need to keep running. If you move the program, turn the option
off and on again.

At the top of the page, a green dot beats at each sign of life from the supervisor, at least every 5 seconds, with the
time of the last one. It turns red when the supervisor stops answering.

## Groups

A machine can belong to a group (production, tests, a client…), chosen when you add it or under "Edit". Buttons above the
list then show one group at a time, with the number of machines and of problems in each.

When several machines become unreachable, or come back, at about the same time, they form a single notification and a single
line in the events.

## Access from the local network

Off by default. "Settings" on the supervisor's PC (or `install` on Linux) opens the page to the other devices of the local network, on the next port
(8096), and gives the address to use. This choice is kept after a restart, and can only be changed on that PC.

- The connection is encrypted (HTTPS) with a certificate made by the supervisor. Browsers show a warning the first time:
  compare the SHA-256 fingerprint of the certificate with the one in "Settings" before you continue.
- Only private IPv4 addresses are accepted. Do not publish this port on the Internet: from outside, use a VPN.
- Anyone who has the password has the same rights as you, including actions on the machines that allow them.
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

## Alerts

"Settings" can send a message to ntfy, Discord, Slack or any webhook for the same events as the Windows notifications, even
with the page closed: failures and recoveries of containers and machines, disks almost full. Choose the address, a test message
is sent, and the address is saved if it was accepted.

- Events that come together make a single message.
- If a message cannot be sent, the supervisor tries again for 6 hours. "Settings" shows the last error.
- The address works like a password: the page only shows its beginning. On ntfy.sh, anyone who knows the topic can read the
  messages, which contain the names of your machines and containers.
- If the supervisor itself stops, nothing is sent. podcontrol can send its own alerts from each machine; with the same address,
  you would receive some of them twice.

This needs `curl`, included in Windows.

## Files

In `%LOCALAPPDATA%\podcontrol-supervisor` on Windows, `~/.local/state/podcontrol-supervisor` on Linux:

| File | Content |
|---|---|
| `machines.json` | list of machines |
| `keys/` | private SSH keys and known identities of the machines: keep it private |
| `password` | Argon2 hash of the password. Delete it and restart to choose a new one |
| `events.jsonl` | events and actions |
| `alerts.json` | address of the alerts: keep it private |
| `network`, `tls.crt`, `tls.key` | access from the local network and its certificate: keep the key private |
| `links` | on Windows, machines you accepted to open from another supervisor |
| `history/` | 7 days of averages for each machine |
