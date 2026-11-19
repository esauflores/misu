import QtQuick

// The root of every plugin card (plugins/<name>/Popout.qml), what FrameSurface
// and CardManager talk to: they set `s` (the card's scale), `open` and
// `maxHeight` (the tallest it may be; a card with a list fits it, keys), read
// `wantsKeyboard` (a card with a text field it opens only sometimes, network)
// and close the card on `requestClose`.
Item {
    property real s: 1
    property bool open: false
    property real maxHeight: 0
    property bool wantsKeyboard: false
    signal requestClose()
}
