# Key bindings

Source of truth: `bindings` in `modules/wm/config.json`, over wm's defaults
in `wm/config.json`. Check it when this table and the file differ. Super+K
opens the bindings in the bar, searchable.

`Mod` is Super. A binding runs `wm msg` commands (`;` between them) for the
seat whose keyboard pressed it.

## Windows and workspaces

| Keys | Action |
|---|---|
| Super+Left / Right | focus the column to the left / right |
| Super+Home / End | focus the first / last column |
| Super+Shift+Left / Right | move the column left / right |
| Super+1 … 9 | go to workspace N |
| Super+0 | the AI workspace (seat 1's) |
| Super+Shift+1 … 9 | move the window to workspace N and follow it |
| Super+F | full screen |
| Super+W | close the window |

## Apps

| Keys | Action |
|---|---|
| Super+Return | foot |
| Super+Shift+Return | foot with herdr |
| Super+Space | the launcher card |
| Super+Shift+E | Nautilus |
| Super+Shift+B | the default browser |
| Super+Shift+N | Zed |
| Super+Shift+T | btop in foot |

## Bar cards and tools

| Keys | Action |
|---|---|
| Super+K | key bindings card |
| Super+Escape | session card (lock, suspend, log out, restart, power off, reset keyboard) |
| Super+Shift+V | clipboard history |
| Super+Shift+Q | wallpaper grid |
| Super+Shift+H | invisible mode on or off (`misu-bar-mode toggle`) |
| Super+Shift+R | record: stop, or open the record card |
| Super+Shift+S | screenshot of a region |
| Print | screenshot of the screen |
| Super+L | lock |

## Session

| Keys | Action |
|---|---|
| Super+Ctrl+Shift+R | make `wm-config.json` again and reload wm |
| Super+Ctrl+Shift+Q | restart wm (a new build too); apps come back in their places |

Nothing quits wm from the keyboard. `wm msg quit` does.

## Media keys

Volume, mute, microphone mute (wpctl), play, next, previous (playerctl), and
brightness (brightnessctl, then the bar's OSD). These also work while the
screen is locked (`locked_bindings`).

## Keyboard layout

US, variant `altgr-intl`: AltGr+n is ñ, AltGr+' then a vowel is á, AltGr+?
is ¿.
