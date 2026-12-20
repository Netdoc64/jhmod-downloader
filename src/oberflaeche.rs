//! Die Oberfläche mit dem Baukasten der Ansicht 11 (`jhmod_modul::baukasten`): Kopf mit Bereitschaft und „Neu laden“,
//! die Aufträge als Tabelle mit Fortschritt und „Abbrechen“ je Zeile, ein Leerzustand mit dem nächsten Schritt,
//! Meldungen als Toast. Nur wenn der Host Fassung 11 mit `schirm` genannt hat; sonst bleibt alles bei
//! [`Downloader::ansicht`](jhmod_modul::Modul::ansicht).
use jhmod_modul::ansicht::{knopf, text, Ton};
use jhmod_modul::baukasten::{
    self as bk, abzeichen, fortschritt, kopf, leer, meldung, spalte, zeile, zelle, AlsAktion, Oberflaeche,
};
use jhmod_modul::Value;

use crate::{groesse, kurz, offen, Downloader};

/// id der Tabelle der Aufträge.
pub const AUFTRAEGE: &str = "auftraege";

impl Downloader {
    /// Die Oberfläche, wenn der Host den Baukasten kennt.
    pub(crate) fn oberflaeche_bauen(&self) -> Option<Oberflaeche> {
        if !bk::host_kann(self.schirm) {
            return None;
        }
        let mut o = Oberflaeche::neu("Downloader");
        let mut k = kopf("Downloader").untertitel("Öffentliche Videos oder ihren Ton auf diesen Rechner holen").aktion(
            knopf("auffrischen", "Neu laden").hilfe("Liest Bereitschaft und Aufträge neu.").symbol("aktualisieren"),
        );
        k = k.abzeichen(match &self.bereit {
            Ok(b) if b["bereit"] == true && b["ffmpeg"] == false => abzeichen("Bereit, ohne ffmpeg", Ton::Info, "info"),
            Ok(b) if b["bereit"] == true => abzeichen("Bereit", Ton::Ok, "haken"),
            Err(n) if n.code == "laedt" => abzeichen("Wird geprüft", Ton::Gedaempft, "uhr"),
            _ => abzeichen("Nicht bereit", Ton::Warnung, "warnung"),
        });
        o.kopf = Some(k);
        let i = &mut o.inhalt;
        self.lage(i);
        i.push(self.eingabe());
        if let Some(p) = self.gepruefte() {
            i.push(p);
        }
        for l in self.laeufe.iter().filter(|l| offen(l)).take(self.g.laeufe_ansicht) {
            let wer = kurz(l["url"].as_str().unwrap_or("?"), self.g.titel_zeichen);
            i.push(fortschritt(l["fortschritt"].as_f64(), format!("Lädt: {wer}"), Ton::Info));
        }
        match &self.laeufe_nein {
            Some(n) => i.push(text(format!("Die Aufträge lassen sich nicht lesen: {}", n.satz()), Ton::Warnung)),
            None => {
                i.push(self.tabelle());
                if !self.laeufe.is_empty() {
                    i.push(text(
                        "Fertige Dateien liegen im Ordner Downloader von Jihad auf diesem Rechner (fp-jihad\\downloader\\ablage).",
                        Ton::Gedaempft,
                    ));
                }
            }
        }
        if let Some((ton, t)) = &self.meldung {
            let m = meldung(format!("meldung-{}", self.meldung_nr), t.clone(), *ton);
            // Warnungen bleiben stehen, bis der Mensch sie gelesen hat.
            o.meldungen.push(if matches!(ton, Ton::Warnung | Ton::Fehler) { m.bleibt() } else { m });
        }
        Some(o)
    }

    fn tabelle(&self) -> Value {
        let mut t = bk::tabelle(AUFTRAEGE)
            .spalte(spalte("datei", "Datei oder Adresse").weit())
            .spalte(spalte("art", "Art"))
            .spalte(spalte("stand", "Stand").mitte())
            .spalte(spalte("groesse", "Größe").rechts())
            .leer(leer(
                "herunterladen",
                "Noch nichts geholt",
                "Trag oben eine Adresse ein und drück „Video holen“ oder „Nur Ton holen“.",
                None,
            ))
            .dicht();
        for l in self.laeufe.iter().take(self.g.laeufe_ansicht) {
            let id = l["lauf"].as_str().unwrap_or("?");
            let (wort, ton) = match l["zustand"].as_str() {
                Some("wartet") => ("Wartet".to_string(), Ton::Info),
                Some("laeuft") => match l["fortschritt"].as_f64() {
                    Some(f) => (format!("Lädt, {} %", (f * 100.0).round() as u64), Ton::Info),
                    None => ("Lädt".to_string(), Ton::Info),
                },
                Some("fertig") => ("Fertig".to_string(), Ton::Ok),
                Some("abgebrochen") => ("Abgebrochen".to_string(), Ton::Gedaempft),
                _ => ("Fehler".to_string(), Ton::Fehler),
            };
            let e = &l["ergebnis"];
            let titel = e["datei"].as_str().or(l["url"].as_str()).unwrap_or(id);
            let audio = l["art"] == "audio";
            let groesse_text = e["groesse_bytes"].as_u64().map(groesse).unwrap_or_default();
            let mut z = zeile(id)
                .zelle(zelle(kurz(titel, self.g.titel_zeichen)).symbol(if audio { "musik" } else { "film" }))
                .zelle(zelle(if audio { "Nur Ton" } else { "Video" }))
                .zelle(zelle(wort).ton(ton).marke())
                .zelle(match e["groesse_bytes"].as_u64() {
                    Some(b) => zelle(groesse_text).wert(b as f64),
                    None => zelle(""),
                });
            if offen(l) {
                z = z.aktion(
                    knopf(format!("abbrechen:{id}"), "Abbrechen")
                        .gefahr("Den Download abbrechen? Was schon geladen ist, wird gelöscht.")
                        .symbol("stopp"),
                );
            }
            t = t.zeile(z);
        }
        t.wert()
    }
}
