import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import qs.services
import qs.modules.common
import qs.modules.common.widgets

// Edits the Penumbra daemon configuration. The daemon validates, applies and saves each change.
ContentPage {
    id: root
    forceWidth: true

    // Config values by dotted key. It is null until the daemon answers.
    property var config: null
    property var effects: []
    // Changes that the daemon does not have yet, by dotted key, as TOML values.
    property var pending: ({})
    property bool reachable: true
    property string message: ""
    readonly property bool ready: config !== null && reachable

    readonly property var lookDefaults: ({
        "effect": '"glow"',
        "glow.mode": '"gradient"',
        "glow.motion": '"beat"',
        "glow.thickness": "4",
        "glow.spread": "72",
        "glow.brightness": "1.0",
        "glow.corner_radius": "12",
        "glow.beat_decay_ms": "180",
        "glow.gradient_speed": "0.05",
        "audio.sensitivity": "1.0"
    })

    function parse(text) {
        const values = {};
        let section = "";
        for (const line of text.split("\n")) {
            const header = /^\[([\w.]+)\]\s*$/.exec(line);
            if (header) {
                section = header[1] + ".";
                continue;
            }
            const pair = /^(\w+)\s*=\s*(.+)$/.exec(line);
            if (!pair)
                continue;
            try {
                values[section + pair[1]] = JSON.parse(pair[2]);
            } catch (_) {
                // This page does not edit values that are not plain JSON literals.
            }
        }
        return values;
    }

    function refresh() {
        if (!readConfig.running && !hasWork())
            readConfig.running = true;
    }

    function hasWork() {
        return writeConfig.running || Object.keys(pending).length > 0;
    }

    // Shows the value at once and queues it for the daemon.
    function change(key, value, toml) {
        message = "";
        config = Object.assign({}, config, { [key]: value });
        pending = Object.assign({}, pending, { [key]: toml ?? JSON.stringify(value) });
        if (!writeConfig.running && !writeDelay.running)
            writeDelay.start();
    }

    function writeNext() {
        const key = Object.keys(pending)[0];
        if (key === undefined) {
            refresh();
            return;
        }
        const rest = Object.assign({}, pending);
        delete rest[key];
        writeConfig.command = ["penumbra", "set", "--", key, pending[key]];
        pending = rest;
        writeConfig.running = true;
    }

    Timer {
        interval: 2000
        running: root.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: root.refresh()
    }

    // Limits writes while a slider moves.
    Timer {
        id: writeDelay
        interval: 80
        onTriggered: root.writeNext()
    }

    Process {
        id: readConfig
        command: ["penumbra", "get"]
        stdout: StdioCollector { id: configText }
        onExited: (code) => {
            root.reachable = code === 0;
            // A change made during this read is newer than its result.
            if (code === 0 && !root.hasWork())
                root.config = root.parse(configText.text);
        }
    }

    Process {
        id: writeConfig
        stderr: StdioCollector { id: writeErrors }
        onExited: (code) => {
            if (code !== 0)
                root.message = writeErrors.text.trim() || Translation.tr("Penumbra did not accept the change.");
            root.writeNext();
        }
    }

    Process {
        command: ["penumbra", "effects", "list"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: root.effects = text.split("\n").map(line => line.trim().split(/\s+/)[0]).filter(name => name !== "")
        }
    }

    component SettingSwitch: ConfigSwitch {
        required property string key
        enabled: root.ready
        checked: root.config?.[key] ?? false
        onClicked: {
            root.change(key, !root.config[key]);
            checked = Qt.binding(() => root.config?.[key] ?? false);
        }
    }

    component SettingSlider: RowLayout {
        id: row
        required property string key
        required property string text
        required property string icon
        required property real from
        required property real to
        property real step: 1
        property int decimals: 0
        property string unit: ""

        Layout.fillWidth: true
        Layout.leftMargin: 8
        Layout.rightMargin: 8
        spacing: 10
        enabled: root.ready
        opacity: enabled ? 1 : 0.4

        MaterialSymbol {
            text: row.icon
            iconSize: Appearance.font.pixelSize.larger
            color: Appearance.colors.colOnSecondaryContainer
        }
        StyledText {
            Layout.preferredWidth: 130
            text: row.text
            color: Appearance.colors.colOnSecondaryContainer
        }
        StyledSlider {
            configuration: StyledSlider.Configuration.XS
            stopIndicatorValues: []
            from: row.from
            to: row.to
            stepSize: row.step
            snapMode: Slider.SnapAlways
            value: root.config?.[row.key] ?? row.from
            tooltipContent: value.toFixed(row.decimals) + row.unit
            Accessible.name: row.text
            onMoved: {
                const text = value.toFixed(row.decimals);
                root.change(row.key, Number(text), text);
            }
        }
        StyledText {
            Layout.preferredWidth: 60
            horizontalAlignment: Text.AlignRight
            font.family: Appearance.font.family.numbers
            text: Number(root.config?.[row.key] ?? 0).toFixed(row.decimals) + row.unit
            color: Appearance.colors.colSubtext
        }
    }

    component SettingChoice: ConfigSelectionArray {
        required property string key
        enabled: root.ready
        currentValue: root.config?.[key] ?? null
        onSelected: newValue => root.change(key, newValue)
    }

    component ColorPair: RowLayout {
        id: pair
        required property string key
        required property string label
        Layout.fillWidth: true
        spacing: 8
        enabled: root.ready

        Repeater {
            model: 2

            RowLayout {
                id: slot
                required property int index
                readonly property string saved: root.config?.[pair.key]?.[index] ?? "#000000"
                Layout.fillWidth: true
                spacing: 8

                function save(hex) {
                    const colors = Array.from(root.config[pair.key]);
                    colors[index] = hex.toLowerCase();
                    root.change(pair.key, colors);
                }

                Rectangle {
                    implicitWidth: 40
                    implicitHeight: 40
                    radius: Appearance.rounding.small
                    color: slot.saved
                    border.width: swatch.activeFocus ? 2 : 1
                    border.color: swatch.activeFocus ? Appearance.colors.colPrimary : Appearance.m3colors.m3outlineVariant

                    MouseArea {
                        id: swatch
                        anchors.fill: parent
                        activeFocusOnTab: true
                        cursorShape: Qt.PointingHandCursor
                        Accessible.role: Accessible.Button
                        Accessible.name: Translation.tr("%1, pick color %2").arg(pair.label).arg(slot.index + 1)
                        Accessible.onPressAction: pick()
                        Keys.onReturnPressed: pick()
                        Keys.onSpacePressed: pick()
                        onClicked: pick()

                        function pick() {
                            colorDialog.slot = slot;
                            colorDialog.selectedColor = slot.saved;
                            colorDialog.open();
                        }
                    }
                }

                MaterialTextField {
                    id: hexField
                    Layout.fillWidth: true
                    wrapMode: TextEdit.NoWrap
                    placeholderText: Translation.tr("Color %1").arg(slot.index + 1)
                    Accessible.name: Translation.tr("%1, color %2").arg(pair.label).arg(slot.index + 1)
                    validator: RegularExpressionValidator { regularExpression: /#[0-9a-fA-F]{6}/ }
                    text: slot.saved
                    onEditingFinished: {
                        if (text.toLowerCase() !== slot.saved)
                            slot.save(text);
                        text = Qt.binding(() => slot.saved);
                    }
                }
            }
        }
    }

    ColorDialog {
        id: colorDialog
        property var slot: null
        title: Translation.tr("Pick a glow color")
        onAccepted: slot?.save(selectedColor.toString())
    }

    NoticeBox {
        Layout.fillWidth: true
        visible: !root.reachable
        materialIcon: "error"
        text: Translation.tr("Penumbra is not running.")

        RippleButtonWithIcon {
            materialIcon: "play_arrow"
            mainText: Translation.tr("Start Penumbra")
            onClicked: Quickshell.execDetached(["systemctl", "--user", "start", "penumbra.service"])
        }
    }

    StyledText {
        Layout.fillWidth: true
        visible: root.message !== ""
        wrapMode: Text.WordWrap
        color: Appearance.colors.colError
        text: root.message
        Accessible.role: Accessible.AlertMessage
    }

    ContentSection {
        icon: "blur_on"
        title: Translation.tr("Edge glow")

        SettingSwitch {
            key: "enabled"
            buttonIcon: "power_settings_new"
            text: Translation.tr("Show the glow while music plays")
            StyledToolTip {
                text: Translation.tr("Win+Alt+; changes the same setting")
            }
        }

        ContentSubsection {
            title: Translation.tr("Effect")
            SettingChoice {
                key: "effect"
                options: root.effects.map(name => ({
                    displayName: name.charAt(0).toUpperCase() + name.slice(1),
                    icon: ({ glow: "blur_on", spectrum: "equalizer", breathe: "air" })[name] ?? "auto_awesome",
                    value: name
                }))
            }
        }

        ContentSubsection {
            title: Translation.tr("Border")
            SettingSlider {
                key: "glow.thickness"
                icon: "line_weight"
                text: Translation.tr("Thickness")
                from: 1
                to: 64
                unit: " px"
            }
            SettingSlider {
                key: "glow.spread"
                icon: "blur_linear"
                text: Translation.tr("Glow spread")
                from: 0
                to: 256
                unit: " px"
            }
            SettingSlider {
                key: "glow.brightness"
                icon: "brightness_6"
                text: Translation.tr("Brightness")
                from: 0
                to: 2
                step: 0.05
                decimals: 2
            }
            SettingSlider {
                key: "glow.corner_radius"
                icon: "rounded_corner"
                text: Translation.tr("Corner radius")
                from: 0
                to: 64
                unit: " px"
            }
        }
    }

    ContentSection {
        icon: "graphic_eq"
        title: Translation.tr("Motion")

        SettingChoice {
            key: "glow.motion"
            options: [
                { displayName: Translation.tr("Follow the beat"), icon: "music_note", value: "beat" },
                { displayName: Translation.tr("Slow pulse"), icon: "air", value: "breathe" },
                { displayName: Translation.tr("Still"), icon: "pause", value: "static" }
            ]
        }
        SettingSlider {
            key: "audio.sensitivity"
            icon: "hearing"
            text: Translation.tr("Beat sensitivity")
            from: 0.1
            to: 4
            step: 0.1
            decimals: 1
        }
        SettingSlider {
            key: "glow.beat_decay_ms"
            icon: "timelapse"
            text: Translation.tr("Beat fade")
            from: 50
            to: 2000
            step: 10
            unit: " ms"
        }
        SettingSlider {
            key: "glow.gradient_speed"
            icon: "rotate_left"
            text: Translation.tr("Color rotation")
            from: 0
            to: 1
            step: 0.01
            decimals: 2
            unit: "/s"
        }
    }

    ContentSection {
        icon: "palette"
        title: Translation.tr("Colors")

        SettingChoice {
            key: "colors.source"
            options: [
                { displayName: Translation.tr("Album cover"), icon: "album", value: "album" },
                { displayName: Translation.tr("My colors"), icon: "colorize", value: "custom" }
            ]
        }
        SettingChoice {
            key: "glow.mode"
            options: [
                { displayName: Translation.tr("Two colors"), icon: "gradient", value: "gradient" },
                { displayName: Translation.tr("One color"), icon: "circle", value: "solid" }
            ]
        }
        ContentSubsection {
            title: Translation.tr("My colors")
            visible: root.config?.["colors.source"] === "custom"
            ColorPair {
                key: "colors.custom"
                label: Translation.tr("My colors")
            }
        }
        ContentSubsection {
            title: Translation.tr("Colors for songs without a cover")
            visible: root.config?.["colors.source"] === "album"
            ColorPair {
                key: "colors.fallback"
                label: Translation.tr("Colors for songs without a cover")
            }
        }
    }

    ContentSection {
        icon: "tune"
        title: Translation.tr("Behavior")

        SettingSwitch {
            key: "behavior.hide_on_fullscreen"
            buttonIcon: "fullscreen"
            text: Translation.tr("Hide behind fullscreen windows")
        }
        SettingSwitch {
            key: "behavior.hide_on_gamemode"
            buttonIcon: "sports_esports"
            text: Translation.tr("Hide while GameMode is active")
        }
        SettingSwitch {
            key: "keep_awake_while_playing"
            buttonIcon: "coffee"
            text: Translation.tr("Keep the screen awake while music plays")
        }
        SettingSwitch {
            key: "notifications.flash"
            buttonIcon: "notifications_active"
            text: Translation.tr("Flash the border on notifications")
        }
        SettingSlider {
            key: "behavior.idle_timeout_ms"
            icon: "hourglass_bottom"
            text: Translation.tr("Wait after pause")
            from: 0
            to: 60000
            step: 500
            unit: " ms"
        }
        SettingSlider {
            key: "behavior.fade_ms"
            icon: "gradient"
            text: Translation.tr("Fade time")
            from: 0
            to: 5000
            step: 50
            unit: " ms"
        }
    }

    Flow {
        Layout.fillWidth: true
        spacing: 8

        RippleButtonWithIcon {
            materialIcon: "restart_alt"
            mainText: Translation.tr("Reset border and motion")
            enabled: root.ready
            onClicked: {
                for (const [key, toml] of Object.entries(root.lookDefaults))
                    root.change(key, JSON.parse(toml), toml);
            }
        }
        RippleButtonWithIcon {
            materialIcon: "open_in_new"
            mainText: Translation.tr("Displays, players and plugins")
            onClicked: Quickshell.execDetached(["penumbra-settings"])
        }
    }
}
