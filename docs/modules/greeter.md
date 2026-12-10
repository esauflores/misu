# Module: greeter

## Purpose

The login screen: a Quickshell window (`modules/greeter/shell.qml`, username
and password) under Cage, run by greetd. It starts the Misu session.

## Packages

`greetd`, `cage`, `qt6-imageformats` (the webp wallpaper in Qt).

## Installs

| Source | Target | How |
|---|---|---|
| `greeter/config.toml` | `/etc/greetd/config.toml` | copy; the old file kept as `config.toml.pre-misu` |
| `greeter/shell.qml` (`@USER@`, `@SESSION@` filled) | `/etc/greetd/misu/shell.qml` | filled copy |
| `greeter/cursor/index.theme` | `/etc/greetd/misu/icons/default/index.theme` | copy |
| — | `/etc/pam.d/greetd`: `# misu: gnome-keyring` block | appended |

## Services

`greetd`.

## Uninstall

Disables greetd, removes `/etc/greetd/misu`, puts back
`config.toml.pre-misu`, and removes the marked PAM block. With
`--packages`, removes the packages.

## Notes

- Requires `base` (Quickshell) and `wm` (the session). See
  [install.md](../install.md).
- The greeter starts `modules/wm/bin/misu-session` straight from the
  checkout.
- It uses `bar`'s Space Grotesk font and `theme`'s wallpaper.
- greetd runs on VT 1 as user `greeter`. Cage gets the same keyboard layout
  as the session (`XKB_DEFAULT_LAYOUT=us`, `XKB_DEFAULT_VARIANT=altgr-intl`).
- Cage loads the cursor theme named `default`, not `XCURSOR_THEME`. So
  `XCURSOR_PATH` points at `/etc/greetd/misu/icons`, whose `default` theme
  inherits Bibata-Modern-Ice.
- The PAM block unlocks gnome-keyring with the login password. The first
  login makes the login keyring.
