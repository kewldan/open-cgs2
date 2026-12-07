import QtQuick 2.14

// Text in one of the theme's roles (display, number, headline, title, body, label, caption) and
// tones (primary, muted, accent, or any colour through `color`).
Text {
    property string role: "body"
    property string tone: "primary"
    readonly property var spec: Theme.roles[role] || Theme.roles.body

    color: tone === "muted" ? Theme.muted : tone === "accent" ? Theme.accent : Theme.text
    font.pixelSize: spec[0]
    font.family: spec[2] ? Theme.numbers : spec[1] ? Theme.familyMedium : Theme.family
    elide: Text.ElideRight
    verticalAlignment: Text.AlignVCenter
}
