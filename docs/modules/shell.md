# Module: shell

## Purpose

The terminal and the shell: zsh as the login shell, foot, starship, and the
tool manager mise.

## Packages

`zsh`, `foot`, `starship`, `zoxide`, `fzf`, `eza`, `mise`,
`ttf-jetbrains-mono`, `ttf-nerd-fonts-symbols-mono`.

## Installs

| Source | Target | How |
|---|---|---|
| `shell/zshrc` | `~/.zshrc` | link |
| `shell/foot.ini` | `~/.config/foot/foot.ini` | link |
| `shell/foot-colors.ini` | `~/.local/state/rice/foot-colors.ini` | copy, if missing |
| `shell/starship.toml` | `~/.config/starship.toml` | link |
| — | login shell `/bin/zsh` | `chsh` |

It removes the old `ttf-jetbrains-mono-nerd` (about 230 MiB).

## Services

None.

## Uninstall

Removes the links, removes `foot-colors.ini` only if it is still the
untouched fallback, and sets the login shell back to bash.

## Notes

- foot needs its colors include to exist, so a shell-only install copies a
  fallback. matugen overwrites it later.
- The Nerd Font symbols are a fallback for JetBrains Mono (starship and
  eza icons).
- `apps` needs `mise` from this module.
- `zshrc` sets `ARCHIFY_CHROME` to Brave for Archify's browser checks.
