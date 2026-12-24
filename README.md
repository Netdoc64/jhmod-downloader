# jhmod-downloader

Ein JHMOD-Modul für Jihad: Es holt ein öffentliches Video oder nur seinen Ton auf diesen Rechner. Das klappt mit
YouTube, Twitch, Vimeo und vielen anderen Seiten. Du kannst eine Adresse prüfen, ein Video holen, den Fortschritt sehen und
einen Download abbrechen. Eine KI und andere Module können dasselbe über die Angebote `downloader_*` tun.

## Was es kann

| Angebot | Wirkung | Werkzeug des Hosts |
|---|---|---|
| `downloader_bereit` | sagt, ob yt-dlp und ffmpeg da sind | `holen_bereit` |
| `downloader_pruefen` | Titel, Kanal, Länge, höchste Qualität, ohne zu holen | `holen_pruefen` |
| `downloader_metadaten` | dazu Kapitel und Meistgesehen-Kurve (leer mit Hinweis, wenn sie fehlen), ohne zu holen | `holen_pruefen` |
| `downloader_quelle_liste` | Kanal oder Playlist flach auflisten: Kennung, Titel, Länge, Datum (oft nur ungefähr), Aufrufe, Adresse | `holen_liste_quelle` |
| `downloader_holen` | Video oder Ton holen, im Hintergrund | `holen_starten` |
| `downloader_lauf` | Stand eines Auftrags; fertig mit Dateiname, Größe, SHA-256 | `holen_lauf_stand` |
| `downloader_abbrechen` | Download abbrechen, halb Geladenes löschen | `holen_abbrechen` |
| `downloader_liste` | die letzten Aufträge | `holen_liste` |

Die Form jedes Angebots steht in [`schnittstellen/downloader-1.json`](schnittstellen/downloader-1.json).

Die Ansicht: Nennt der Host Ansicht 11 (Baukasten), zeichnet [`src/oberflaeche.rs`](src/oberflaeche.rs) einen Kopf
mit der Bereitschaft und „Neu laden“, die Aufträge als Tabelle mit Stand, Größe und „Abbrechen“ je laufendem Auftrag,
einen Fortschrittsbalken je offenem Auftrag, einen Leerzustand mit dem nächsten Schritt und Meldungen als Toast.
Ältere Hosts bekommen die bisherige Ansicht mit Kacheln.

## Was es nicht kann

- Private, kostenpflichtige und kopiergeschützte Inhalte holen. Cookies und Anmeldungen nimmt es nicht an.
- Listen und Livestreams holen.
- Adressen ohne https, mit IP-Adresse, lokalem Namen oder Zugangsdaten. Das prüft der Host, nicht nur das Modul.
- Einen Pfad nennen. Die Datei liegt im Ordner des Downloaders auf dem Rechner (`%USERPROFILE%\fp-jihad\downloader\ablage`).

Hol nur, was du verwenden darfst.

## Was ein Mensch tut

1. Das Modul in Jihad installieren und freigeben.
2. yt-dlp unter „Was fehlt“ laden. Dort steht ein Knopf dafür, sobald das Modul installiert ist.
3. Für die beste Qualität auch ffmpeg laden. Ohne ffmpeg gibt es Videos nur in Formaten, die Bild und Ton schon zusammen
   haben (bei YouTube oft bis 720p).

## Bauen und prüfen

```powershell
cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test
```

```powershell
cargo build --release --target wasm32-unknown-unknown
```

Ergebnis: `target/wasm32-unknown-unknown/release/jhmod_downloader.wasm`. Die Tests laufen gegen einen nachgebauten Host
(`src/tests.rs`) und brauchen weder Netz noch yt-dlp.

## Lizenz

MIT oder Apache-2.0, nach Wahl.
