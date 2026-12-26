# Remote commands

Commands that print JSON, one message per line, meant for a supervisor connected over SSH.

| Command | Result |
|---|---|
| `podcontrol status` | one `status` message |
| `podcontrol follow [--interval SECONDS]` | a `status` message, then changes and measurements until the connection closes. Interval: 5 to 300, default 30 |
| `podcontrol logs NAME` | the last 500 log lines of a container, as one `logs` message |
| `podcontrol start NAME`, `stop NAME`, `restart NAME` | acts on a container, then a `done` message. `start` and `restart` of a Quadlet container do not wait for the result |

The exit code is 0, or 1 after an `error` message.

## Restricting an SSH key

In `~/.ssh/authorized_keys` of the account that runs the containers:

```
restrict,command=".local/bin/podcontrol remote" ssh-ed25519 AAAA... supervisor
```

This key can only run the commands above: no shell, no terminal, no port forwarding. It is read-only, and logs are
refused too because they may contain sensitive data. The machine alone decides to allow more:

- `podcontrol remote --logs` allows `logs`;
- `podcontrol remote --actions` allows `start`, `stop` and `restart`. Each one is written in the events of the account
  (`A` in podcontrol).

The requested command is read from `SSH_ORIGINAL_COMMAND` and is never passed to a shell.

## Messages

Every message has a `type`. `time` is in Unix seconds, sizes are in bytes, percentages go from 0 to 100, and
container `cpu` is a percentage of one core. Containers are identified by `quadlet/NAME` or `manual/NAME`.
Ignore unknown fields and types: some may be added without changing `protocol`.

| Type | Fields |
|---|---|
| `status` | `protocol` (1), `version`, `time`, `host`, `account`, `logs_allowed`, `actions_allowed`, `machine`, `containers`, `metrics` |
| `change` | `time`, `changed` (new or modified containers, complete), `removed` (identifiers) |
| `metrics` | `time`, `machine`, `metrics`; sent at each interval, so it also shows that the machine is alive |
| `logs` | `time`, `id`, `lines` |
| `done` | `time`, `id`, `action` |
| `error` | `code`, `message`; in `follow`, a temporary error does not close the connection |

- `machine`: `cpu`, `cores`, `load`, `mem_used`, `mem_total`, `swap_used`, `swap_total`, `disk` (percentage used)
- `containers`: `state`, `failed`, `image`, `ports`, `restarts` (automatic restarts by systemd)
- `metrics`: `cpu`, `mem`, `pids`; `cpu` is `null` for the first measurement of a container
- Error codes: `bad-request`, `logs-not-allowed`, `actions-not-allowed`, `unknown-container`, `failed`

`state` is the systemd state for `quadlet` (`active`, `inactive`, `failed`, `auto-restart`…) and the Podman state for
`manual` (`running`, `exited`…). State changes are looked for every 5 seconds.

## Bandwidth

Use `ssh -C` to compress. Measured with 2 containers: a `status` message is about 700 bytes and a `metrics` message
about 310 bytes; compression divided the data by 3.5.
