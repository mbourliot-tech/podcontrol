# Supervisor

![Supervisor, with example data](supervisor.en.png)

`podcontrol-supervisor` shows several podcontrol machines in one web page, read-only. It runs on Windows and is meant
to run on Linux too (it compiles there, but has not been tried yet).

```
cargo build --release -p podcontrol-supervisor
podcontrol-supervisor [--port N] [--data DIR] [--no-browser]
```

The page opens at <http://127.0.0.1:8095/> and is only served to the computer the supervisor runs on. The first start
asks you to choose a password.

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

## What it shows

- what needs attention: failed containers, disk almost full (over 90 %), machines that are unreachable and why;
- one card per machine, or a list: processor, memory, disk, and one block per container;
- a page per machine: curves over about 2 hours, containers with their state, use, restarts, ports and image;
- events, the last 500 of which are kept.

Curves are kept in memory and start again when the supervisor restarts. Light and dark themes, French and English.

One SSH connection per machine stays open and only carries changes and measurements, compressed. After a cut, the
supervisor tries again after 5 seconds, then less and less often, up to about every minute.

## Files

In `%LOCALAPPDATA%\podcontrol-supervisor` on Windows, `~/.local/state/podcontrol-supervisor` on Linux:

| File | Content |
|---|---|
| `machines.json` | list of machines |
| `keys/` | private SSH keys and known identities of the machines: keep it private |
| `password` | Argon2 hash of the password. Delete it and restart to choose a new one |
| `events.jsonl` | events |
