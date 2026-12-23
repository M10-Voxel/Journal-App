# J-TerminaL

Ein kleines Programm zum schnellen Eintragen und Nachsehen im [Journal](https://github.com/M10-Voxel/Journal-App/tree/Windows), wie Raycast oder Spotlight. Es wird nur per Tastatur bedient, hat keine Knöpfe und öffnet sich überall mit **Strg+Alt+Leertaste**.

J-TerminaL ist ein eigener Download und läuft auch ohne die Journal-App. Es nutzt dieselbe Datenbank wie die App, also denselben Vault.

## Installation unter Windows (x64)

Öffne das **J-TerminaL-Setup** aus dem passenden [Terminal-Release](https://github.com/M10-Voxel/Journal-App/releases?q=j-terminal). Es installiert für dein Windows-Konto, legt einen Startmenüeintrag an und startet J-TerminaL bei der nächsten Anmeldung im Hintergrund. Gibt es eine neue Version, steht unten links „Update“. Ein Klick lädt das Setup, installiert es und startet J-TerminaL neu (abschaltbar unter **F1 → Allgemein → Updates**). Die portable EXE öffnet stattdessen die Release-Seite. Über „Installierte Apps“ kannst du das Programm entfernen. Dein Journal bleibt erhalten.

Beim ersten Start auf einem neuen Gerät legt J-TerminaL seine Datenbank unter `%LOCALAPPDATA%\de.journal.local` an. Ist ein Journal-Vault konfiguriert, öffnet es diesen. Die portable Datei `j-terminal.exe` lässt sich auch direkt starten. Mit `--data <Ordner>` verwendest du ein separates Profil.

Ist das globale Kürzel belegt, zeigt das Terminal das verfügbare Ersatzkürzel an. Unter **F1 → Tastenkürzel** kannst du dein bevorzugtes Kürzel ändern. Über den Startmenüeintrag erreichst du auch die bereits laufende Instanz.

> Stand: Links eine Suchleiste mit `/`-Befehlen (`/Entry` öffnet das Eintragsformular), rechts ein endloser Kalender, der zugleich die Live-Vorschau ist (24-h-Bänder, Anlegen per Rechtsklick wie in der App). Kompaktes Formular mit vier Typen, „Wann“ (Datum │ Start – Ende), Wiederholung als Satz mit Lücken, Tag-, Symbol- und Erinnerungsauswahl. Enter bestätigt nur das Feld, Shift+Enter erstellt und lässt offen, Strg+Enter erstellt und schließt. (docs/input.md) · Plan: [docs/plan.md](docs/plan.md) · Aufgaben: [docs/roadmap.md](docs/roadmap.md)

## Installation unter Linux (x64)

Lade `J-TerminaL-<Version>-linux-x64.tar.gz` aus dem [Terminal-Release](https://github.com/M10-Voxel/Journal-App/releases?q=j-terminal), entpacke es und starte `./install.sh`. Das Programm landet in `~/.local/bin`, dazu ein Eintrag im Anwendungsmenü. J-TerminaL startet dann im Hintergrund und ab jetzt mit der Anmeldung (`~/.config/autostart`). Die Datenbank liegt unter `~/.local/share/de.journal.local`. Entfernen mit `./install.sh --remove`, dein Journal bleibt erhalten. Benötigt werden die üblichen Desktop-Bibliotheken (`libxkbcommon-x11`, X11, fontconfig, OpenSSL 3); `install.sh` nennt fehlende.

- **Kürzel:** `Strg+Alt+Leertaste` funktioniert unter X11. Wayland erlaubt Programmen keine globalen Kürzel. Lege dort in den Systemeinstellungen ein eigenes Tastenkürzel auf `~/.local/bin/j-terminal`. Ein zweiter Start zeigt das laufende Fenster.
- **Erinnerungen** kommen als Systembenachrichtigung mit „Erledigt“ und „10 Min. später“. Ein Klick öffnet den Tag.
- **Google Drive:** Die Anmeldung wird verschlüsselt gespeichert. Der Schlüssel dazu liegt im Schlüsselbund des Desktops (Secret Service, also GNOME Keyring oder KWallet).
- **Updates:** Bei einer neuen Version lädt „Update“ das passende Paket im Browser. Danach `./install.sh` erneut ausführen.

## Installation unter macOS

Lade `J-TerminaL-<Version>-macos-arm64.zip` (Apple Silicon) oder `…-macos-x64.zip` (Intel) und ziehe `J-TerminaL.app` in „Programme“. Die App ist nicht notarisiert. Beim ersten Start daher per Rechtsklick → „Öffnen“, oder unter Systemeinstellungen → Datenschutz & Sicherheit → „Trotzdem öffnen“.

J-TerminaL hat kein Dock-Symbol und startet ab dann mit der Anmeldung (`~/Library/LaunchAgents`). Die Datenbank liegt unter `~/Library/Application Support/de.journal.local`.

- **Tastenkürzel:** `Strg` in den Kürzeln ist auf dem Mac die Befehlstaste. Das globale Kürzel ist `Ctrl+Alt+Leertaste`.
- **Erinnerungen** erscheinen in der Mitteilungszentrale.
- **Google Drive:** Der Schlüssel für die Anmeldung liegt im Schlüsselbund.

## Entwicklung

Technik: **Rust**, **Slint** und **SQLite** über `journal-core` aus der Journal-App (Branch `Windows`).

Für den AVIF-Decoder benötigt der Build auf x86 und x64 NASM ab 2.14 im `PATH`. Unter Linux braucht der Build zusätzlich `pkg-config`, `libssl-dev`, `libfontconfig1-dev`, `libwayland-dev` und `libxkbcommon-dev`.

```
cd j-terminal
cargo test
cargo run -- --data <Test-Ordner>   # nie gegen die echten Journal-Daten
```

`journal-core` wird beim Entwickeln aus `../Journal-App/crates/journal-core` eingebunden (Branch `Windows` als Nachbarordner).

Die eigene Release-Version steht in `j-terminal/Cargo.toml`. Ein Tag `j-terminal-v<VERSION>` auf einem Commit dieses Branches startet den Release:

- **Windows:** Installer und portable EXE. Installation, Erststart und Deinstallation werden auf einem Windows-Runner geprüft.
- **Linux:** ein `tar.gz`, gebaut unter Ubuntu 22.04, getestet und einmal unter Xvfb gestartet.
- **macOS:** je eine ad hoc signierte `.app` für arm64 und x64. Auf arm64 laufen Tests und ein Erststart.

Am Ende werden alle Dateien veröffentlicht. Der Workflow baut den Datenkern aus dem in `RELEASE_CORE` festgelegten Commit des Git-Branches `Windows` und nennt den Commit im Release. Ein manueller Test-Build kann einen anderen Kern-Commit verwenden.

<a href="https://slint.dev"><img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png" alt="Made with Slint" height="60"></a>

Die Oberfläche ist mit [Slint](https://slint.dev) gebaut, unter der [Slint Royalty-free License 2.0](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md).

Dieser Branch enthält nur J-TerminaL. Die Journal-App liegt im Branch `Windows` und wird nie hierher gemergt, und umgekehrt auch nicht.
