import QtQuick 2.14

// Which page of `count` is showing.
Row {
    id: dots
    property int count: 1
    property int current: 0

    spacing: 10
    Repeater {
        model: dots.count
        Rectangle {
            width: index === dots.current ? 28 : 10
            height: 10
            radius: 5
            color: index === dots.current ? Theme.text : Theme.faint
            Behavior on width { NumberAnimation { duration: Theme.animation } }
        }
    }
}
