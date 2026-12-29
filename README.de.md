<!-- README.md 3944a31a50fd -->

<img src="assets/logo.svg" width="96" alt="">

# Organics EXR Compressor

[English](README.md) | Deutsch | [Español](README.es.md)

Schreibt OpenEXR-Sequenzen mit verlustfreier Kompression neu und prüft jede Datei Bit für Bit, bevor es etwas ersetzt.

![Das Fenster mit einer Liste von Sequenzen, den Optionen und dem Protokoll](docs/screenshot.png)

Es ist für Renderings gedacht, die ohne Kompression geschrieben wurden. Es gibt ein Fenster und eine Kommandozeile, beide machen dieselbe Arbeit. Nur `--force` und `--sequential` fehlen im Fenster.

| Das macht es | Das macht es nicht |
|---|---|
| Mit `rle`, `zips`, `zip` oder `piz` komprimieren oder mit `none` die Kompression entfernen | Verlustbehaftete Methoden wie `dwaa` oder `b44` schreiben |
| Alle Parts, Layer, Kanalnamen, Cryptomatte-Manifeste und anderen Attribute behalten | Bittiefe, Auflösung oder Farbe ändern |
| Die Bittiefe jedes Kanals behalten: half, float oder uint | Deep EXR oder Kanäle mit Subsampling komprimieren |
| In einen neuen Ordner schreiben oder die Originale ersetzen | Ein Backup anlegen |
| Alles andere im Ordner unverändert kopieren | Symlinks folgen |

Keine Telemetrie und keine eigenen Netzwerkzugriffe. Deine Dateien können auf einem Netzlaufwerk liegen.

## Lies das zuerst

- **Behalte ein Backup, vor allem bevor du Originale ersetzt.** Das ist Version 0.1.0. Die Prüfung findet viele Fehler, aber auch sie ist Software.
- **Ein Ausgabeordner ist der sicherere Weg.** Die Quelle wird dann nur gelesen. Vergleiche ein paar Frames in deinem Compositing-Programm, bevor du etwas löschst.
- **Ersetzen lässt sich nicht rückgängig machen.** Jedes Original wird direkt nach seiner eigenen Prüfung ersetzt. Brichst du mittendrin ab, ist ein Teil der Sequenz komprimiert und der Rest nicht. Für Programme, die EXR lesen, ist das kein Problem, aber gut zu wissen.
- **Lass es nicht über Frames laufen, die noch gerendert werden.** Eine Datei, die sich während der Arbeit ändert, bleibt unangetastet und wird gemeldet. Zwischen dem letzten Blick und dem Ersetzen bleibt eine winzige Lücke.
- **Ersetzen braucht freien Platz** für so viele Dateien, wie gleichzeitig verarbeitet werden, denn jede neue Datei wird zuerst neben das Original geschrieben.

## Installieren

Es gibt zwei Wege: einen fertigen Download für macOS und Windows oder den eigenen Bau aus dem Quellcode. Beide ergeben dasselbe Programm.

### Herunterladen

1. Öffne die [neueste Version](https://github.com/organicspline/organics-exr-compressor/releases/latest) und lade die Datei für dein System: `macos.zip` für macOS 11 oder neuer, auf Apple Silicon und Intel, oder `windows-x64.zip` für Windows mit 64 Bit.
2. Entpack sie vollständig. Im Ordner liegen das Programm und die Lizenztexte. Auf dem Mac verschiebst du die App in "Programme".
3. Starte es. Beim ersten Start kommt eine Warnung, weil das Programm nicht mit einem bezahlten Zertifikat von Apple oder Microsoft signiert ist.

**macOS:** Schließ die Warnung. Öffne die Systemeinstellungen, "Datenschutz & Sicherheit", scroll nach unten zu "Sicherheit" und wähle "Dennoch öffnen". Den Knopf gibt es etwa eine Stunde lang nach dem ersten Versuch. [Beschreibung von Apple](https://support.apple.com/de-de/guide/mac-help/mh40616/mac)

**Windows:** Wähle im Fenster "Der Computer wurde durch Windows geschützt" erst "Weitere Informationen" und dann "Trotzdem ausführen". Ein Firmenrechner oder Smart App Control in Windows 11 kann unsignierte Programme ganz sperren. Schalte diesen Schutz nicht für dieses Werkzeug ab.

**Prüf die Datei.** Die Warnung hat recht: Weder Apple noch Microsoft haben dieses Programm geprüft. Prüfen kannst du, ob GitHub die Datei aus dem öffentlichen Quellcode gebaut hat. Dafür brauchst du die [GitHub CLI](https://cli.github.com), angemeldet mit irgendeinem Konto:

```text
gh attestation verify organics-exr-compressor-0.1.0-macos.zip --repo organicspline/organics-exr-compressor
```

Der Befehl muss ohne Fehler enden. Nimm das Programm nur von dieser Seite. Willst du keiner fertigen Datei vertrauen, bau es selbst.

### Selbst bauen

Das geht auch unter Linux. Du brauchst [Rust](https://rustup.rs) 1.95 oder neuer:

```text
git clone https://github.com/organicspline/organics-exr-compressor
cd organics-exr-compressor
cargo build --release
```

Der Bau belegt etwa 700 MB im Ordner `target`. Den kannst du danach löschen, wenn du das Programm woanders ablegst.

Das Programm ist dann `target/release/organics-exr-compressor`, unter Windows mit `.exe`. Es ist eine einzelne Datei, die du überall ablegen kannst. Unter Windows braucht Rust außerdem die C++ Build Tools von Visual Studio, `rustup` weist dich darauf hin. Unter Linux braucht der Ordnerdialog einen Desktop mit XDG-Portalen.

Mit einem Coding-Agenten wie Claude Code kannst du auch das Repository öffnen und ihn bitten, [`skills/setup/SKILL.md`](skills/setup/SKILL.md) zu folgen. Er baut das Programm mit dir und probiert es an Kopien von ein paar Frames aus.

Zum Entfernen löschst du die App oder die Datei. Es speichert keine Einstellungen.

## Benutzen

### Fenster

Starte das Programm ohne Argumente. Das Fenster startet auf Englisch. Das Menü rechts stellt es auf Deutsch oder Spanisch um, bis du es schließt. Das Protokoll eines fertigen Durchlaufs behält seine Sprache. Fehlertexte deines Systems und der EXR-Bibliothek bleiben, wie sie sind, und die Kommandozeile ist immer englisch.

1. Wähle den Quellordner. Die Sequenzen darin erscheinen in der Liste, mit fehlenden Frames und Dateien von ungewöhnlicher Größe. Bildgröße, Kanäle und Kompression stammen nur aus dem ersten Frame.
2. Wähle einen Ausgabeordner oder setz das Häkchen bei "Originale ersetzen (kein Ausgabeordner)".
3. Drück "Komprimieren" und bestätige.

Schließt du das Fenster während eines Durchlaufs, fragt es erst nach und macht dann die aktuellen Dateien fertig.

### Kommandozeile

Die Beispiele rufen das Programm mit seinem Namen auf. Das geht, wenn sein Ordner in deinem `PATH` steht. Sonst schreibst du den ganzen Pfad, etwa `target/release/organics-exr-compressor`. Im Mac-Download steckt das Programm in der App: `"/Applications/Organics EXR Compressor.app/Contents/MacOS/organics-exr-compressor"`.

```text
organics-exr-compressor renders --inspect
organics-exr-compressor renders -o renders_zip
organics-exr-compressor renders/beauty.0001.exr -o test
organics-exr-compressor renders --in-place
```

| Option | Bedeutung |
|---|---|
| `-o`, `--out FOLDER` | in diesen Ordner schreiben, mit denselben Unterordnern |
| `--in-place` | die Originale ersetzen. Startet sofort, ohne Rückfrage |
| `-z`, `--compression METHOD` | `none`, `rle`, `zips`, `zip` (Standard) oder `piz` |
| `-j`, `--jobs N` | Dateien gleichzeitig. Standardmäßig nach der Zahl der Kerne und der Größe der Dateien gewählt |
| `--sequential` | eine Datei nach der anderen, an der alle Kerne arbeiten |
| `--force` | auch Dateien neu schreiben, die die gewählte Methode schon nutzen |
| `--inspect` | zeigen, was in der Quelle liegt, und aufhören. Einzelheiten stammen aus dem ersten Frame jeder Sequenz |
| `--no-verify` | die Prüfung überspringen. Mit `--in-place` nicht möglich |
| `--no-recurse` | Unterordner ignorieren |
| `--no-extras` | Dateien, die keine EXR sind, nicht kopieren |

Exit-Codes: `0` fertig, `1` mindestens eine Datei oder ein Ordner ist fehlgeschlagen, oder ein Durchlauf hat Symlinks und Sonderdateien ausgelassen, `2` abgelehnt, bevor etwas geschrieben wurde.

Unter Windows ist das Programm eine Fensteranwendung. Eine Shell wartet nicht darauf und zeigt die Eingabeaufforderung zu früh. Nimm `start /wait` in cmd oder `Start-Process -Wait` in PowerShell, wenn du den Exit-Code brauchst.

### Geschwindigkeit und Netzlaufwerke

Wie lange ein Durchlauf dauert, hängt von drei Einstellungen ab.

**Methode.** Alle sind verlustfrei. Sie unterscheiden sich in Größe und Zeit.

| Methode | Wie sie arbeitet | Wofür |
|---|---|---|
| `zip` | zip, je 16 Zeilen zusammen | der Standard und die übliche Wahl für Renderings |
| `zips` | zip, jede Zeile einzeln | wenn dein Programm einzelne Zeilen liest. Die Dateien sind oft etwas größer als mit `zip` |
| `piz` | Wavelet | oft gut für körnige Bilder |
| `rle` | Lauflängenkodierung | sehr schnell, spart aber wenig |
| `none` | keine Kompression | wenn ein Programm komprimierte Dateien nicht lesen kann |

**Dateien gleichzeitig.** "automatisch" nimmt die Zahl der Kerne minus zwei, höchstens 16. Bei Dateien über 300 MB sind es höchstens 4, über 800 MB höchstens 2, weil jede davon doppelt im Arbeitsspeicher liegt. Willst du die Zahl selbst wählen, nimm das Häkchen bei "automatisch" weg und trag sie ein, oder nutze auf der Kommandozeile `-j`.

**Eine Datei mit allen Kernen.** `--sequential` nimmt eine Datei nach der anderen und lässt alle Kerne daran arbeiten. Das braucht am wenigsten Arbeitsspeicher und passt für einzelne, sehr große Dateien. Das gibt es nur auf der Kommandozeile.

**Auf einem Netzlaufwerk** bestimmt meist die Verbindung das Tempo, nicht der Prozessor. Das ganze Original wandert auf deinen Rechner, die kleinere neue Datei wandert zurück, und für die Prüfung wird sie noch einmal gelesen. "automatisch" weiß nicht, wie schnell deine Verbindung ist. Ist ein Durchlauf langsam oder bremst er andere im Netz aus, probier weniger Dateien gleichzeitig, etwa 2 oder 4. Hat der Prozessor wenig zu tun und ist die Verbindung schnell, probier mehr. Unter Windows zeigt das Fenster neben der Zahl "Netzlaufwerk" an, wenn der Quellordner auf einem liegt. Unter macOS und Linux erscheint das nicht, der Rat gilt dort genauso.

Ohne die Prüfung entfällt das zweite Lesen. Das geht nur mit einem Ausgabeordner, und es ist die falsche Stelle zum Zeitsparen, wenn du die Originale danach löschen willst.

### Beispiel

Das erzeugt zwei Test-Frames und komprimiert sie. Du brauchst dafür den Quellcode und etwa 300 MB Platz:

```text
cargo run --release --example make_test_frames -- frames 2
cargo run --release --bin organics-exr-compressor -- frames -o frames_zip
```

Das Ende der Ausgabe, die Zeiten hängen von deinem Rechner ab:

```text
done: 2 compressed, 0 unchanged, 0 failed
time: 0.8 s   throughput: 310.7 MB/s   (2 files)
before: 245.2 MB   after: 42.4 MB   saved: 202.8 MB (82.7%)
```

Die Test-Frames sind leicht zu komprimieren. [Was das über echte Renderings sagt](#messwerte)

### Was im Ausgabeordner landet

Der Ausgabeordner soll die Quelle ersetzen können. Dateien, die die gewählte Methode schon nutzen, Deep EXR, kaputte EXR und alle anderen Formate werden unverändert kopiert. Dateien mit demselben Namen im Ausgabeordner werden überschrieben, und die Zusammenfassung sagt, wie viele es waren. Was sich nicht lesen ließ und welche Symlinks ausgelassen wurden, wird aufgelistet, und die Zusammenfassung nennt die Ausgabe dann unvollständig.

Das Programm startet nicht, wenn der Ausgabeordner die Quelle ist, in ihr liegt oder sie enthält. Mit `--no-recurse` und bei einer einzelnen Datei wird nur der Quellordner selbst abgelehnt. Das erkennt es auch bei Symlinks, anderen Schreibweisen und relativen Pfaden.

## Wie die Prüfung funktioniert

1. Die neue Datei bekommt einen eindeutigen temporären Namen neben ihrem Ziel und wird mit `fsync` auf die Platte gespeichert.
2. Sie wird noch einmal gelesen und mit dem Original verglichen: Parts, Größen, Kanalnamen, Bittiefen, Attribute und alle Pixel. Pixel werden als Bits verglichen, nicht als Zahlen. Das ist wichtig bei NaN, das nie gleich sich selbst ist, und bei -0,0, das gleich 0,0 ist.
3. Die Attribute im Header werden ein zweites Mal als rohe Bytes verglichen, ohne die EXR-Bibliothek.
4. Das Programm schaut nach, ob sich die Quelle inzwischen geändert hat.
5. Erst dann bekommt die neue Datei ihren endgültigen Namen.

Schlägt ein Schritt fehl, wird die neue Datei gelöscht, das Original bleibt, und die Datei wird als Fehler gemeldet. Dateien, die nur kopiert werden, werden Byte für Byte verglichen.

**Was die Prüfung nicht sehen kann:** Schreiben und Lesen nutzen dieselbe Bibliothek, [exr](https://github.com/johannesvollmer/exrs). Ein Fehler, den sie bei den Pixeln in beide Richtungen gleich macht, bliebe unbemerkt. [`tests/crosscheck.py`](tests/crosscheck.py) vergleicht zwei Ordner stattdessen mit der offiziellen OpenEXR-Bibliothek. Außerdem wird die neue Datei meist aus dem Arbeitsspeicher des Systems gelesen und nicht von der Platte selbst.

## Grenzen

- **Deep EXR und Kanäle mit Subsampling** kann die Bibliothek nicht lesen. Solche Dateien werden kopiert oder in Ruhe gelassen.
- **Multipart-Dateien, deren Parts nicht übereinstimmen** bei Display Window, Pixel-Seitenverhältnis, Timecode oder Chromaticities, werden nicht neu geschrieben. Die Bibliothek speichert diese Werte nur einmal pro Datei und würde die anderen verlieren.
- **Verlustbehaftete Quellen** wie `dwaa` lassen sich ohne Verlust neu schreiben. Die Dateien werden meist größer, und die Pixel sind die, die diese Bibliothek dekodiert. Ein anderer Decoder kann leicht andere Werte liefern.
- **Beim Ersetzen** bleiben Zugriffsrechte und Änderungszeit erhalten, wo das System es erlaubt. Zugriffskontrolllisten (ACLs), erweiterte Attribute wie Finder-Tags und unter Windows der Besitzer bleiben nicht erhalten.
- **Hardlinks:** Die anderen Namen einer ersetzten Datei zeigen weiter auf die alte, unkomprimierte Fassung. Platz wird dann nicht gespart.
- **Symlinks** in der Quelle werden weder verfolgt noch kopiert. Der Quellordner selbst darf ein Symlink sein.
- **Nach Strg+C, einem Absturz oder Stromausfall** können Dateien mit der Endung `.exr-compressor.tmp` zurückbleiben, neben den Originalen oder im Ausgabeordner. Starte denselben Befehl noch einmal, um die Arbeit abzuschließen. In der Quelle werden sie erkannt und nicht kopiert. Du kannst sie löschen, wenn kein Durchlauf aktiv ist.
- **Netzlaufwerke:** Die automatischen Tests laufen auch auf einer SMB-Freigabe, unter Windows und unter Linux. Beide Enden sind dort derselbe Rechner, deshalb sagt das nichts über die Geschwindigkeit oder eine abreißende Verbindung. Andere Systeme wie NFS und ein Mac mit Netzlaufwerk sind nicht getestet.
- **Nicht getestet:** echte Deep-Dateien. Die automatischen Tests laufen unter Windows, Linux und macOS, unter Windows ohne die Fälle für Symlinks und nicht lesbare Dateien. Das Fenster wurde unter macOS und Windows ausprobiert, nicht unter Linux.
- **Übersetzungen:** Ein KI-Modell hat die deutsche und die spanische README und die Texte des Fensters in diesen Sprachen geschrieben. Noch kein Muttersprachler hat sie geprüft. Bei Abweichungen gilt der englische Text.

## Messwerte

12 synthetische Frames, 1920x1080, 22 Kanäle (13 half, 9 float), zusammen 1,4 GB, auf einem Laptop mit Apple-Chip. Median aus drei Durchläufen, 8 Dateien gleichzeitig. Der Laptop hatte nebenbei noch anderes zu tun, und die Quelldateien lagen schon im Arbeitsspeicher.

| Methode | Größe danach | Zeit mit Prüfung | Zeit ohne |
|---|---|---|---|
| `rle` | 1,1 GB, 77 % | 0,9 s | 0,7 s |
| `zips` | 261 MB, 18 % | 1,7 s | 1,5 s |
| `zip` | 255 MB, 17 % | 2,2 s | 1,7 s |
| `piz` | 794 MB, 54 % | 4,3 s | 2,4 s |

**Diese Zahlen sagen nichts über echte Renderings voraus.** Die Frames sind weiche Verläufe mit etwas Rauschen. Wie viel du sparst, hängt von deinen Bildern ab, und auf einem Netzlaufwerk entscheidet die Verbindung über die Zeit. Probier es mit ein paar eigenen Frames aus.

Zum Wiederholen: `cargo run --release --example make_test_frames -- frames`

## Verwandte Werkzeuge

- [`oiiotool`](https://openimageio.readthedocs.io) aus OpenImageIO wandelt zwischen vielen Formaten um und kann mit `--compression` die Kompression festlegen. Es kann auch Farbe, Skalieren und vieles mehr.
- [`exrmetrics`](https://openexr.com) aus OpenEXR misst Kompressionsmethoden, und mit `--convert -z zip` schreibt es eine Datei neu.
- [`exrheader` und `exrcheck`](https://openexr.com) aus OpenEXR geben die Attribute einer Datei aus und prüfen, ob sie gültig ist.

Diese arbeiten mit den Dateien, die du angibst. Dieses Werkzeug ergänzt den Umgang mit ganzen Ordnern, den Vergleich und das sichere Ersetzen.

## Mitmachen

Am nützlichsten sind Dateien, die abgelehnt oder als falsch gemeldet werden, obwohl sie in Ordnung sind. Bitte häng nur Dateien an, die du weitergeben darfst. Das ist ein kostenloses Nebenprojekt ohne Zusage für Support. Bei Sicherheitsproblemen lies [SECURITY.md](SECURITY.md).

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der Pakete und Schriften im Programm stehen in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Nicht mit dem OpenEXR-Projekt oder der Academy Software Foundation verbunden.
