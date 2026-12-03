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

    readonly property string control: Quickshell.env("HOME") + "/.local/bin/kreo-kb-hub-control"
    property string status: ""

    Process {
        command: [root.control, "get"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                const tuning = text.trim().split(/\s+/);
                if (tuning.length === 2) {
                    gain.value = Number(tuning[0]);
                    smoothness.value = Number(tuning[1]);
                }
            }
        }
    }

    Process {
        id: applyTuning
        stderr: StdioCollector { id: errors }
        onExited: (code, exitStatus) => {
            root.status = code === 0 ? Translation.tr("Applied to Kreo KB Hub")
                : errors.text.trim() || Translation.tr("Could not apply settings. Check that Kreo KB Hub is running.");
        }
    }

    ContentSection {
        icon: "keyboard"
        title: Translation.tr("Kreo Swarm audio lighting")

        RowLayout {
            Layout.fillWidth: true
            StyledText {
                Layout.fillWidth: true
                text: Translation.tr("Gain factor")
            }
            SpinBox {
                id: gain
                Accessible.name: Translation.tr("Gain factor")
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
                from: 1
                to: 12
                value: 8
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Button {
                text: Translation.tr("Apply")
                Accessible.name: text
                enabled: !applyTuning.running
                onClicked: {
                    root.status = "";
                    applyTuning.command = [root.control, String(gain.value), String(smoothness.value)];
                    applyTuning.running = true;
                }
            }
            StyledText {
                Layout.fillWidth: true
                text: root.status
                wrapMode: Text.WordWrap
                Accessible.role: Accessible.StaticText
            }
        }
    }
}
