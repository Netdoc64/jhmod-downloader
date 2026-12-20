//! Was das Modul einer KI, Abläufen und anderen Modulen anbietet (`bietet`), und der Weg zu den Händen im Host.
//!
//! Jedes Angebot ist genau ein Ruf eines Werkzeugs `holen_*`. Das Holen selbst macht der Host mit yt-dlp; dieses Modul
//! sieht nie einen Pfad, nie ein Programm und kein Netz. Jede Antwort ist `{ok: true, …}` oder
//! `{ok: false, code, message, next}`.

use jhmod_modul::{json, werkzeug, Antwort, Value};

/// Feste Werte aus `daten/grenzen.json`.
pub struct Grenzen {
    pub url_max_zeichen: usize,
    pub laeufe_ansicht: usize,
    pub meldung_takte: u64,
    pub titel_zeichen: usize,
}

impl Grenzen {
    pub fn laden() -> Self {
        let v: Value = include_str!("../daten/grenzen.json").parse().unwrap_or(Value::Null);
        let z = |k: &str, vorgabe: u64| v[k].as_u64().unwrap_or(vorgabe);
        Self {
            url_max_zeichen: z("urlMaxZeichen", 2048) as usize,
            laeufe_ansicht: z("laeufeAnsicht", 8) as usize,
            meldung_takte: z("meldungTakte", 5),
            titel_zeichen: z("titelZeichen", 70) as usize,
        }
    }
}

/// Abweisung mit Grund und nächstem Schritt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nein {
    pub code: String,
    pub message: String,
    pub next: String,
}

pub fn nein(code: &str, message: impl Into<String>, next: impl Into<String>) -> Nein {
    Nein { code: code.into(), message: message.into(), next: next.into() }
}

impl Nein {
    pub fn wert(&self) -> Value {
        json!({ "ok": false, "code": self.code, "message": self.message, "next": self.next })
    }

    /// Ein Satz für den Menschen, ohne Fehlernummer.
    pub fn satz(&self) -> String {
        match self.next.as_str() {
            "" => self.message.clone(),
            n => format!("{} {n}", self.message),
        }
    }
}

/// Ruft ein Werkzeug des Hosts. Was der Host oder das Werk abweist, kommt mit seinem Grund zurück, nie still.
pub fn hand(name: &str, args: &Value) -> Result<Value, Nein> {
    match werkzeug(name, args) {
        Antwort::Ok(v) => Ok(v),
        Antwort::Abgewiesen { code, message, next } => Err(Nein { code, message, next: next.unwrap_or_default() }),
        Antwort::Fehler(f) => Err(nein(
            "host_fehler",
            format!("Der Host hat nicht geantwortet: {f}"),
            "Den Stand mit downloader_liste lesen, nicht blind wiederholen.",
        )),
    }
}

/// Die Angebote und das Werkzeug, das jedes ruft. Dieselbe Liste steht in jhmod.json (bietet) und in der Schnittstelle.
pub const ANGEBOTE: [(&str, &str); 8] = [
    ("downloader_bereit", "holen_bereit"),
    ("downloader_pruefen", "holen_pruefen"),
    ("downloader_metadaten", "holen_pruefen"),
    ("downloader_quelle_liste", "holen_liste_quelle"),
    ("downloader_holen", "holen_starten"),
    ("downloader_lauf", "holen_lauf_stand"),
    ("downloader_abbrechen", "holen_abbrechen"),
    ("downloader_liste", "holen_liste"),
];

fn angabe(message: impl Into<String>) -> Nein {
    nein(
        "angabe_ungueltig",
        message,
        "Die Angaben stehen in der Beschreibung des Werkzeugs (schnittstellen/downloader-1.json).",
    )
}

/// Ein Text aus den Argumenten; leer zählt als nicht da.
fn text<'a>(args: &'a Value, k: &str) -> Option<&'a str> {
    args[k].as_str().map(str::trim).filter(|t| !t.is_empty())
}

/// Nur die Felder, die das Angebot kennt; alles andere fällt weg, damit niemand am Modul vorbei Schalter des Werks setzt.
fn auswahl(g: &Grenzen, name: &str, args: &Value) -> Result<Value, Nein> {
    let url = || -> Result<Value, Nein> {
        let u = text(args, "url").ok_or_else(|| match name {
            "downloader_quelle_liste" => angabe("url fehlt: die https-Adresse eines Kanals oder einer Playlist."),
            _ => angabe("url fehlt: die https-Adresse einer einzelnen Videoseite."),
        })?;
        if u.chars().count() > g.url_max_zeichen {
            return Err(angabe(format!("url ist länger als {} Zeichen.", g.url_max_zeichen)));
        }
        Ok(json!(u))
    };
    let lauf = || {
        text(args, "lauf").map(|l| json!(l)).ok_or_else(|| {
            nein(
                "lauf_fehlt",
                "Kein Auftrag angegeben.",
                "Die Lauf-ID kommt von downloader_holen oder downloader_liste.",
            )
        })
    };
    Ok(match name {
        "downloader_bereit" | "downloader_liste" => json!({}),
        "downloader_pruefen" | "downloader_metadaten" => json!({ "url": url()? }),
        "downloader_quelle_liste" => {
            let mut a = json!({ "url": url()? });
            match &args["max"] {
                Value::Null => {}
                m if m.as_u64().is_some_and(|n| n >= 1) => a["max"] = m.clone(),
                _ => return Err(angabe("max muss eine ganze Zahl ab 1 sein; die Obergrenze nennt holen_grenzen.")),
            }
            a
        }
        "downloader_holen" => {
            let mut a = json!({ "url": url()? });
            for k in ["art", "qualitaet"] {
                if let Some(t) = text(args, k) {
                    a[k] = json!(t);
                }
            }
            if args["probe"] == true {
                a["probe"] = json!(true);
            }
            a
        }
        "downloader_lauf" | "downloader_abbrechen" => json!({ "lauf": lauf()? }),
        _ => return Err(nein("werkzeug_unbekannt", "Dieses Werkzeug bietet das Modul nicht an.", "")),
    })
}

/// Ein Host vor Kapiteln und Meistgesehen-Kurve liefert die Felder nicht: dann stehen sie leer da, mit einem Satz, warum.
pub const HOST_OHNE_METADATEN: &str =
    "Der Host liefert noch keine Kapitel und keine Meistgesehen-Kurve. Ein Mensch aktualisiert das Kernpaket von Jihad.";

fn metadaten_vervollstaendigen(m: &mut jhmod_modul::Map<String, Value>) {
    let fehlt = !m.contains_key("kapitel") || !m.contains_key("heatmap");
    for k in ["kapitel", "heatmap", "hinweise"] {
        if !m.get(k).is_some_and(Value::is_array) {
            m.insert(k.into(), json!([]));
        }
    }
    if fehlt {
        if let Some(Value::Array(h)) = m.get_mut("hinweise") {
            h.push(json!(HOST_OHNE_METADATEN));
        }
    }
}

/// Verarbeitet einen Ruf: Name und Argumente hinein, `{ok:…}` heraus.
pub fn rufen(g: &Grenzen, name: &str, args: &Value) -> Value {
    let Some((_, hand_name)) = ANGEBOTE.iter().find(|(n, _)| *n == name) else {
        return nein("werkzeug_unbekannt", "Dieses Werkzeug bietet das Modul nicht an.", "").wert();
    };
    let r = auswahl(g, name, args).and_then(|a| hand(hand_name, &a));
    match r {
        Ok(Value::Object(mut m)) => {
            if name == "downloader_metadaten" {
                metadaten_vervollstaendigen(&mut m);
            }
            m.insert("ok".into(), json!(true));
            Value::Object(m)
        }
        Ok(v) => json!({ "ok": true, "ergebnis": v }),
        Err(n) => n.wert(),
    }
}
