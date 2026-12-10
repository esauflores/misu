# Module: theme

## Purpose

The look: the matugen palette from the wallpaper, GTK and Qt settings, the
cursor, and the default wallpaper.

## Packages

`matugen`, `glib2`, `gsettings-desktop-schemas`, `dconf`, `qt6ct`,
`adw-gtk-theme`, `adwaita-icon-theme`.

## Installs

| Source | Target | How |
|---|---|---|
| Bibata v2.0.7 release (sha256 checked) | `/usr/share/icons/Bibata-Modern-Ice` | download, once per version (`.misu-version`) |
| `theme/matugen/` | `~/.config/matugen` | link |
| `theme/gtk-3.0/settings.ini`, `gtk.css` | `~/.config/gtk-3.0/` | link |
| `theme/gtk-4.0/settings.ini` | `~/.config/gtk-4.0/settings.ini` | link |
| `theme/qt6ct/qt6ct.conf` | `~/.config/qt6ct/qt6ct.conf` | link |
| `theme/wallpapers/black-hole.png` | `/usr/share/backgrounds/rice/black-hole.png` | copy |
| `theme/wallpapers/black-hole.png` | `~/Pictures/Wallpapers/black-hole.png` | copy, if missing |
| — | gsettings `org.gnome.desktop.interface` | set |

gsettings: `color-scheme prefer-dark`, `gtk-theme adw-gtk3-dark`,
`icon-theme Adwaita`, `cursor-theme Bibata-Modern-Ice`, `cursor-size 20`.

The last step runs `misu-wall restore`, which writes the first palette.

## Services

None.

## Uninstall

Removes the links, the system wallpaper and the cursor, and resets the
gsettings keys. `~/Pictures/Wallpapers` stays.

## Notes

### Palette pipeline

`misu-wall set|pick|random|restore` saves the image path in
`~/.local/state/rice/wallpaper`, starts swaybg (in a session), and runs
`matugen image <img> --mode dark --type scheme-tonal-spot`
(`RICE_SCHEME` overrides the type). Then it runs `misu-wm-config` and
`wm msg reload`.

matugen fills each template in `modules/theme/matugen/templates/` and
writes the result to `~/.local/state/rice/`:

| Template | Output | Read by |
|---|---|---|
| `wm-colors.json` | `wm-colors.json` | `misu-wm-config` → wm's `colors`: seat 0's border is `secondary_container` (solid and quiet), the agent seats' are `error`, `tertiary`, `secondary` |
| `misu-colors.json` | `misu-colors.json` | the bar's `Theme` (watched; it recolors live) |
| `foot-colors.ini` | `foot-colors.ini` | foot's include (`shell/foot.ini`) |
| `fuzzel-colors.ini` | `fuzzel-colors.ini` | fuzzel (`modules/wm/fuzzel.ini`) |
| `btop.theme` | `btop.theme` | btop, linked as `~/.config/btop/themes/misu.theme` (`apps`) |
| `zed-theme.json` | `zed-theme.json` | Zed, linked as `~/.config/zed/themes/misu.json` (`apps`) |
| `hermes-skin.yaml` | `hermes-skin.yaml` | Hermes, linked as `~/.hermes/skins/misu.yaml` (`apps`) |

The template list is `modules/theme/matugen/config.toml`. To add an app:
add a template and a `[templates.<name>]` entry, then link the output where
the app reads it, in that app's module.

### Other

- The default wallpaper is also the greeter's and the swaylock fallback's.
- Qt apps read `qt6ct.conf` because `misu-session` sets
  `QT_QPA_PLATFORMTHEME=qt6ct`.
- The AUR cursor package ships 12 variants (about 320 MiB); Misu takes the
  one it uses (27 MiB) from the release.
