import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import qs.services
import qs.modules.common
import qs.modules.common.widgets

ContentPage {
    id: root
    forceWidth: true

    readonly property string control: "kreo-hub"
    readonly property bool busy: changeSettings.running
    // True while the user has edited a control and not applied it yet.
    property bool dirty: false
    property string mode: ""
    // Index of the music effect that the Hub read from the keyboard, or -1.
    property int musicEffect: -1
    readonly property var musicEffects: [
        Translation.tr("Audio dance - soft"), Translation.tr("Dazzling - rock"),
        Translation.tr("Clouds rise and snow fly - routine"), Translation.tr("Light Field Change - voice"),
        Translation.tr("The gurgling stream - regular"), Translation.tr("Blooming - passion"),
        Translation.tr("Pearl falling jade plate - rock"), Translation.tr("Clouds follow the moon - passion"),
        Translation.tr("Mountains and Flowing Waters - regular"), Translation.tr("Raining like silk - regular")
    ]
    property string status: ""

    function run(args) {
        status = "";
        changeSettings.command = [control, ...args];
        changeSettings.running = true;
    }

    Process {
        id: readSettings
        command: [root.control, "get", "--json"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const saved = JSON.parse(text);
                    root.mode = saved.mode;
                    lighting.currentIndex = saved.lighting;
                    root.musicEffect = saved.audio;
                    gain.value = saved.gain;
                    smoothness.value = saved.smoothness;
                } catch (error) {
                    root.status = Translation.tr("Could not read saved Kreo settings.");
                }
            }
        }
    }

    Process {
        id: changeSettings
        stderr: StdioCollector { id: errors }
        onExited: (code) => {
            if (code !== 0) {
                root.dirty = false;
                readSettings.running = true;
                root.status = errors.text.trim() || Translation.tr("Could not apply Kreo settings. Check that the Hub and keyboard are connected.");
                return;
            }
            root.dirty = false;
            readSettings.running = true;
            root.mode = command[1] === "open" ? "native" : command[1] === "music" ? "audio" : command[1];
            root.status = root.mode === "native" ? Translation.tr("Opened Kreo KB Hub.") : Translation.tr("Applied and saved.");
        }
    }

    // The service follows changes made in the Hub. Show them here.
    Timer {
        interval: 3000
        repeat: true
        running: root.visible && !root.busy && !root.dirty
        onTriggered: if (!readSettings.running) readSettings.running = true
    }

    ContentSection {
        icon: "keyboard"
        title: Translation.tr("Swarm 75 lighting")

        StyledText {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: root.mode === "audio" ? Translation.tr("Saved mode: Music")
                : root.mode === "lighting" ? Translation.tr("Saved mode: Keyboard lighting")
                : root.mode === "native" ? Translation.tr("The Hub manages lighting.") : ""
        }

        ComboBox {
            id: lighting
            Layout.fillWidth: true
            Accessible.name: Translation.tr("Keyboard lighting effect")
            currentIndex: -1
            onActivated: root.dirty = true
            displayText: currentIndex < 0 ? Translation.tr("Select a lighting effect") : currentText
            enabled: !root.busy
            model: [
                Translation.tr("Static"), Translation.tr("Breathing"), Translation.tr("Color Cycle"),
                Translation.tr("Reactive Line"), Translation.tr("Raindrops"), Translation.tr("Color Wheel"),
                Translation.tr("Reactive Ripples"), Translation.tr("Twinkling Stars"), Translation.tr("Retro Snake"),
                Translation.tr("Neon Stream"), Translation.tr("Reaction Single Key"), Translation.tr("Sinewave"),
                Translation.tr("Color Windmill"), Translation.tr("Color Waterfall"), Translation.tr("Blossom"),
                Translation.tr("Static Per Key"), Translation.tr("Off")
            ]
        }

        Button {
            text: Translation.tr("Apply lighting effect")
            enabled: !root.busy && lighting.currentIndex >= 0
            onClicked: root.run(["lighting", String(lighting.currentIndex)])
        }
    }

    ContentSection {
        icon: "music_note"
        title: Translation.tr("Music lighting")

        StyledText {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: (root.musicEffect >= 0 && root.musicEffect < root.musicEffects.length
                ? Translation.tr("Music effect stored in the keyboard: %1").arg(root.musicEffects[root.musicEffect])
                : Translation.tr("The keyboard plays the music effect stored in it."))
                + "\n" + Translation.tr("Change the effect with the mouse in the Hub. The Hub cannot store a music effect any other way.")
        }

        Button {
            text: Translation.tr("Change music effect in the Hub")
            enabled: !root.busy
            onClicked: root.run(["open", "audio"])
        }

        RowLayout {
            Layout.fillWidth: true
            StyledText {
                Layout.fillWidth: true
                text: Translation.tr("Gain factor")
            }
            SpinBox {
                id: gain
                Accessible.name: Translation.tr("Gain factor")
                onValueModified: root.dirty = true
                enabled: !root.busy
                from: 5
                to: 20
                value: 19
                textFromValue: (value, locale) => Number(value / 10).toLocaleString(locale, "f", 1)
            }
        }

        RowLayout {
            Layout.fillWidth: true
            StyledText {
                Layout.fillWidth: true
                text: Translation.tr("Smoothness")
            }
            StyledSpinBox {
                id: smoothness
                Accessible.name: Translation.tr("Smoothness")
                onValueModified: root.dirty = true
                enabled: !root.busy
                from: 1
                to: 12
                value: 8
            }
        }

        Button {
            text: Translation.tr("Apply music effect")
            enabled: !root.busy
            onClicked: root.run(["music", "--gain", (gain.value / 10).toFixed(1), "--smoothness", String(smoothness.value)])
        }
    }

    ContentSection {
        icon: "tune"
        title: Translation.tr("Kreo KB Hub editors")

        StyledText {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: Translation.tr("Opening an editor lets the Hub manage lighting. Apply an effect here to restore automatic control.")
        }

        Flow {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: [
                    { section: "lighting", label: Translation.tr("Colors and per-key lighting") },
                    { section: "audio", label: Translation.tr("Music colors and brightness") },
                    { section: "keys", label: Translation.tr("Key assignments and profiles") },
                    { section: "macros", label: Translation.tr("Macro editor") },
                    { section: "device", label: Translation.tr("Device settings") }
                ]

                Button {
                    required property var modelData
                    text: modelData.label
                    enabled: !root.busy
                    onClicked: root.run(["open", modelData.section])
                }
            }
        }
    }

    StyledText {
        Layout.fillWidth: true
        visible: root.busy || root.status !== ""
        wrapMode: Text.WordWrap
        text: root.busy ? Translation.tr("Contacting Kreo KB Hub…") : root.status
        Accessible.role: Accessible.StaticText
    }
}
