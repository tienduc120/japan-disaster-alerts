# Privacy policy

Japan Disaster Alerts keeps what you set on your own PC and sends it nowhere else.

## What it keeps

- **Your settings**: the webhook address, the prefectures you chose, the earthquake strength, the other choices in the settings window, and its light or dark theme. They are kept in files in your user folder (`%APPDATA%\japan-disaster-alerts`), or in the app's own storage when it is installed from the Microsoft Store.
- **Its history**: which alerts it already sent and when it last read the feeds, so a restart does not send an alert twice. It is kept beside the settings.
- **A log** of what it did, beside the settings, started afresh each time the program starts. It never holds the webhook address.

Uninstalling the Microsoft Store app deletes all of these.

## What it connects to

- **The Japan Meteorological Agency's public feeds** (`www.data.jma.go.jp`), to read its alerts.
- **P2P Quake** (`api.p2pquake.net`), for earthquake early warnings.
- **The webhook you set**, such as a Discord channel, to post alerts there. Nothing is posted anywhere else.

It sends no analytics, no usage data, and nothing about you or your PC to anyone. It does not use your location: it alerts for the prefectures you choose.

## Contact

Questions or concerns: open an issue at https://github.com/tienduc120/japan-disaster-alerts/issues.
