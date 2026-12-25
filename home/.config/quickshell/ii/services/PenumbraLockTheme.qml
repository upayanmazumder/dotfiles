pragma Singleton
pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import qs

Singleton {
    id: root

    readonly property bool ready: snapshot.locked && snapshot.ownerPresent
        && snapshot.palette !== null && coverImage.status === Image.Ready
    readonly property url cover: root.ready ? coverImage.source : ""
    readonly property color primary: root.ready ? snapshot.palette[0] : "transparent"
    readonly property color secondary: root.ready ? snapshot.palette[1] : "transparent"

    QtObject {
        id: snapshot

        readonly property bool locked: GlobalStates.screenLocked
        readonly property string runtime: Quickshell.env("XDG_RUNTIME_DIR") ?? ""
        readonly property string directory: runtime.startsWith("/") ? runtime + "/penumbra" : ""
        readonly property string coverUrl: "file://" + directory.split("/").map(encodeURIComponent).join("/") + "/cover.png"

        property int lockGeneration: 0
        property bool ownerPresent: false
        property string stateRevision: ""
        property var palette: null
        property string coverRevision: ""
        property string pngRevision: ""

        onLockedChanged: {
            if (locked)
                return;

            lockGeneration++;
            probe.running = false;
            ownerPresent = false;
            stateRevision = "";
            palette = null;
            coverRevision = "";
            pngRevision = "";
        }

        function parsePalette(text: string): var {
            let state;
            try {
                state = JSON.parse(text);
            } catch (_) {
                return null;
            }

            const track = state?.track;
            const colors = state?.palette;
            const hex = /^#[0-9a-f]{6}$/i;
            if (!track || typeof track.title !== "string" || !Array.isArray(colors) || colors.length !== 2
                || colors.some(color => typeof color !== "string" || !hex.test(color)))
                return null;
            return colors;
        }

        function applyProbe(text: string): void {
            // The header carries revisions and the PNG signature result. Only a changed state has a body.
            const header = /^([^\n]*)\n([^\n]*)\n([01])\n/.exec(text);
            if (!header) {
                ownerPresent = false;
                return;
            }

            const [, state, art, isPng] = header;
            if (stateRevision !== state) {
                stateRevision = state;
                palette = state ? parsePalette(text.slice(header[0].length)) : null;
            }
            if (coverRevision !== art) {
                coverRevision = art;
                pngRevision = isPng === "1" ? art : "";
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

            revision() {
                [ -f "$1" ] && [ ! -L "$1" ] && stat -c '%d:%i:%s:%y:%z' -- "$1" 2>/dev/null
            }
            state=$(revision "$1/state.json")
            art=$(revision "$1/cover.png")
            png=0
            if [ -n "$art" ] && [ "$art" != "$3" ] &&
                [ "$(od -An -tx1 -N8 -- "$1/cover.png" 2>/dev/null)" = ' 89 50 4e 47 0d 0a 1a 0a' ]; then
                png=1
            fi
            printf '%s\\n' "$state" "$art" "$png"
            if [ -n "$state" ] && [ "$state" != "$2" ]; then
                cat -- "$1/state.json"
            fi
        `, "penumbra-lock-theme", snapshot.directory, snapshot.stateRevision, snapshot.coverRevision]

        stdout: StdioCollector { id: probeOutput }
        onExited: (code, status) => {
            if (!snapshot.locked || snapshot.lockGeneration !== probe.lockGeneration)
                return;
            snapshot.applyProbe(code === 0 && status === 0 ? probeOutput.text : "");
        }
    }

    Image {
        id: coverImage
        visible: false
        asynchronous: true
        source: snapshot.locked && snapshot.pngRevision !== ""
            ? snapshot.coverUrl + "?revision=" + encodeURIComponent(snapshot.pngRevision) : ""
    }
}
