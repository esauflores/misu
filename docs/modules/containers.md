# Module: containers

## Purpose

Docker and Docker Compose, with published ports behind ufw.

## Packages

`docker`, `docker-buildx`, `docker-compose`, `ufw-docker`.

## Installs

| Source | Target | How |
|---|---|---|
| — | user in group `docker` | `usermod -aG` |
| `ufw-docker install` | `/etc/ufw/after.rules`, `after6.rules` | edited, with a backup |

## Services

`docker.socket` (Docker starts on demand).

## Uninstall

Disables Docker, removes the user from `docker`, and runs
`ufw-docker uninstall`. Container data stays.

## Notes

- Docker's iptables rules skip ufw, so a published port (`-p 8080:80`) is
  open to the network whatever ufw says. ufw-docker sends container traffic
  through ufw. A published port stays closed from outside until
  `ufw-docker allow <container> <port>` or `ufw route allow`.
- The group applies at the next login.
- After a kernel upgrade, `ufw reload` waits for the reboot (see
  [base.md](base.md)).
- Requires ufw from `base`.
