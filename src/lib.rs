//! Öffentliche Videos oder ihren Ton auf diesen Rechner holen, für Mensch, KI und andere Module.
//!
//! Das Modul hat kein Netz und sieht keine Dateien. Es ruft die Werkzeuge `holen_*` des Hosts; die Hände dahinter
//! (yt-dlp im Werk des Hosts) prüfen jede Adresse selbst, halten Größe, Zeit und Anzahl ein und nennen am Ende nur
//! Dateiname, Größe und Prüfsumme. Ein Mensch gibt die Werkzeuge frei und lädt yt-dlp; vorher weist der Host ab, und das
//! Modul zeigt dessen Satz.

mod oberflaeche;
#[cfg(test)]
mod tests;
mod werkzeuge;
mod widget;

use jhmod_modul::ansicht::{feld, formular, hinweis, knopf, marke, text, Ansicht, Feldtyp, Kachel, Ton};
use jhmod_modul::{angebot, jhmod_ki, jhmod_modul, json, Ereignis, Modul, Value};

use werkzeuge::{hand, Grenzen, Nein};

/// Die Qualitäten zur Auswahl: Wert für das Werk und Text für den Menschen.
const QUALITAETEN: [(&str, &str); 7] = [
    ("beste", "Beste verfügbare"),
    ("2160", "Bis 2160p (4K)"),
    ("1440", "Bis 1440p"),
    ("1080", "Bis 1080p"),
    ("720", "Bis 720p"),
    ("480", "Bis 480p"),
    ("360", "Bis 360p"),
];

pub struct Downloader {
    g: Grenzen,
    /// Antwort von holen_bereit oder dessen Abweisung (fehlende Freigabe, kein Werk).
    bereit: Result<Value, Nein>,
    url: String,
    qualitaet: String,
    /// Angaben der zuletzt geprüften Adresse.
    pruefung: Option<Value>,
    laeufe: Vec<Value>,
    laeufe_nein: Option<Nein>,
    meldung: Option<(Ton, String)>,
    meldung_takte: u64,
    /// Laufende Nummer der Meldung: ihre Kennung im Baukasten (`meldung-<nr>`).
    meldung_nr: u64,
    /// Höchste Ansicht, die der Host zeichnet (Ereignis `schirm`); 0 = unbekannt.
    schirm: u32,
    /// Diese Sitzung zeigt nur das Widget (Ansicht 13, widget.rs): liest, startet und bricht nichts ab.
    nur_widget: bool,
}

fn kurz(t: &str, n: usize) -> String {
    match t.chars().count() > n {
        true => format!("{}…", t.chars().take(n.saturating_sub(1)).collect::<String>()),
        false => t.to_string(),
    }
}

fn dauer(s: u64) -> String {
    match s >= 3600 {
        true => format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
        false => format!("{}:{:02}", s / 60, s % 60),
    }
}

fn groesse(b: u64) -> String {
    let mb = b as f64 / 1_048_576.0;
    match mb >= 1024.0 {
        true => format!("{:.1} GB", mb / 1024.0).replace('.', ","),
        false => format!("{mb:.1} MB").replace('.', ","),
    }
}

fn offen(l: &Value) -> bool {
    matches!(l["zustand"].as_str(), Some("wartet" | "laeuft"))
}

impl Downloader {
    pub fn neu() -> Self {
        Self {
            g: Grenzen::laden(),
            bereit: Err(werkzeuge::nein("laedt", "Der Stand wird geladen.", "")),
            url: String::new(),
            qualitaet: "beste".into(),
            pruefung: None,
            laeufe: Vec::new(),
            laeufe_nein: None,
            meldung: None,
            meldung_takte: 0,
            meldung_nr: 0,
            schirm: 0,
            nur_widget: false,
        }
    }

    fn sagen(&mut self, ton: Ton, t: impl Into<String>) {
        self.meldung = Some((ton, t.into()));
        self.meldung_nr += 1;
        self.meldung_takte = self.g.meldung_takte;
    }

    fn bereit_lesen(&mut self) {
        self.bereit = hand("holen_bereit", &json!({}));
    }

    fn liste_lesen(&mut self) {
        match hand("holen_liste", &json!({})) {
            Ok(v) => {
                self.laeufe = v["laeufe"].as_array().cloned().unwrap_or_default();
                self.laeufe_nein = None;
            }
            Err(n) => self.laeufe_nein = Some(n),
        }
    }

    fn formular_lesen(&mut self, werte: &jhmod_modul::Map<String, Value>) {
        if let Some(u) = werte.get("url").and_then(Value::as_str) {
            self.url = u.trim().chars().take(self.g.url_max_zeichen).collect();
        }
        if let Some(q) = werte.get("qualitaet").and_then(Value::as_str) {
            if QUALITAETEN.iter().any(|(w, _)| *w == q) {
                self.qualitaet = q.to_string();
            }
        }
    }

    fn pruefen(&mut self) {
        if self.url.is_empty() {
            return self.sagen(Ton::Warnung, "Trag zuerst die Adresse einer Videoseite ein.");
        }
        match hand("holen_pruefen", &json!({ "url": self.url })) {
            Ok(v) => {
                let titel = kurz(v["titel"].as_str().unwrap_or("ohne Titel"), self.g.titel_zeichen);
                let live = v["live"] == true;
                self.pruefung = Some(v);
                if live {
                    self.sagen(
                        Ton::Warnung,
                        format!(
                            "„{titel}“ ist ein Livestream. Den kann der Downloader nicht holen. \
                             Gibt es später eine Aufzeichnung, prüf die Adresse dann noch einmal."
                        ),
                    );
                } else {
                    self.sagen(Ton::Ok, format!("Geprüft: „{titel}“. Du kannst es jetzt holen."));
                }
            }
            Err(n) => {
                self.pruefung = None;
                self.sagen(Ton::Warnung, n.satz());
            }
        }
    }

    fn holen(&mut self, art: &str) {
        if self.url.is_empty() {
            return self.sagen(Ton::Warnung, "Trag zuerst die Adresse einer Videoseite ein.");
        }
        let args = json!({ "url": self.url, "art": art, "qualitaet": self.qualitaet });
        match hand("holen_starten", &args) {
            Ok(v) => {
                let was = if art == "audio" { "Der Ton wird" } else { "Das Video wird" };
                let lauf = v["lauf"].as_str().unwrap_or("?");
                self.sagen(Ton::Ok, format!("{was} geholt (Auftrag {lauf}). Den Fortschritt siehst du unten."));
            }
            Err(n) if n.code == "downloader_lauf_laeuft" => {
                self.sagen(Ton::Info, format!("Diese Adresse wird schon geholt. {}", n.next))
            }
            Err(n) => self.sagen(Ton::Warnung, n.satz()),
        }
        self.liste_lesen();
    }

    fn abbrechen(&mut self, lauf: &str) {
        match hand("holen_abbrechen", &json!({ "lauf": lauf })) {
            Ok(v) => match v["zustand"].as_str() {
                Some("abgebrochen") => self.sagen(Ton::Ok, format!("Auftrag {lauf} ist abgebrochen.")),
                Some(z) => {
                    self.sagen(Ton::Info, format!("Auftrag {lauf} war schon zu Ende ({z}). Es gab nichts abzubrechen."))
                }
                None => self
                    .sagen(Ton::Info, format!("Auftrag {lauf}: Abbruch angefragt. Der Stand unten zeigt, was gilt.")),
            },
            Err(n) => self.sagen(Ton::Warnung, n.satz()),
        }
        self.liste_lesen();
    }

    fn knopf(&mut self, id: &str) {
        match id {
            "auffrischen" | "bereit_pruefen" => {
                self.bereit_lesen();
                self.liste_lesen();
                match (&self.bereit, &self.laeufe_nein) {
                    (Ok(_), None) => self.sagen(Ton::Ok, "Neu geladen."),
                    (Err(n), _) | (_, Some(n)) => {
                        let s = n.satz();
                        self.sagen(Ton::Warnung, s)
                    }
                }
            }
            _ => match id.strip_prefix("abbrechen:") {
                Some(lauf) if !lauf.is_empty() => self.abbrechen(lauf),
                _ => self
                    .sagen(Ton::Info, "Dieser Knopf gehört zu einem älteren Stand. Die Ansicht ist jetzt neu geladen."),
            },
        }
    }

    fn lage(&self, i: &mut Vec<Value>) {
        match &self.bereit {
            Ok(b) if b["bereit"] == true => {
                if b["ffmpeg"] == false {
                    i.push(text(
                        "Ohne ffmpeg gibt es Videos nur in Formaten, die Bild und Ton schon zusammen haben (oft bis 720p). \
                         ffmpeg lädt ein Mensch in Jihad unter „Was fehlt“.",
                        Ton::Gedaempft,
                    ));
                }
            }
            Ok(b) => {
                let t = b["hinweis"].as_str().unwrap_or("Der Downloader ist noch nicht bereit.");
                i.push(hinweis(t, Ton::Warnung, Some(&knopf("bereit_pruefen", "Noch einmal prüfen"))));
            }
            Err(n) if n.code == "laedt" => i.push(text(n.message.clone(), Ton::Gedaempft)),
            Err(n) => i.push(hinweis(n.satz(), Ton::Warnung, Some(&knopf("bereit_pruefen", "Noch einmal prüfen")))),
        }
    }

    fn eingabe(&self) -> Value {
        let mut url = feld("url", "Adresse der Videoseite", Feldtyp::Text, json!(self.url));
        url.pflicht = true;
        url.hilfe =
            Some("Eine öffentliche https-Adresse, zum Beispiel von YouTube, Twitch oder Vimeo. Keine Listen.".into());
        let mut q = feld("qualitaet", "Höchste Bildqualität", Feldtyp::Auswahl, json!(self.qualitaet));
        q.optionen = QUALITAETEN.iter().map(|(w, t)| (w.to_string(), t.to_string())).collect();
        q.hilfe =
            Some("Gilt nur für Videos. Gibt es die Qualität nicht, nimmt der Downloader die nächstkleinere.".into());
        formular(
            "adresse",
            &[url, q],
            &[
                knopf("pruefen", "Prüfen").hilfe("Liest Titel und Länge, ohne etwas zu holen."),
                knopf("video", "Video holen").haupt().hilfe("Holt das Video auf diesen Rechner."),
                knopf("audio", "Nur Ton holen").hilfe("Holt nur die Tonspur."),
            ],
        )
    }

    fn gepruefte(&self) -> Option<Value> {
        let p = self.pruefung.as_ref()?;
        let mut fakten = Vec::new();
        for (k, n) in [("quelle", "Quelle"), ("kanal", "Kanal")] {
            if let Some(t) = p[k].as_str() {
                fakten.push((n.to_string(), kurz(t, self.g.titel_zeichen)));
            }
        }
        if let Some(s) = p["dauer_s"].as_u64() {
            fakten.push(("Länge".into(), dauer(s)));
        }
        if let Some(h) = p["hoechste_hoehe"].as_u64() {
            fakten.push(("Höchste Qualität".into(), format!("{h}p")));
        }
        if let Some(k) = p["kapitel"].as_array() {
            let t = match k.len() {
                0 => "keine".to_string(),
                n => format!("{n}"),
            };
            fakten.push(("Kapitel".into(), t));
        }
        if let Some(h) = p["heatmap"].as_array() {
            let t = match h
                .iter()
                .filter_map(|x| Some((x["von_ms"].as_u64()?, x["wert"].as_f64()?)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
            {
                Some((von, _)) => format!("Spitze bei {}", dauer(von / 1000)),
                None => "fehlt".to_string(),
            };
            fakten.push(("Meistgesehen".into(), t));
        }
        let mut marken = Vec::new();
        if p["live"] == true {
            marken.push(marke("Live: geht nicht", Ton::Warnung));
        }
        Some(
            Kachel {
                id: "pruefung".into(),
                titel: kurz(p["titel"].as_str().unwrap_or("Ohne Titel"), self.g.titel_zeichen),
                untertitel: Some("Geprüfte Adresse".into()),
                marken,
                fakten,
                ..Default::default()
            }
            .wert(),
        )
    }

    fn lauf(&self, l: &Value) -> Value {
        let id = l["lauf"].as_str().unwrap_or("?");
        let (wort, ton) = match l["zustand"].as_str() {
            Some("wartet") => ("Wartet", Ton::Info),
            Some("laeuft") => ("Lädt", Ton::Info),
            Some("fertig") => ("Fertig", Ton::Ok),
            Some("abgebrochen") => ("Abgebrochen", Ton::Gedaempft),
            _ => ("Fehler", Ton::Fehler),
        };
        let e = &l["ergebnis"];
        let mut fakten = vec![("Art".to_string(), if l["art"] == "audio" { "Nur Ton" } else { "Video" }.to_string())];
        if offen(l) {
            if let Some(f) = l["fortschritt"].as_f64() {
                fakten.push(("Fortschritt".into(), format!("{} %", (f * 100.0).round() as u64)));
            }
        }
        if let Some(b) = e["groesse_bytes"].as_u64() {
            fakten.push(("Größe".into(), groesse(b)));
        }
        if let Some(s) = e["sha256"].as_str() {
            fakten.push(("SHA-256".into(), format!("{}…", s.chars().take(12).collect::<String>())));
        }
        let titel = e["datei"].as_str().or(l["url"].as_str()).unwrap_or(id);
        let knoepfe = match offen(l) {
            true => vec![knopf(format!("abbrechen:{id}"), "Abbrechen")
                .gefahr("Den Download abbrechen? Was schon geladen ist, wird gelöscht.")],
            false => Vec::new(),
        };
        Kachel {
            id: format!("lauf:{id}"),
            titel: kurz(titel, self.g.titel_zeichen),
            untertitel: l["meldung"].as_str().filter(|t| !t.is_empty()).map(str::to_string),
            marken: vec![marke(wort, ton)],
            fakten,
            knoepfe,
        }
        .wert()
    }
}

impl Default for Downloader {
    fn default() -> Self {
        Self::neu()
    }
}

impl Modul for Downloader {
    fn ereignis(&mut self, e: Ereignis) {
        // Widget-Sitzung: nur lesen, was das Widget zeigt; Knöpfe und Eingaben gehören der großen Sitzung.
        if jhmod_modul::widget::anfrage(&e).is_some() {
            self.nur_widget = true;
            self.bereit_lesen();
            self.liste_lesen();
            return;
        }
        if self.nur_widget {
            return;
        }
        if let Some(f) = jhmod_modul::werkbank::schirm(&e) {
            self.schirm = f;
            return;
        }
        match e {
            Ereignis::Start => {
                self.bereit_lesen();
                self.liste_lesen();
            }
            Ereignis::Takt => {
                // Solange etwas lädt, bleibt die Meldung stehen und der Stand frisch; danach verschwindet sie.
                if self.laeufe.iter().any(offen) {
                    self.liste_lesen();
                } else {
                    self.meldung_takte = self.meldung_takte.saturating_sub(1);
                    if self.meldung_takte == 0 {
                        self.meldung = None;
                    }
                }
            }
            Ereignis::Eingabe { id, wert } if id.starts_with("downloader_") => {
                let a = werkzeuge::rufen(&self.g, &id, &angebot::argumente(&wert));
                angebot::antworten(id, a);
            }
            Ereignis::Formular { id, knopf: k, werte } if id == "adresse" => {
                self.formular_lesen(&werte);
                match k.as_str() {
                    "pruefen" => self.pruefen(),
                    "video" => self.holen("video"),
                    "audio" => self.holen("audio"),
                    _ => self.sagen(Ton::Info, "Dieser Knopf gehört zu einem älteren Stand."),
                }
            }
            Ereignis::Knopf { id } => self.knopf(&id),
            _ => {}
        }
    }

    fn widget(&self, g: jhmod_modul::widget::Groesse) -> Option<jhmod_modul::widget::Widget> {
        Some(widget::widget(self, g))
    }

    fn oberflaeche(&self) -> Option<jhmod_modul::baukasten::Oberflaeche> {
        self.oberflaeche_bauen()
    }

    fn ansicht(&self) -> Ansicht {
        let mut a = Ansicht::neu("Downloader");
        a.leiste.push(knopf("auffrischen", "Neu laden").hilfe("Liest Bereitschaft und Aufträge neu.").wert());
        let i = &mut a.inhalt;
        self.lage(i);
        i.push(self.eingabe());
        if let Some((ton, t)) = &self.meldung {
            i.push(text(t.clone(), *ton));
        }
        if let Some(p) = self.gepruefte() {
            i.push(p);
        }
        match &self.laeufe_nein {
            Some(n) => i.push(text(format!("Die Aufträge lassen sich nicht lesen: {}", n.satz()), Ton::Warnung)),
            None if self.laeufe.is_empty() => i.push(text(
                "Noch nichts geholt. Trag oben eine Adresse ein und drück „Video holen“ oder „Nur Ton holen“.",
                Ton::Gedaempft,
            )),
            None => {
                for l in self.laeufe.iter().take(self.g.laeufe_ansicht) {
                    i.push(self.lauf(l));
                }
                i.push(text(
                    "Fertige Dateien liegen im Ordner Downloader von Jihad auf diesem Rechner (fp-jihad\\downloader\\ablage).",
                    Ton::Gedaempft,
                ));
            }
        }
        a
    }
}

jhmod_ki!("../ki.md");
jhmod_modul!(Downloader, Downloader::neu(), abi = 5);
