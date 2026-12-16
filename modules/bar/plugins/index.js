
// Misu's built-in plugins, one folder each under plugins/. A plugin provides a
// Rail.qml for the rail ids it claims (rail/RailWidget loads it in place of a
// built-in widget) and, when `popout` is set, a Popout.qml card that
// FrameSurface mounts for the surface named after the folder. `minWidth` is
// the card's narrowest width before scaling; `keyboard` the focus the card
// needs while open ("exclusive" to take it on open), none when unset; a card
// with a text field it opens only sometimes leaves it unset and sets
// `wantsKeyboard` on its body instead (network).
// Adding a plugin = a new folder plus one line here.
const plugins = {
    // The brand mark; its card stacks settings over session, whose keys
    // (L, S, E, R, P, arrows, Enter) take the keyboard.
    "quicksettings": { rail: ["quick-settings"], popout: { minWidth: 280, keyboard: "exclusive" } },
    // The robot (or a usage glyph); its card stacks AI usage over the agent.
    "ai": { rail: ["ai"], popout: { minWidth: 300 } },
    "audio": { rail: ["audio-output", "audio-input"], popout: { minWidth: 272 } },
    "battery": { rail: ["battery"], popout: { minWidth: 244 } },
    "calendar": { rail: ["clock"], popout: { minWidth: 272 } },
    "bluetooth": { rail: ["bluetooth"], popout: { minWidth: 272 } },
    "network": { rail: ["network"], popout: { minWidth: 250 } },
    "notifications": { rail: ["notifications"], popout: { minWidth: 300 } },
    "mpris": { rail: ["mpris"], popout: { minWidth: 340 } },
    "aiusage": { rail: ["ai-usage"], popout: { minWidth: 280 } },
    // The agent's seat: a robot that pulses while it works and opens its
    // card, with the on/off switch (mouse only: wm takes it only from a click).
    "agent": { rail: ["agent"], popout: { minWidth: 260 } },
    // Pending updates (repos and AUR), shown only while there are some; a
    // click runs paru in a terminal. No card.
    "updates": { rail: ["updates"] },
    // No rail button: Super+Space opens it over IPC.
    "launcher": { rail: [], popout: { minWidth: 360, keyboard: "exclusive" } },
    // Clipboard history (cliphist); no rail button, Super+Shift+V opens it.
    "clipboard": { rail: [], popout: { minWidth: 360, keyboard: "exclusive" } },
    // Wallpaper grid (misu-wall); no rail button, Super+Shift+Q opens it.
    "wallpaper": { rail: [], popout: { minWidth: 400, keyboard: "exclusive" } },
    // Screen recording (misu-record): a rail button and Super+Shift+R open
    // its card; while recording the button is a red dot that stops it.
    "record": { rail: ["record"], popout: { minWidth: 260, keyboard: "exclusive" } },
    // The wm key bindings, searchable and runnable; Super+K opens it.
    "keys": { rail: [], popout: { minWidth: 380, keyboard: "exclusive" } },
    // Settings card behind the cog at the rail's end: the capture modes.
    "settings": { rail: ["settings"], popout: { minWidth: 280 } },
    // Lock, suspend, log out, restart, power off; Super+Esc.
    "session": { rail: [], popout: { minWidth: 260, keyboard: "exclusive" } },
    // A tray item's menu; no rail button of its own, the tray opens it.
    "traymenu": { rail: [], popout: { minWidth: 220 } },
    // What to share on a screen share; no rail button, the portal opens it.
    "share": { rail: [], popout: { minWidth: 360, keyboard: "exclusive" } }
};

// Folder of the plugin that draws rail widget `id`, or "".
function railPlugin(id) {
    for (const name in plugins)
        if (plugins[name].rail.indexOf(id) >= 0)
            return name;
    return "";
}

// True when surface `kind` is a plugin card (plugins/<kind>/Popout.qml).
function hasPopout(kind) {
    return !!(plugins[kind] && plugins[kind].popout);
}

// One record per plugin card (CardManager slides it out of the rail).
function surfaceRecords() {
    const out = [];
    for (const name in plugins)
        if (plugins[name].popout)
            out.push({ id: name, kind: name, minWidth: plugins[name].popout.minWidth, keyboard: plugins[name].popout.keyboard || "" });
    return out;
}
