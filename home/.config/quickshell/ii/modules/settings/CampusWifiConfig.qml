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

    readonly property string control: Quickshell.env("HOME") + "/.local/bin/campus-portal"
    property var info: null
    property string message: ""
    property bool messageIsError: false
    readonly property bool busy: saveCredentials.running || runAction.running
    readonly property var stateLabels: ({
        "starting": Translation.tr("Starting"),
        "online": Translation.tr("Signed in"),
        "signing_in": Translation.tr("Signing in"),
        "portal_unreachable": Translation.tr("Portal not answering"),
        "scheduled_outage": Translation.tr("Nightly outage"),
        "other_portal": Translation.tr("Other portal"),
        "other_network": Translation.tr("Other network"),
        "connecting": Translation.tr("Connecting"),
        "disconnected": Translation.tr("Disconnected"),
        "reconnecting": Translation.tr("Reconnecting"),
        "wifi_off": Translation.tr("Wi-Fi off"),
        "no_device": Translation.tr("No Wi-Fi device"),
        "needs_credentials": Translation.tr("Credentials needed"),
        "credentials_rejected": Translation.tr("Credentials refused"),
        "paused": Translation.tr("Paused"),
        "error": Translation.tr("Error")
    })

    function refresh() {
        if (!readStatus.running)
            readStatus.running = true;
    }

    function report(text, isError) {
        message = text;
        messageIsError = isError;
    }

    function act(args) {
        report("", false);
        runAction.command = [control, ...args];
        runAction.running = true;
    }

    Timer {
        interval: 3000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: root.refresh()
    }

    Process {
        id: readStatus
        command: [root.control, "status", "--json"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    root.info = JSON.parse(text);
                    if (!username.activeFocus && username.text === "" && root.info.username)
                        username.text = root.info.username;
                } catch (error) {
                    root.info = null;
                }
            }
        }
    }

    Process {
        id: saveCredentials
        command: [root.control, "credentials", "set"]
        stdinEnabled: true
        stderr: StdioCollector { id: saveErrors }
        onStarted: {
            write(username.text.trim() + "\n" + password.text + "\n");
            stdinEnabled = false;
        }
        onExited: (code) => {
            stdinEnabled = true;
            if (code === 0) {
                password.text = "";
                root.report(Translation.tr("Saved. Signing in when a campus network is connected."), false);
            } else {
                root.report(saveErrors.text.trim().replace(/^error: /, "") || Translation.tr("Could not save the credentials."), true);
            }
            root.refresh();
        }
    }

    Process {
        id: runAction
        stderr: StdioCollector { id: actionErrors }
        onExited: (code) => {
            if (code !== 0)
                root.report(actionErrors.text.trim().replace(/^error: /, "") || Translation.tr("The command failed."), true);
            root.refresh();
        }
    }

    ContentSection {
        icon: "wifi"
        title: Translation.tr("Campus Wi-Fi")

        StyledText {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            font.pixelSize: Appearance.font.pixelSize.large
            text: !root.info ? Translation.tr("Reading the state…")
                : !root.info.running ? Translation.tr("The sign-in service is not running.")
                : (root.stateLabels[root.info.status.state] ?? root.info.status.state)
                  + (root.info.status.ssid ? " · " + root.info.status.ssid : "")
            Accessible.role: Accessible.StaticText
        }

        StyledText {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Appearance.colors.colSubtext
            visible: text !== ""
            text: {
                if (!root.info?.running)
                    return Translation.tr("Start it with: systemctl --user enable --now campus-portal.service");
                const s = root.info.status;
                let lines = [s.detail];
                if (s.last_sign_in)
                    lines.push(Translation.tr("Last sign-in: %1").arg(new Date(s.last_sign_in).toLocaleString(Qt.locale(), Locale.ShortFormat)));
                return lines.join("\n");
            }
        }

        ConfigSwitch {
            buttonIcon: "autorenew"
            text: Translation.tr("Sign in and reconnect automatically")
            checked: root.info?.enabled ?? true
            enabled: !root.busy && root.info !== null
            onClicked: root.act([root.info?.enabled ? "disable" : "enable"])
            StyledToolTip {
                text: Translation.tr("Applies only to open campus networks. Other networks that you choose are never changed.")
            }
        }

        Button {
            text: Translation.tr("Sign in now")
            enabled: !root.busy && (root.info?.running ?? false)
            onClicked: root.act(["reload"])
        }
    }

    ContentSection {
        icon: "account_circle"
        title: Translation.tr("Account")

        StyledText {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            color: Appearance.colors.colSubtext
            text: Translation.tr("The portal is case-sensitive. The username and password stay in the login keyring. Leave the password empty to keep the saved one.")
        }

        MaterialTextField {
            id: username
            Layout.fillWidth: true
            placeholderText: Translation.tr("Username")
            Accessible.name: Translation.tr("Username")
            enabled: !root.busy
            inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
            wrapMode: TextEdit.NoWrap
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            MaterialTextField {
                id: password
                Layout.fillWidth: true
                placeholderText: root.info?.has_password ? Translation.tr("Password (saved)") : Translation.tr("Password")
                Accessible.name: Translation.tr("Password")
                enabled: !root.busy
                echoMode: showPassword.checked ? TextInput.Normal : TextInput.Password
                inputMethodHints: Qt.ImhHiddenText | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
                wrapMode: TextEdit.NoWrap
                onAccepted: saveButton.clicked()
            }

            Button {
                id: showPassword
                checkable: true
                text: checked ? Translation.tr("Hide") : Translation.tr("Show")
                Accessible.name: checked ? Translation.tr("Hide password") : Translation.tr("Show password")
            }
        }

        RowLayout {
            spacing: 8

            Button {
                id: saveButton
                text: Translation.tr("Save")
                enabled: !root.busy && username.text.trim() !== "" && (password.text !== "" || (root.info?.has_password ?? false))
                onClicked: {
                    root.report("", false);
                    saveCredentials.running = true;
                }
            }

            Button {
                text: Translation.tr("Remove")
                enabled: !root.busy && (root.info?.has_password || root.info?.username)
                onClicked: {
                    username.text = "";
                    password.text = "";
                    root.act(["credentials", "clear"]);
                }
            }
        }

        StyledText {
            Layout.fillWidth: true
            visible: root.message !== "" || root.info?.keyring_error
            wrapMode: Text.WordWrap
            color: root.messageIsError || (root.message === "" && root.info?.keyring_error) ? Appearance.colors.colError : Appearance.colors.colOnLayer1
            text: root.message !== "" ? root.message : Translation.tr("Keyring: %1").arg(root.info?.keyring_error ?? "")
            Accessible.role: Accessible.AlertMessage
        }
    }

    ContentSection {
        icon: "schedule"
        title: Translation.tr("Nightly outage")

        StyledText {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: Translation.tr("The campus portal stops from 01:30 to 03:30. The laptop stays on the network and signs in again within about ten seconds after the portal returns.")
        }
    }
}
