# Eintragen und Nachsehen

Links oben die **Suchleiste**, darunter (wenn offen) das **Eintragsformular**; rechts der **Kalender**, der zugleich die Vorschau ist: Was im Formular steht, erscheint dort sofort, ohne dass man etwas bestätigen muss. Deutsch und Englisch funktionieren unabhängig von der Oberflächensprache.

```
 Journal durchsuchen · / für Befehle
 ─────────────────────────────────────────────
  ▢ Kalender  [▢ Ereignis]  ☑ Aufgabe  ▤ Notiz        Alt+1–4
 T  Titel         Zahnarzt▏
 ◷  Wann          Do 19.11.2026 · morgen   14:30 – 15:45
 ⟳  Wiederholung  Wöchentlich am Mo, Do
 ⌂  Tag           ● Gesundheit
 …  Mehr          ··· Mehr: Beschreibung, Wichtig, Erinnerung, Symbol
```

## Die Grundregel

- **Tab** geht immer ins nächste Feld, **Shift+Tab** ins vorige. **↑/↓** wechseln die Zeile.
- **Enter** öffnet die **Optionen** des Felds: beim Datum den Kalender, bei Start und Ende die Uhr, bei Wiederholung, Tag, Erinnerung und Symbol ihre Auswahl unter der Zeile. In den Optionen bewegen **alle Pfeile**. **Enter** übernimmt und geht ins nächste Feld, **Esc** bricht ab und bleibt im Feld (der Wert von vorher kommt zurück).
- Felder ohne Optionen (Titel, Beschreibung, Typ, Wichtig): Enter geht ins nächste Feld. „Mehr“: Enter klappt auf und geht hinein.
- Tippen geht in jedem Textfeld direkt, ohne Optionen.
- **Shift+Enter** erstellt den Eintrag und lässt das Formular offen, **Strg+Enter** erstellt und schließt, auch aus den Optionen heraus. **Enter allein erstellt nie.**

## Der kurze Weg

1. `/Entry` in der Suchleiste (oder im Kalender rechts klicken bzw. ziehen) öffnet das Formular, der Cursor steht im Titel.
2. Titel schreiben, mit Tab durch die Felder, Strg+Enter.

## Die vier Typen

Wie in der App: **Kalender** (Termin nur im Kalender), **Ereignis** (Termin, auch im Journal), **Aufgabe**, **Notiz**. Alt+1 bis Alt+4 aus jedem Feld, ←/→ in der Typ-Zeile, oder ein Klick. Ohne Wahl ist ein geschriebener Eintrag eine Aufgabe; mit Uhrzeit ohne Typwort oder im Kalender angelegt ein Kalendereintrag.

## Schnell in einem Zug

Im Titel dürfen Datum, Uhrzeit, Typ, Tag und Wiederholung mitgeschrieben werden: `Zahnarzt Do 14 \Gesundheit`, `task "Bericht schreiben" morgen`, `Sport jeden Mo bis 7.12.`. Beim Verlassen des Titels wandern die erkannten Wörter in ihre Felder. Anführungszeichen schützen Wörter (`"Montag um 14 besprechen"`).

## Wann: Datum │ Start – Ende

- **Datum tippen:** `morgen`, `Mi`, `19.11.`. Ein **Bereich** (`23.11.–27.11.`, `Mo–Fr`, `von Mo bis Fr`) ist **immer ein Eintrag über alle Tage** (mehrtägig); Wiederholungen gehören in die Wiederholung. **Mit Komma** getrennte Tage (`19.11., 26.11.`) sind **einzelne Einträge**. Leer heißt heute.
- **Start:** `14`, `1430`, `14:30`, `2pm`, auch die Spanne `14-15:30`. Leer heißt ganztägig.
- **Ende:** `15:30` oder eine Länge `+45`, `+1,5h`. **Leer heißt Zeitpunkt.** Liegt das Ende an einem späteren Tag, steht „(+1 Tag)“ dabei.

### Datum im Kalender wählen (Enter auf dem Datum, oder F6)

Der Kalender rechts bekommt die Tastatur (blauer Rahmen, Cursor). Was gewählt ist, steht sofort im Formular.

| Taste | Ganze Tage (Seitenspalte) | Stunden (24-h-Spalte) |
|---|---|---|
| Tab | zu den Stunden | zu den ganzen Tagen |
| ↑ / ↓ | Tag davor / danach | Tag davor / danach (Uhrzeit bleibt) |
| ← / → | Woche zurück / vor | Stunde früher / später (Strg: Viertelstunde) |
| Shift + Pfeile | Bereich ab da, wo Shift gedrückt wurde: **mehrtägiger Eintrag** | Zeitraum ab da, wo Shift gedrückt wurde, **auch über mehrere Tage**, so wie er im Kalender steht |
| PgUp / PgDn · Pos1/H | Monat · heute | Monat · heute |
| Enter | übernehmen: ohne Bereich **der Tag** | übernehmen: ohne Bereich **der Zeitpunkt** |
| Esc | erst den Bereich weg, dann zurück zum Datum ohne Änderung | ebenso |

Nach Enter geht es links ins nächste Feld.

### Uhrzeit visuell (Enter auf Start oder Ende)

Große Stunden : Minuten. **←/→** wählt Stunden oder Minuten, **↑/↓** ändert um 1, mit **Strg** die Stunden um 4 und die Minuten um 15. Ziffern tippen die Zeit (`1430`). Entf leert (beim Ende: Zeitpunkt). Beim Ende steht die Dauer dabei. Wird der Start verschoben, wandert das Ende mit.

## Die Wiederholung (Enter auf Wiederholung)

```
 ⟳ Rhythmus   [D] [M-F] [W] [2W] [M] [Y]
 ▦ Einheit    [Tag] [Woche] [Monat] [Jahr]
 #  Alle      [1] Woche
 ▦ Am         (Mo) (Di) (Mi) (Do) (Fr) (Sa) (So)
 ▦ Ab         [Do 19.11.2026]
 ⚑ Bis        [nie] [10] mal [19.12.2026]
 ‖ Pause      (aus)
 ▦ Nur in     (Jan) … (Jun)
              (Jul) … (Dez)
```

- **↑/↓** gehen zwischen den Zeilen, **←/→** innerhalb einer Zeile.
- In Zeilen mit **einer Wahl aus mehreren** (Rhythmus, Einheit, Muster, Bis) wird gewählt, worauf man sich bewegt.
- Wochentage, Monate und die Pause schaltet die **Leertaste** (Wochentage auch **1–7**).
- **Zahlen** (Abstand, Anzahl, Pause) werden getippt, **Shift+↑/↓** zählt.
- **Ab** und **Bis-Datum** öffnen den Monatskalender per **Leertaste** oder Klick. Im Popup bewegen die Pfeile um einen Tag oder eine Woche, **Bild↑/↓** wechselt den Monat, **Pos1** springt zu heute. **Enter** oder ein Klick auf einen Tag übernimmt das Datum, **Esc** kehrt zur Wiederholung zurück.
- Außerhalb des Popups ändern **Shift+←/→** das Datum um einen Tag und **Shift+↑/↓** um eine Woche.
- **1–6** wählen einen Rhythmus. **Backspace** oder **Entf** auf „Rhythmus“ schaltet die Wiederholung aus.
- Pause und „Nur in“ erscheinen nur, wo sie zur Einheit passen.
- Jede Änderung erscheint sofort im Kalender.
- **Enter** übernimmt und geht weiter, **Esc** stellt die Regel von vorher wieder her.
- Man kann die Wiederholung auch weiterhin ins Feld schreiben (`alle 2 Wochen am Mo, Do bis 4.12.`).

## Tag, Erinnerung, Symbol (Enter öffnet die Auswahl)

- **Tag:** Liste aller Tags mit ihren Farben; ↑/↓ wählen, Tippen filtert, Klick wählt. Im Formular steht der Tag mit Farbpunkt.
- **Erinnerung:** Raster mit Vorlagen (Keine, Zur Uhrzeit, 5/10/15/30 Min., 1/2 Std., 1/2 Tage, 1 Woche), Pfeile in alle Richtungen. **Eigene Werte werden getippt:** `45`, `2 h`, `1h30`, `3 Tage`, höchstens 30 Tage.
- **Symbol:** Raster mit dem Lucide-Satz der App, Pfeile in alle Richtungen, Tippen sucht nach Namen (`bell`, `grad cap`), der Name des gewählten steht darunter.
- **Mehr** (Beschreibung, Wichtig, Erinnerung, Symbol) klappt mit Enter auf und bleibt offen, sobald eines davon gefüllt ist.

Ein Fehler steht rot direkt am betroffenen Feld, darunter in einer Zeile erklärt. Ein fehlender Titel wird erst nach dem Versuch zu erstellen genannt.

## Mit der Maus

Alles im Formular geht auch mit der Maus, ohne zusätzliche Knöpfe:
- Ein Klick auf ein Feld gibt ihm die Tastatur. **Tag, Symbol, Erinnerung** und **Planen** öffnen ihre Auswahl sofort, **Datum, Start, Ende** und **Wiederholung** mit einem zweiten Klick (beim ersten kann man dort tippen). Ein Klick auf das Feld mit offener Auswahl schließt sie, das Gewählte bleibt.
- **Uhr:** Ein Klick auf Stunden oder Minuten wählt den Teil, das Mausrad darüber dreht ihn.
- **Datum:** Bei offener Datumsauswahl übernimmt ein Klick in den Kalender den Tag, in den 24 Stunden auch die Uhrzeit.
- Typ, Stern (Wichtig), Auswahllisten, Wiederholungssatz, Suchtreffer und Strg+K-Aktionen lassen sich anklicken.

## Weitere Tasten

| Taste | Wirkung |
|---|---|
| Alt+1 … 4 | Typ Kalender / Ereignis / Aufgabe / Notiz |
| Strg+Z / Strg+Y | letzten Eintrag zurücknehmen / wiederherstellen |
| Strg+Q | J-TerminaL beenden |
| Esc (ohne Optionen) | Feld zurücksetzen; dann Formular schließen (Entwurf verworfen); in der Suchleiste leeren, dann Fenster verstecken |

**F1** (Standard) oder „Einstellungen“ im Menü unten links öffnet das Einstellungsfenster. Das Menü ist in Tagesansicht, Eintragsformular und Notizblock verfügbar. Tippen durchsucht die Optionen und Kürzel aller Seiten. Jeder Treffer nennt seine Seite und Gruppe, etwa „Allgemein · Darstellung“. **Strg+F** markiert den Suchtext. Die Pfeile in der Titelleiste und **Alt+←/→** blättern durch die besuchten Kategorien. Per Doppelklick auf die Titelleiste wechselst du zwischen normaler und maximierter Fenstergröße.

**Tab** wechselt zwischen Suche, Kategorien und Optionen. Bei einer Suche wechselt Tab direkt zu den Treffern. **↑/↓** wählt eine Kategorie oder Zeile, **Pos1/Ende** in den Kategorien die erste oder letzte Seite, in den Optionen die erste oder letzte Zeile. **Bild↑/Bild↓** blättert. Wenige kurze Werte stehen wie in der Journal-App als Segmente nebeneinander, die Designs als Karten mit Vorschau. **←/→** wählt dort den vorigen oder nächsten Wert, ohne etwas zu öffnen, und springt am Ende wieder an den Anfang. **Enter** schaltet eine Option um, nimmt den nächsten Wert, öffnet eine längere Auswahlliste, öffnet ein Eingabefeld oder startet die Kürzelaufnahme. In einer Auswahlliste wählst du mit den Pfeilen und bestätigst mit Enter. Mit der Maus klickst du direkt auf ein Segment, eine Karte oder bei einer Zahl auf ‹ und ›. Eine Zahl mit Einheit steht in einer Zeile, etwa „Zurück zur Startansicht nach“: ←/→ ändert um 1 (mit Umschalt um 10), Ziffern tippen den Wert, Enter wechselt zwischen Sekunden und Minuten. **Entf** stellt die gewählte Option oder das Kürzel auf den Standard zurück, bei einer Zahl samt Einheit; geänderte Zeilen zeigen dafür den Rücksetzpfeil. **Esc** verwirft eine offene Auswahl oder Aufnahme. Sonst schließt Esc die Einstellungen und bringt die vorherige Eingabe zurück.

**Allgemein** hat vier Gruppen. Unter **Design** wählst du das Aussehen aus vier Karten, bei Nebula darunter die Primärfarbe mit Farbfeld, und in jedem Aussehen, ob die nächsten Termine als Tickets über dem Kalender stehen (ohne sie ist die Kopfzeile flacher). **Fenster** enthält die Fensterposition. **Darstellung** enthält Sprache, Ausrichtung, Tagesansicht, Blätteranimation und Tastenhinweise. Unter **Öffnen** stehen Startansicht, Rückkehr zu heute und das Verhalten beim erneuten Öffnen („Zur Startansicht“ oder „Weitermachen“, dann mit der Zeit samt Einheit). **Funktionen** zeigt wie die App zuerst „Kalender – Immer an“ und die Notizen, dann je Ansicht einen Schalter und ihre Bereiche als Häkchen. Was gerade nicht ausgeschaltet werden kann (die letzte Ansicht, der letzte Bereich), ist abgeblendet und sagt warum. **Arbeitsfläche** fasst drei Gruppen zusammen: **Eintragsformular** steuert die Erkennung von Angaben im Titel, **Kalender** Wochenangaben, Wochenenden und die aktuelle Zeitmarke, **Notizblock** die Lese- oder Bearbeitungsansicht. J-TerminaL speichert die Auswahl lokal. Unter **Tastatur** kannst du auch das globale Kürzel zum Ein- und Ausblenden ändern. Eine Kombination kann in verschiedenen Bereichen unterschiedliche Aktionen auslösen. Grundtasten für Navigation und Texteingabe bleiben fest belegt.

## Die Suchleiste (links oben)

**Eintragsvorschau:** Halte den Mauszeiger kurz über einen Suchtreffer, eine Eintragszeile in der Tagesansicht oder einen Kalendereintrag. Die Vorschau zeigt Titel und Beschreibung. Wähle mit der Tastatur einen Treffer oder eine Tageszeile und drücke **F3**. Im Kalender wechselst du mit **F6** zur Tastatursteuerung, wählst einen Tag und blätterst mit **F3** durch seine sichtbaren Einträge. **Esc** schließt die Vorschau. Die Karte passt ihre Breite dem Inhalt an. Ein Akzentpunkt mit Verbindungslinie markiert den Ursprung. Lange Inhalte lassen sich mit dem Mausrad und in der F3-Vorschau mit Bild↑/Bild↓ lesen. E-Mails zeigen formatierten Nachrichtentext aus HTML oder den mitgespeicherten Klartext.

Mit der voreingestellten Startansicht hat die **Suchleiste** beim Öffnen den Fokus. Darunter steht die **Tagesansicht**. Befehle beginnen mit `/` und erscheinen beim Tippen unter der Suchleiste. ↑/↓ wählt einen Befehl, Tab vervollständigt ihn und Enter führt ihn aus.

| Befehl | Wirkung |
|---|---|
| `/Entry` (auch `/Eintrag`) | öffnet das Eintragsformular unter der Leiste, Cursor im Titel |
| `/Tag` oder `/Day` | öffnet die Monatsauswahl für die Tagesansicht. Pfeile bewegen den Cursor, Bild↑/Bild↓ wechselt den Monat, Pos1 springt zu heute. Enter oder Klick wählt den Tag. Esc schließt die Auswahl. |
| `/Heute` oder `/Today` | zeigt den heutigen Tag |
| `/Rückgängig` oder `/Undo` | nimmt eine Änderung in der gemeinsamen Historie zurück |
| `/Wiederherstellen` oder `/Redo` | stellt eine rückgängig gemachte Änderung wieder her |
| `/Notizblock` oder `/Notepad` | öffnet den Notizblock für den angezeigten Tag |
| `/Bewertung` oder `/Rating` | fokussiert den Bewertungsregler des angezeigten Tages |
| `/Aktivitäten` oder `/Activities` | fokussiert die erste Aktivität des angezeigten Tages |

**Strg+F** fokussiert in der Tagesansicht die Journalsuche. Tippe Wörter aus Titel oder Beschreibung. **@** listet alle Typfilter auf, `\` alle Tags in der Gruppenreihenfolge der Journal-App. Mit **↑/↓** blätterst du, **Enter**, **Tab** oder ein Klick übernimmt den Filter. Die Treffer sind nach Einträgen, Kalender, Tagen, Pinnwand und Notizblock gruppiert. **Enter** oder ein Klick öffnet den gewählten Treffer. **Strg+Enter** speichert einen bearbeiteten Eintrag.

Über **Strg+K → Planen auf** kannst du Aufgaben und Ereignisse auf einen oder mehrere Tage planen. Beim Bearbeiten eines Suchtreffers ist das Feld direkt sichtbar. Pfeile bewegen den Cursor, Bild↑/Bild↓ wechselt den Monat. **Leertaste** oder ein Klick wählt einen Tag aus oder ab. Halte die **Leertaste** beim Navigieren mit den Pfeilen, um alle überquerten Tage genauso aus- oder abzuwählen wie den Starttag. Mit **Shift+Pfeilen** markierst du einen Bereich. **Leertaste** wählt den ganzen Bereich aus. Ist er schon vollständig ausgewählt, wählt sie ihn ab. Der Ausgangstag des Eintrags ist gesperrt. **Enter** übernimmt die Auswahl, **Esc** verwirft sie. Erst beim Speichern entstehen die verknüpften Kopien.

Esc leert die Leiste, ein weiteres Esc versteckt das Fenster. Im Formular nimmt Esc erst die Änderung der Zeile zurück, dann schließt es das Formular und die Suchleiste hat wieder die Tastatur. Wird im Kalender etwas markiert, öffnet sich das Formular von selbst.

## Die Tagesansicht (links, solange kein Formular offen ist)

Der Knopf neben der Suche wechselt zu Woche, Monat, Quartal und Jahr: Ein Klick geht zur nächsten Ansicht, das Mausrad vor und zurück. Unter der Maus erscheinen links daneben die anderen Ansichten zum direkten Anklicken. Er erscheint nur, wenn eine andere Ansicht auf dieser Seite etwas zu zeigen hat: bei den Einträgen eigene Einträge oder eine Notiz, bei den Werten eine Bewertung, Werte oder Aktivitäten. **Strg+Tab** geht immer durch alle eingeschalteten Ansichten.

Mit **F1 → Allgemein → Darstellung → Tagesansicht → Zwei Seiten** kannst du Einträge und Bewertungen trennen. **Bild↓** öffnet die Seite mit dem Verlauf und den Aktivitäten, **Bild↑** führt zurück. Du kannst auch links in der Fußzeile auf den Namen der anderen Seite klicken. Halte den Mauszeiger darüber, um das Datum zu sehen. Unter **F1 → Allgemein → Darstellung → Blätteranimation** kannst du die Animation abschalten.

Wähle mit den Pfeiltasten eine Bewertung aus und drücke **Enter** oder klicke oben auf ihren Namen. Alle Kurven verwenden dieselbe Zahlenachse. Du kannst jede Bewertung bis zur jeweiligen Obergrenze eintragen. Mit Pfeiltasten, einer Zahl oder einem Klick in den Graphen setzt du den Wert. Ein **X** zeigt die Bewertung für das ausgewählte Datum. **Umschalt+Tab** geht jeweils einen Tag zurück, bis zum ersten der sieben gezeigten Tage. **Tab** geht wieder vor. Mit der Maus wählt ein Klick auf einen Punkt dessen Wert und Tag, ein Klick auf ein Datum den Tag. Bist du noch nicht am Bearbeiten, wählt der erste Klick ins Diagramm nur den Tag, der nächste setzt den Wert. **Entf** entfernt den Wert. **Enter** oder **Esc** bringt dich zurück zur Auswahl. Wenn du eine frühere Bewertung bearbeitest, bleiben die Aktivitäten beim ursprünglich ausgewählten Tag.

Unter der Suchleiste steht der gewählte Tag, standardmäßig **heute**. Die Eintragskürzel gelten in der gesamten Tagesansicht. Du kannst etwa direkt aus der Suchleiste mit **Alt+A** eine Aufgabe, mit **Alt+E** ein Ereignis und mit **Alt+N** eine Notiz anlegen. Ein Eintragsformular oder Notizblock verwendet seine eigenen Kürzel.

```
 Mittwoch, 18. November 2026                    ⊞ ⊞ ▤  ( Heute )
 Gib deinem Tag einen Namen …
 ▢ Termine 1
 ▢ Sport                                      ( 18:00–19:00 )
 ☑ Aufgaben 2 offen · 1 erledigt
 ☐ Brot kaufen                                  ( → Do 19.11. )
 ☑ Post
 ☐ Recherche                                              ▣
 ◔ Werte
   (7)   (3)
   Bewertung  Stress
 ∿ Aktivitäten 1 / 2
 ○ Laufen                                                  ▷
 ✓ Lesen                                  45 Min.  00:12:04  ‖ ■
```

- **Titel des Tages**, **Termine**, **Aufgaben** und **Notizen** in der Reihenfolge des Tages (wie in der App: nach Typ, Tag und Wichtigkeit). Einträge „nur im Kalender“ stehen nur im Kalender. Mehrtägige Einträge stehen an jedem Tag, den sie abdecken; geändert werden sie an ihrem ersten Tag.
- Geplante Einträge bleiben als Spur stehen, ihr Chip nennt das Ziel („→ Do 19.11.“, „→ 3 Tage“).
- **Werte:** Tagesbewertung und aktive eigene Skalen als **runde Regler** mit Wert und Namen, jeweils mit ihrer Spanne.
- **Aktivitäten:** abgehakt oder mit Minuten in ihrer Farbe, dazu ihr **Timer**. Die Timer sind dieselben wie in der App (gemeinsam in der Datenbank). Timer anderer Tage stehen oben, solange sie existieren.
- Rechts neben dem Datum: drei kleine Symbole für neue Termine, Aufgaben und Notizen, und wie weit der Tag von heute entfernt ist.

**Tastatur**

| Taste | Wirkung |
|---|---|
| ↓ (oder Tab) in der Suchleiste | in den Tag; ↑ in der ersten Zeile zurück |
| ↑ / ↓ | Zeile wählen (jeder Regler ist eine eigene Zeile) |
| Enter | Titel oder Eintrag schreiben; beim Schreiben: übernehmen und nächster Eintrag gleicher Art (Strg+Enter ohne Tag) |
| Esc | Schreiben beenden (der Text bleibt), dann zurück zur Suchleiste |
| Backspace im leeren Eintrag | Eintrag löschen |
| Alt+A / Alt+E / Alt+N | neue Aufgabe / neues Ereignis / neue Notiz (hinter dem gewählten Eintrag) |
| Alt+D / Alt+X / Leertaste | erledigt / abgebrochen / erledigt umschalten |
| Alt+P | wichtig |
| Alt+M | auf morgen (Aufgaben und Ereignisse) |
| Alt+Shift+M | Verschobenen Eintrag auf den Tag vor der letzten Verschiebung zurückholen. Geht auf jeder Spur und auf dem Eintrag selbst, auch mehrmals nacheinander. |
| Strg+Alt+Shift+M | Verschobenen Eintrag direkt auf den gezeigten Tag zurückholen. Alle späteren Stationen fallen weg. |
| Alt+T | Auf einen oder mehrere Tage planen. Auf einer Spur zum Ziel springen. |
| Alt+W | Wiederholung bearbeiten: Der Eintrag öffnet sich im Formular mit dem Wiederholungssatz. Enter speichert und führt zurück in die Tagesansicht, Esc verwirft. |
| Alt+U / Alt+R / Alt+G / Alt+I / Alt+B | Uhrzeit / Erinnerung / Tag / Symbol / Beschreibung (im Seitenfenster) |
| Alt+Shift+E / A / N | als Ereignis / Aufgabe / Notiz |
| Alt+↑ / Alt+↓ | verschieben (innerhalb der Gruppe) |
| Entf oder Alt+Entf | Löschen. Bei verknüpften Einträgen zuerst den Umfang wählen. |
| Alt+Enter | Einstellungen des Eintrags im Seitenfenster |
| Regler: ←/→, Ziffern, Entf | einen Schritt, Wert tippen, Wert entfernen |
| Aktivität: Leertaste, Ziffern+Enter, Enter, Shift+Enter | abhaken, Minuten eintragen, Timer starten/pausieren, Timer stoppen (Zeit in den Kalender) |
| Alt+← / Alt+→ / Alt+H | anderer Tag / heute |

**Maus:** Ein Klick auf den Text schreibt darin, ein Klick auf das Symbol öffnet die Einstellungen. Regler stellt man per Klick oder Ziehen auf dem Ring (die Stelle bestimmt den Wert) oder mit dem Mausrad. Aktivitäten hakt man mit einem Klick auf den Kreis ab. ▷/‖ starten und pausieren den Timer, ■ stoppt ihn. Die drei Symbole neben dem Datum legen neue Einträge an, ein Klick auf das Datum führt zurück zu heute. Ein Mittelklick im Kalender zeigt den Tag.

### Das Seitenfenster (fährt links aus dem Fenster)

Ein Klick auf das Symbol eines Eintrags (oder Alt+Enter) öffnet links ein schmales Fenster. Das Hauptfenster bleibt dabei an seiner Stelle, es wird nach links breiter. Darin stehen die Einstellungen des Eintrags, je eine Zeile:
- Status, Typ, Wichtig, Tag, Erinnerung, Symbol, Beschreibung
- Uhrzeit, auf morgen, Planen, Wiederholen …, bei verschobenen Einträgen zurück verschieben, Löschen
- bei einer Spur: zum geplanten Tag, zurück verschieben, bei mehreren Stationen auch hierher zurückholen

↑/↓ wählt, ←/→ ändert Status/Typ/Wichtig, Enter oder ein Klick öffnet bzw. führt aus. Die Auswahl öffnet sich im selben Bereich:
- **Planen** öffnet den Monat mit denselben Auswahlgesten wie im Formular. H springt zu heute. Enter plant auf die ausgewählten Tage oder direkt auf den Tag unter dem Cursor.
- **Wiederholen …** (Alt+W) öffnet den Eintrag im Formular, direkt im Wiederholungssatz. Der Kalender rechts zeigt die Serie sofort. Enter speichert und führt zurück in die Tagesansicht, ohne Änderung nur zurück; Esc verwirft. Bei einer bestehenden Serie entsteht wie in der App eine neue Serie ab diesem Termin.
- **Uhrzeit:** Uhr mit Beginn und, nur wenn gewünscht, Ende. ↑/↓ und das Mausrad ändern den Wert, ←/→ wechselt zwischen Stunden und Minuten, Ziffern tippen die Zeit. Für einen Zeitpunkt reicht `1430` und Enter. Tab, `-` oder ein Klick auf „Ende“ legt ein Ende an (zunächst eine Stunde später), z. B. `1430-1545`. Tab wechselt danach zwischen beiden. Ein Ende vor dem Beginn liegt am nächsten Tag. Entf entfernt am Ende nur das Ende, am Beginn die ganze Uhrzeit. Ändert sich der Beginn, bleibt die Dauer erhalten.
- **Tag, Erinnerung:** Listen (beim Tag direkt per Ziffer 0–9).
- **Symbol:** Raster mit Suche beim Tippen.
- **Beschreibung:** Textfeld, Esc speichert.

Esc geht eine Ebene zurück, auf den Einstellungen schließt es das Fenster.

Jede Änderung wird sofort über `journal-core` gespeichert und landet in der gemeinsamen Historie (Strg+Z). Ein geöffnetes Formular nutzt denselben Platz. Nach dem Schließen kommt die Tagesansicht mit dem zuletzt gewählten Tag zurück; ein neues Öffnen des Fensters zeigt wieder heute.

## Der Kalender (rechts, immer sichtbar)

Rechts steht der Kalender als **Zeitgewebe**. Er ist endlos: Man kann beliebig weit vor und zurück scrollen, die Einträge werden nachgeladen. **Der Eintrag, der gerade entsteht, erscheint live** an seinem Platz (mit heller Kontur).

- **Jeder Tag ist ein Band über die 24 Stunden** (Uhrzeiten oben in der Kopfzeile, Linien an jeder Marke). Einträge liegen als Zeitstücke an ihrer Uhrzeit, so lang wie sie dauern, in der Farbe ihres Tags. Ohne Ende zeigt eine dicke Linie den genauen Zeitpunkt; daneben steht ein schmaler Titel-/Symbolbalken. Gleichzeitige Einträge und überlappende Beschriftungen bekommen eigene Reihen.
- **Einträge ohne Uhrzeit** stehen nicht in den 24 Stunden, sondern in der Seitenspalte neben dem Datum: zugeklappt als Punkt in der Farbe ihres Tags, aufgeklappt als Zeile mit Titel unter dem Datum.
- **Zugeklappte Tage** zeigen den Titel, solange nur eine Reihe nötig ist, sonst schmale Striche. **Aufgeklappte Tage** zeigen bei jedem Eintrag Titel und Uhrzeit.
- **Mehrtägige Einträge** laufen links als farbige Spur durch alle ihre Tage, der Titel gedreht (von oben nach unten zu lesen). Mit Uhrzeit bekommt nur der erste Tag zusätzlich sein Zeitstück, der letzte nicht.
- **Im Stundenraster gezogene Spannen** bleiben dagegen in den Stundenbändern: Mi 14 Uhr bis Fr 16 Uhr ergibt Mi 14–24, Do 0–24 und Fr 0–16 Uhr. Diese Darstellung bleibt nach Speichern und erneutem Öffnen erhalten. Links oder durch Eingabe in die Felder angelegte mehrtägige Ereignisse behalten die seitliche Spur.
- **Wochen und Monate:** Zwischen Sonntag und Montag liegt eine farbige Wochenlinie, am Montag steht `KW 47`. Ein neuer Monat beginnt mit einer Kopfzeile; die Monate sind abwechselnd leicht getönt, der aktuelle Monat steht oben. Die rote Linie ist jetzt.

**Maus** (wie im Kalender der App, nur dass statt eines Popups das Formular gefüllt wird):

| Aktion | Wirkung |
|---|---|
| Linksklick auf einen Tag | Tag auf- oder zuklappen |
| Linksklick auf einen Eintrag | Eintrag im Formular öffnen |
| Eintrag mit links ziehen | verschieben: nach oben/unten auf einen anderen Tag, mit Uhrzeit nach links/rechts auf eine andere Zeit (Viertelstunden, die Dauer bleibt). In der Seitenspalte ändert sich nur der Tag. Während des Ziehens steht er hell am Ziel, Esc bricht ab, Strg+Z nimmt das Verschieben zurück. |
| Linksklick, solange die Datumsauswahl offen ist | Tag übernehmen, in den 24 h auch die Uhrzeit |
| Mittelklick auf einen Tag | diesen Tag links in der Tagesansicht zeigen |
| Shift+Linksklick | alle Tage bis zum zuletzt geklickten aufklappen |
| Rechtsklick in der Seitenspalte eines Tags | ganztägiger Eintrag an diesem Tag |
| Rechts ziehen in der Seitenspalte über mehrere Tage | mehrtägiger Eintrag (durchgehend) |
| Rechts ziehen in den 24 h | Tag und Uhrzeit, in Viertelstunden; auch über Mitternacht und mehrere Tage |
| Mausrad | Tage scrollen |
| Strg+Mausrad | Tage höher oder flacher (ganzer Kalender) |
| Strg+Shift+Mausrad | in die 24 Stunden hinein- oder herauszoomen (um die Stelle unter der Maus) |
| Shift+Mausrad | die gezoomten Stunden nach links oder rechts verschieben |

Nach dem Loslassen stehen Datum und Zeit im Formular, der Cursor springt in den Titel, falls er noch leer ist. Ohne bewusst gewählten Typ wird der Eintrag wie in der App ein Termin „nur im Kalender“.

**Tastatur:** siehe „Datum im Kalender wählen“ oben (Enter auf dem Datum oder `F6`).

## Notizblock

**Strg+N**, **/Notizblock** (englisch **/Notepad**) und das Journal-Symbol neben der Suchleiste öffnen die Liste mit ausgewähltem Filter **An diesem Tag**. **Tab** wechselt zwischen **An diesem Tag** und **Alle Notizen**. Du kannst die Filter auch anklicken oder mit **Alt+←/→** wählen. Wähle einen Zettel mit **↑/↓** und öffne ihn mit **Enter**.

- **Strg+Umschalt+N** legt in jeder Terminalansicht eine neue Notiz für den gewählten Tag an. Wenn bereits ein Notizentwurf offen ist, kehrst du mit **Esc** zu ihm zurück. **Bearbeiten** oder **F2** öffnet bei einem bestehenden Zettel den Editor. **Strg+Enter** speichert und zeigt den formatierten Zettel an. Neue Zettel erscheinen im Notizen-Tab der Haupt-App und auf der Tagespinnwand.
- Die Aktionen für Tag, Ordner, Anhänge und Markdown-Vorschau stehen als Symbole rechts in der Kopfzeile des Editors. **Ordner zuweisen** gibt es auch unter **Strg+K** in der Leseansicht. Wähle einen Ordner oder **Ohne Ordner**. In der Leseansicht wird die Zuordnung sofort gespeichert, im Editor zusammen mit der Notiz per **Strg+Enter**.
- **Enter** setzt Aufzählungen und nummerierte Listen fort. Ein neues Checklistenelement beginnt leer und unabgehakt. **Enter** auf einem leeren Listenpunkt beendet die Liste auf dieser Ebene. **Tab** und **Umschalt+Tab** rücken Zeilen ein und aus. **Strg+Tab** wechselt zwischen Titel und Text.
- **Strg+T** öffnet beim Bearbeiten die Tag-Auswahl, **Strg+M** die Markdown-Vorschau. In Leseansicht und Vorschau wählen **↑/↓** eine Zeile und **←/→** einen Link aus. **Enter** oder ein Klick schaltet Checklisten um, folgt Links oder kopiert Code. In der Leseansicht werden geänderte Checklisten sofort gespeichert.
- **Strg+L** zeigt die Anhänge. Beim Bearbeiten kannst du einen Link eingeben und mit **Enter** hinzufügen oder mit **Strg+I** ein Bild anhängen (PNG, JPEG oder WebP). Bilder erscheinen unter dem formatierten Text. Klick oder **Enter** auf ein ausgewähltes Bild öffnet es groß im Notizblock.
- **Zurück** oder **Esc** kehrt zur vorherigen Ansicht zurück. Bei einem geänderten Entwurf bestätigt ein zweites Zurück oder Esc das Verwerfen. **Esc** in der Zettelliste schließt den Notizblock.
