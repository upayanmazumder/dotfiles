# Campus Wi-Fi sign-in

`campus-portal/` contains a Rust daemon. It signs in to the open campus Wi-Fi captive portal and keeps the session active. The systemd user unit `campus-portal.service` runs it. Super+I → Campus Wi-Fi shows its state and holds the account settings.

## Install

```sh
cargo install --locked --path campus-portal --root ~/.local
./apply.sh --configs
systemctl --user daemon-reload
systemctl --user enable --now campus-portal.service
```

After a source change, run the `cargo install` command again. Then run `systemctl --user restart campus-portal.service`.

## Credentials

Open Settings with Super+I and select Campus Wi-Fi. Enter the username and the password, then select Save. An empty password field keeps the saved password. The portal is case-sensitive, so enter the username exactly as the campus issued it.

The settings page sends both values on stdin to `campus-portal credentials set`. They never appear in command arguments. The login keyring stores them through the Secret Service, under the attribute `service=campus-portal`. Git and the configuration file never contain them. PAM unlocks the keyring at the SDDM login. A locked keyring shows a prompt and delays the sign-in.

`campus-portal credentials clear` removes both values.

## Sign-in rules

The daemon sends the credentials only when all of these are true:

1. The Wi-Fi profile is an open infrastructure network. It has no key management.
2. The SSID has a campus token: `VIT`, `VIT` with a band suffix such as `VIT5G` or `VIT2.4G`, or a prefixed name such as `T-VIT`, `S-VIT`, `LHA-VIT` or `D-ANX-VIT`.
3. The probe to `http://connectivitycheck.gstatic.com/generate_204` is intercepted by the campus portal host. The gateway check counts only when the probe gets no answer.

The daemon always sends the sign-in POST to the fixed portal address. A redirect cannot change that destination. Every success is confirmed by a probe that reaches the internet. The portal offers sign-in over plain HTTP only. Its HTTPS certificate chain is self-signed and cannot be verified.

A refusal delays the next attempt with the same credentials. The delay starts at 1 minute and doubles to 30 minutes. This prevents a portal lockout. A refusal is never permanent. After the nightly outage, the portal can show its login page for valid credentials for a short time. On 2026-12-14 at 03:29 it did this once. Saving new credentials, or selecting Sign in now, clears the delay. Other failures back off from 5 seconds to 5 minutes.

## Network switching

The daemon never leaves a network that you chose. On a phone hotspot or any other non-campus network, it does nothing.

The daemon activates a campus network only when all of these are true:

1. Wi-Fi is on, and the device still allows autoconnect. `nmcli device disconnect` turns autoconnect off until the next connection.
2. The Wi-Fi device has been disconnected for 30 seconds. NetworkManager can reconnect by itself during this time.
3. No non-campus Wi-Fi network was active or activating during the last 60 seconds.

It prefers a saved open campus profile and picks the strongest visible campus network. It waits at least 60 seconds between two activations. NetworkManager autoconnect stays unchanged, so NetworkManager can still select `T-VIT` by itself.

## Nightly outage

The campus portal and internet access stop from 01:30 to 03:30 local time. The Wi-Fi network stays available. The daemon keeps the association and does not send credentials while the portal is unreachable. It probes once a minute during the outage. From 03:28 to 03:50 it probes every 10 seconds and signs in again when the portal intercepts the probe.

Change the window in `~/.config/campus-portal/config.json` with `outage_start` and `outage_end` in `HH:MM` format. Then run `campus-portal reload`.

NetworkManager can drop and rejoin `T-VIT` many times during the outage. The daemon does not act during those cycles, because NetworkManager reconnects within its grace time.

omp keeps waiting through the outage. `retry.maxRetries` is `40` in `home/.omp/agent/config.yml`. The retry delay doubles to 5 minutes, so 40 retries cover about 2.6 hours. A running omp request then continues when the internet returns. An omp process reads this setting when it starts, so restart older sessions once.

## Commands

| Command | Action |
| --- | --- |
| `campus-portal status` | Shows the state, the network, and the saved account. |
| `campus-portal status --json` | Prints the same data for the settings page. |
| `campus-portal enable` / `disable` | Turns automatic sign-in and reconnection on or off. |
| `campus-portal reload` | Reloads the settings, clears sign-in blocks and checks now. |
| `journalctl --user -u campus-portal` | Shows state changes and failures. |

The daemon writes its state to `$XDG_RUNTIME_DIR/campus-portal/status.json`. That file contains no secrets.

## Tests

`./tests/ci.sh` runs `cargo fmt --check`, `cargo clippy` and `cargo test` for the crate. The integration tests run the real HTTP client against a local fake portal.
