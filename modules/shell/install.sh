#!/usr/bin/env bash
# shell: zsh as login shell, foot, starship.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${home:?}" "${target_user:?}"  # set by install.sh

install_packages shell
# Was the patched JetBrainsMono Nerd Font (~230 MiB for every variant).
if installed ttf-jetbrains-mono-nerd; then as_user paru -Rns --noconfirm ttf-jetbrains-mono-nerd; fi

link "$M/shell/zshrc" "$home/.zshrc"
# foot requires its include to exist, including a shell-only install.
if [[ ! -f $home/.local/state/rice/foot-colors.ini ]]; then
  as_user install -Dm644 "$M/shell/foot-colors.ini" "$home/.local/state/rice/foot-colors.ini"
fi
link "$M/shell/foot.ini" "$home/.config/foot/foot.ini"
link "$M/shell/starship.toml" "$home/.config/starship.toml"

run chsh -s /bin/zsh "$target_user"
