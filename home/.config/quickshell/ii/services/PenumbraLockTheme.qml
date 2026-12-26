pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import qs

// Reads Penumbra's exported state while the session is locked.
Singleton {
    id: root

    // The palette is valid while locked and the daemon owns its bus name.
    readonly property bool ready: snapshot.locked && snapshot.ownerPresent && snapshot.palette !== null
    readonly property color primary: root.ready ? snapshot.palette[0] : "transparent"
    readonly property color secondary: root.ready ? snapshot.palette[1] : "transparent"
    // The lock draws the edge glow when the desktop glow would show.
    readonly property bool glow: root.ready && snapshot.enabled && snapshot.playing
    // Beat strength from the daemon, 0 to 1. It is 0 while the glow is hidden.
    readonly property real beat: root.glow ? snapshot.beat : 0

    QtObject {
        id: snapshot

        readonly property bool locked: GlobalStates.screenLocked
        readonly property string runtime: Quickshell.env("XDG_RUNTIME_DIR") ?? ""
        readonly property string directory: runtime.startsWith("/") ? runtime + "/penumbra" : ""

        property int lockGeneration: 0
        property bool ownerPresent: false
        property string stateRevision: ""
        property var palette: null
        property bool enabled: false
        property bool playing: false
        property real beat: 0

        onLockedChanged: {
            if (locked)
                return;

            lockGeneration++;
            probe.running = false;
            ownerPresent = false;
            stateRevision = "";
            palette = null;
            enabled = false;
            playing = false;
            beat = 0;
        }

        function applyState(text: string): void {
            let state;
            try {
                state = JSON.parse(text);
            } catch (_) {
                state = null;
            }

            const colors = state?.palette;
            const hex = /^#[0-9a-f]{6}$/i;
            const valid = Array.isArray(colors) && colors.length === 2
                && colors.every(color => typeof color === "string" && hex.test(color));
            palette = valid ? colors : null;
            enabled = state?.enabled === true;
            playing = state?.status === "Playing";
        }

        function applyProbe(text: string): void {
            // The first line is the state revision. Only a changed state has a body.
            const header = /^([^\n]*)\n/.exec(text);
            if (!header) {
                ownerPresent = false;
                return;
            }

            const state = header[1];
            if (stateRevision !== state) {
                stateRevision = state;
                applyState(state ? text.slice(header[0].length) : "");
            }
            ownerPresent = true;
        }
    }

    Timer {
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: snapshot.locked && snapshot.directory !== ""
        onTriggered: {
            if (probe.running)
                return;
            probe.lockGeneration = snapshot.lockGeneration;
            probe.running = true;
        }
    }

    // The daemon sends beat signals at most 8 times per second.
    Process {
        id: beats
        running: snapshot.locked && snapshot.ownerPresent
        command: ["penumbra", "watch", "--json", "--beats"]
        stdout: SplitParser {
            onRead: line => {
                let event;
                try {
                    event = JSON.parse(line);
                } catch (_) {
                    return;
                }
                if (event?.event === "beat" && typeof event.data === "number") {
                    snapshot.beat = Math.max(0, Math.min(1, event.data));
                    beatTimeout.restart();
                }
            }
        }
        onExited: snapshot.beat = 0
    }

    // Drop the beat to 0 when the signals stop, for example in silence.
    Timer {
        id: beatTimeout
        interval: 400
        onTriggered: snapshot.beat = 0
    }

    Process {
        id: probe
        property int lockGeneration: -1

        // Ask the bus itself about ownership, without contacting or activating Penumbra.
        // Inodes and nanosecond timestamps distinguish atomic replacements at the same path.
        environment: ({ LC_ALL: "C" })
        command: ["timeout", "-k", "0.2s", "0.8s", "sh", "-c", `
            [ -d "$1" ] || exit 1
            busctl --user --auto-start=no call org.freedesktop.DBus /org/freedesktop/DBus \
                org.freedesktop.DBus GetNameOwner s dev.upayan.Penumbra >/dev/null 2>&1 || exit 1

            file="$1/state.json"
            state=""
            if [ -f "$file" ] && [ ! -L "$file" ]; then
                state=$(stat -c '%d:%i:%s:%y:%z' -- "$file" 2>/dev/null)
            fi
            printf '%s\\n' "$state"
            if [ -n "$state" ] && [ "$state" != "$2" ]; then
                cat -- "$file"
            fi
        `, "penumbra-lock-theme", snapshot.directory, snapshot.stateRevision]

        stdout: StdioCollector { id: probeOutput }
        onExited: (code, status) => {
            if (!snapshot.locked || snapshot.lockGeneration !== probe.lockGeneration)
                return;
            snapshot.applyProbe(code === 0 && status === 0 ? probeOutput.text : "");
        }
    }
}
