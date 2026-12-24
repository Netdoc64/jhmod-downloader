//! Tests gegen einen Nachbau des Hosts. Er antwortet wie die Werkzeuge holen_* und merkt sich jeden Ruf.

use std::cell::RefCell;
use std::rc::Rc;

use jhmod_modul::angebot::ereignis_wie_host;
use jhmod_modul::{ersatz, json, ki, Ereignis, Map, Modul, Value};

use crate::werkzeuge::ANGEBOTE;
use crate::Downloader;

type Rufe = Rc<RefCell<Vec<(String, Value)>>>;

/// Ein Host mit festen Antworten je Werkzeug; was fehlt, weist er ab wie ein Host ohne Freigabe.
fn host(antworten: Vec<(&'static str, Value)>) -> Rufe {
    let rufe: Rufe = Rc::default();
    let r = rufe.clone();
    ersatz::setzen(move |name, args| {
        r.borrow_mut().push((name.to_string(), args.clone()));
        match antworten.iter().find(|(n, _)| *n == name) {
            Some((_, v)) => v.clone(),
            None => json!({ "ok": false, "code": "werkzeug_nicht_freigegeben", "message": "Nicht freigegeben.",
                "next": "Ein Mensch gibt es am PC frei." }),
        }
    });
    rufe
}

fn ok(v: Value) -> Value {
    json!({ "ok": true, "ergebnis": v })
}

fn bereit(ja: bool) -> Value {
    ok(json!({ "bereit": ja, "yt_dlp": ja, "ffmpeg": false, "notaus": false,
        "hinweis": if ja { "Bereit." } else { "yt-dlp fehlt. Lade es in Jihad unter „Was fehlt“." } }))
}

fn lauf(id: &str, zustand: &str) -> Value {
    let ergebnis = match zustand {
        "fertig" => json!({ "datei": "Ein Video [abc].mp4", "groesse_bytes": 5_242_880, "sha256": "ab".repeat(32),
            "art": "video", "url": "https://www.example.com/watch?v=abc" }),
        _ => Value::Null,
    };
    json!({ "lauf": id, "zustand": zustand, "fortschritt": 0.42, "meldung": "", "ergebnis": ergebnis,
        "art": "video", "qualitaet": "beste", "url": "https://www.example.com/watch?v=abc" })
}

fn namen(rufe: &Rufe) -> Vec<String> {
    rufe.borrow().iter().map(|(n, _)| n.clone()).collect()
}

fn ansicht(m: &Downloader) -> String {
    m.ansicht().json()
}

fn formular(m: &mut Downloader, knopf: &str, url: &str) {
    let mut werte = Map::new();
    werte.insert("url".into(), json!(url));
    werte.insert("qualitaet".into(), json!("1080"));
    m.ereignis(Ereignis::Formular { id: "adresse".into(), knopf: knopf.into(), werte });
}

fn bietet(m: &mut Downloader, name: &str, args: Value) -> Value {
    let v = ereignis_wie_host(m, json!({ "art": "eingabe", "id": name, "wert": args.to_string() }));
    assert_eq!(v["antwort"]["werkzeug"], name);
    v["antwort"]["wert"].clone()
}

#[test]
fn ki_karte_gueltig() {
    let befunde = ki::pruefen_json(include_str!("../jhmod.json"), Some(include_bytes!("../ki.md")));
    assert!(befunde.is_empty(), "{befunde:?}");
}

#[test]
fn angebote_wie_manifest_und_schnittstelle() {
    let manifest: Value = include_str!("../jhmod.json").parse().unwrap();
    let schnittstelle: Value = include_str!("../schnittstellen/downloader-1.json").parse().unwrap();
    let bietet: Vec<&str> = manifest["bietet"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let werkzeuge: Vec<&str> = manifest["werkzeuge"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(bietet, ANGEBOTE.iter().map(|(n, _)| *n).collect::<Vec<_>>());
    let mut haende: Vec<&str> = Vec::new();
    for (_, h) in ANGEBOTE {
        if !haende.contains(&h) {
            haende.push(h);
        }
    }
    let mut w = werkzeuge.clone();
    w.sort_unstable();
    haende.sort_unstable();
    assert_eq!(w, haende);
    let mut beschrieben: Vec<&str> =
        schnittstelle["werkzeuge"].as_object().unwrap().keys().map(String::as_str).collect();
    let mut b = bietet.clone();
    beschrieben.sort_unstable();
    b.sort_unstable();
    assert_eq!(beschrieben, b);
    assert!(manifest["braucht"].as_array().unwrap().iter().any(|b| b["kennung"] == "yt-dlp" && b["pflicht"] == true));
}

#[test]
fn holen_reicht_nur_bekannte_felder_weiter() {
    let rufe = host(vec![("holen_starten", ok(json!({ "lauf": "l-1", "zustand": "wartet" })))]);
    let mut m = Downloader::neu();
    let a = bietet(
        &mut m,
        "downloader_holen",
        json!({ "url": " https://www.example.com/watch?v=abc ", "art": "audio", "cookies": "geheim", "exec": "x", "probe": true }),
    );
    assert_eq!(a, json!({ "ok": true, "lauf": "l-1", "zustand": "wartet" }));
    let (name, args) = rufe.borrow()[0].clone();
    assert_eq!(name, "holen_starten");
    assert_eq!(args, json!({ "url": "https://www.example.com/watch?v=abc", "art": "audio", "probe": true }));
}

#[test]
fn metadaten_mit_kapitel_und_kurve() {
    let rufe = host(vec![(
        "holen_pruefen",
        ok(
            json!({ "titel": "Ein Video", "dauer_s": 60, "kapitel": [{ "von_ms": 0, "bis_ms": 60000, "titel": "Alles" }],
            "heatmap": [{ "von_ms": 0, "bis_ms": 6000, "wert": 1.0 }], "hinweise": [] }),
        ),
    )]);
    let mut m = Downloader::neu();
    let a = bietet(&mut m, "downloader_metadaten", json!({ "url": "https://www.example.com/watch?v=abc", "x": 1 }));
    assert_eq!(a["ok"], true);
    assert_eq!(a["kapitel"][0]["titel"], "Alles");
    assert_eq!(a["heatmap"][0]["wert"], 1.0);
    assert_eq!(a["hinweise"], json!([]));
    assert_eq!(
        rufe.borrow()[0],
        ("holen_pruefen".to_string(), json!({ "url": "https://www.example.com/watch?v=abc" }))
    );
}

#[test]
fn metadaten_von_altem_host_leer_mit_hinweis() {
    host(vec![("holen_pruefen", ok(json!({ "titel": "Ein Video", "dauer_s": 60 })))]);
    let mut m = Downloader::neu();
    let a = bietet(&mut m, "downloader_metadaten", json!({ "url": "https://www.example.com/watch?v=abc" }));
    assert_eq!(a["kapitel"], json!([]));
    assert_eq!(a["heatmap"], json!([]));
    assert_eq!(a["hinweise"], json!([crate::werkzeuge::HOST_OHNE_METADATEN]));
}

#[test]
fn quelle_liste_reicht_url_und_max() {
    let rufe = host(vec![(
        "holen_liste_quelle",
        ok(json!({ "titel": "Kanal", "anzahl": 1, "abgeschnitten": false, "hinweise": [],
            "eintraege": [{ "kennung": "a", "titel": "A", "dauer_s": 61, "datum": null,
                "datum_etwa": "2026-12-01", "aufrufe": 12000, "url": "https://www.example.com/watch?v=a", "art": "video" }] })),
    )]);
    let mut m = Downloader::neu();
    let a = bietet(
        &mut m,
        "downloader_quelle_liste",
        json!({ "url": "https://www.example.com/@kanal", "max": 5, "cookies": "nein" }),
    );
    assert_eq!(a["eintraege"][0]["kennung"], "a");
    // Aufrufe und ungefähres Datum (Stand 1.2) kommen unverändert durch.
    assert_eq!(a["eintraege"][0]["aufrufe"], 12000);
    assert_eq!(a["eintraege"][0]["datum_etwa"], "2026-12-01");
    assert_eq!(
        rufe.borrow()[0],
        ("holen_liste_quelle".to_string(), json!({ "url": "https://www.example.com/@kanal", "max": 5 }))
    );
    for schlecht in [json!(0), json!("5"), json!(-1), json!(1.5)] {
        let n =
            bietet(&mut m, "downloader_quelle_liste", json!({ "url": "https://www.example.com/@k", "max": schlecht }));
        assert_eq!(n["code"], "angabe_ungueltig", "{n}");
    }
    assert_eq!(rufe.borrow().len(), 1);
}

#[test]
fn ohne_angabe_kein_ruf() {
    let rufe = host(vec![]);
    let mut m = Downloader::neu();
    assert_eq!(bietet(&mut m, "downloader_holen", json!({}))["code"], "angabe_ungueltig");
    assert_eq!(bietet(&mut m, "downloader_abbrechen", json!({}))["code"], "lauf_fehlt");
    let lang = format!("https://www.example.com/{}", "a".repeat(3000));
    assert_eq!(bietet(&mut m, "downloader_pruefen", json!({ "url": lang }))["code"], "angabe_ungueltig");
    assert_eq!(bietet(&mut m, "downloader_loeschen", json!({}))["code"], "werkzeug_unbekannt");
    assert!(rufe.borrow().is_empty());
}

#[test]
fn abweisung_kommt_mit_ausweg_durch() {
    host(vec![(
        "holen_pruefen",
        json!({ "ok": false, "code": "downloader_adresse_abgelehnt", "message": "Nur öffentliche Adressen.",
            "next": "Eine https-Adresse einer Videoseite nehmen." }),
    )]);
    let mut m = Downloader::neu();
    let a = bietet(&mut m, "downloader_pruefen", json!({ "url": "https://127.0.0.1/x" }));
    assert_eq!(a["ok"], false);
    assert_eq!(a["code"], "downloader_adresse_abgelehnt");
    assert_eq!(a["next"], "Eine https-Adresse einer Videoseite nehmen.");
}

#[test]
fn ohne_host_ein_fehler_mit_ausweg() {
    ersatz::entfernen();
    let mut m = Downloader::neu();
    let a = bietet(&mut m, "downloader_liste", json!({}));
    assert_eq!(a["code"], "host_fehler");
    assert!(a["next"].as_str().unwrap().contains("downloader_liste"));
}

#[test]
fn nicht_bereit_zeigt_den_weg() {
    host(vec![("holen_bereit", bereit(false)), ("holen_liste", ok(json!({ "laeufe": [] })))]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Start);
    let v = ansicht(&m);
    assert!(v.contains("yt-dlp fehlt"), "{v}");
    assert!(v.contains("Noch einmal prüfen"));
    assert!(v.contains("Noch nichts geholt"));
}

#[test]
fn ohne_freigabe_sagt_die_ansicht_warum() {
    host(vec![]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Start);
    let v = ansicht(&m);
    assert!(v.contains("Ein Mensch gibt es am PC frei."), "{v}");
}

#[test]
fn leere_adresse_antwortet_ohne_ruf() {
    let rufe = host(vec![]);
    let mut m = Downloader::neu();
    formular(&mut m, "video", "  ");
    assert!(ansicht(&m).contains("Trag zuerst die Adresse"));
    formular(&mut m, "pruefen", "");
    assert!(rufe.borrow().is_empty());
}

#[test]
fn pruefen_zeigt_die_angaben() {
    host(vec![(
        "holen_pruefen",
        ok(json!({ "titel": "Ein Video", "quelle": "Youtube", "kanal": "Ein Kanal", "dauer_s": 3725, "live": false,
            "hoechste_hoehe": 1080 })),
    )]);
    let mut m = Downloader::neu();
    formular(&mut m, "pruefen", "https://www.example.com/watch?v=abc");
    let v = ansicht(&m);
    for t in ["Geprüft: „Ein Video“", "Youtube", "1:02:05", "1080p"] {
        assert!(v.contains(t), "{t} fehlt in {v}");
    }
    host(vec![(
        "holen_pruefen",
        ok(json!({ "titel": "Ein Video", "dauer_s": 300, "kapitel": [{ "von_ms": 0, "bis_ms": 1, "titel": "a" }],
            "heatmap": [{ "von_ms": 0, "bis_ms": 6000, "wert": 0.2 }, { "von_ms": 125000, "bis_ms": 131000, "wert": 1.0 }] })),
    )]);
    formular(&mut m, "pruefen", "https://www.example.com/watch?v=abc");
    let v = ansicht(&m);
    for t in ["Kapitel", "Spitze bei 2:05"] {
        assert!(v.contains(t), "{t} fehlt in {v}");
    }
}

#[test]
fn holen_zeigt_den_auftrag_und_abbrechen() {
    let rufe = host(vec![
        ("holen_starten", ok(json!({ "lauf": "l-7", "zustand": "wartet" }))),
        ("holen_liste", ok(json!({ "laeufe": [lauf("l-7", "laeuft")] }))),
    ]);
    let mut m = Downloader::neu();
    formular(&mut m, "video", "https://www.example.com/watch?v=abc");
    let v = ansicht(&m);
    assert!(v.contains("Auftrag l-7"), "{v}");
    assert!(v.contains("42 %"));
    assert!(v.contains("abbrechen:l-7"));
    let (_, args) = rufe.borrow()[0].clone();
    assert_eq!(args, json!({ "url": "https://www.example.com/watch?v=abc", "art": "video", "qualitaet": "1080" }));
    // Solange etwas lädt, liest jeder Takt den Stand neu.
    m.ereignis(Ereignis::Takt);
    assert_eq!(namen(&rufe).iter().filter(|n| *n == "holen_liste").count(), 2);
}

#[test]
fn doppelt_holen_sagt_es_freundlich() {
    host(vec![
        (
            "holen_starten",
            json!({ "ok": false, "code": "downloader_lauf_laeuft", "message": "Läuft schon.", "next": "Auftrag l-2 verfolgen." }),
        ),
        ("holen_liste", ok(json!({ "laeufe": [lauf("l-2", "laeuft")] }))),
    ]);
    let mut m = Downloader::neu();
    formular(&mut m, "audio", "https://www.example.com/watch?v=abc");
    assert!(ansicht(&m).contains("Diese Adresse wird schon geholt. Auftrag l-2 verfolgen."));
}

#[test]
fn abbrechen_meldet_was_geschah() {
    host(vec![
        ("holen_abbrechen", ok(lauf("l-1", "fertig"))),
        ("holen_liste", ok(json!({ "laeufe": [lauf("l-1", "fertig")] }))),
    ]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Knopf { id: "abbrechen:l-1".into() });
    let v = ansicht(&m);
    assert!(v.contains("war schon zu Ende"), "{v}");
    assert!(v.contains("Ein Video [abc].mp4"));
    assert!(v.contains("5,0 MB"));
    assert!(!v.contains("abbrechen:l-1"), "fertig hat keinen Abbrechen-Knopf");

    host(vec![("holen_abbrechen", ok(lauf("l-1", "abgebrochen"))), ("holen_liste", ok(json!({ "laeufe": [] })))]);
    m.ereignis(Ereignis::Knopf { id: "abbrechen:l-1".into() });
    assert!(ansicht(&m).contains("Auftrag l-1 ist abgebrochen."));
}

#[test]
fn jeder_knopf_antwortet() {
    host(vec![("holen_bereit", bereit(true)), ("holen_liste", ok(json!({ "laeufe": [] })))]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Knopf { id: "auffrischen".into() });
    assert!(ansicht(&m).contains("Neu geladen."));
    m.ereignis(Ereignis::Knopf { id: "gibt-es-nicht".into() });
    assert!(ansicht(&m).contains("älteren Stand"));
    m.ereignis(Ereignis::Knopf { id: "abbrechen:".into() });
    assert!(ansicht(&m).contains("älteren Stand"));
}

#[test]
fn meldung_verschwindet_wenn_nichts_laeuft() {
    host(vec![("holen_bereit", bereit(true)), ("holen_liste", ok(json!({ "laeufe": [] })))]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Knopf { id: "auffrischen".into() });
    for _ in 0..10 {
        m.ereignis(Ereignis::Takt);
    }
    assert!(!ansicht(&m).contains("Neu geladen."));
}

#[test]
fn keine_id_doppelt() {
    host(vec![("holen_bereit", bereit(false)), ("holen_liste", ok(json!({ "laeufe": [lauf("l-1", "laeuft")] })))]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Start);
    let v = ansicht(&m);
    for id in ["auffrischen", "bereit_pruefen", "abbrechen:l-1", "adresse"] {
        assert_eq!(v.matches(&format!("\"id\":\"{id}\"")).count(), 1, "{id} in {v}");
    }
    m.ereignis(Ereignis::Knopf { id: "bereit_pruefen".into() });
    assert!(ansicht(&m).contains("yt-dlp fehlt"));
}

// ---- Ansicht 11: Baukasten ----

fn schirm(m: &mut Downloader, fassung: u32) {
    m.ereignis(Ereignis::aus_json(json!({ "art": "schirm", "ansicht": fassung })));
}

fn oberflaeche(m: &Downloader) -> Value {
    let v = jhmod_modul::baukasten::__wert(m);
    assert!(v["ansicht"].as_u64().unwrap() >= 11, "{v}");
    v
}

fn tabelle(v: &Value) -> Value {
    v["inhalt"].as_array().unwrap().iter().find(|e| e["id"] == "auftraege").expect("tabelle").clone()
}

#[test]
fn ohne_schirm_11_bleibt_die_ansicht() {
    host(vec![("holen_bereit", bereit(true)), ("holen_liste", ok(json!({ "laeufe": [lauf("l-1", "fertig")] })))]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Start);
    schirm(&mut m, 10);
    assert!(m.oberflaeche().is_none());
    assert!(jhmod_modul::baukasten::__wert(&m).to_string().contains("lauf:l-1"), "Kacheln wie bisher");
}

#[test]
fn baukasten_auftraege_als_tabelle_mit_fortschritt_und_abbrechen() {
    host(vec![
        ("holen_bereit", bereit(true)),
        ("holen_liste", ok(json!({ "laeufe": [lauf("l-7", "laeuft"), lauf("l-1", "fertig")] }))),
    ]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Start);
    schirm(&mut m, 11);
    let v = oberflaeche(&m);
    assert_eq!(v["kopf"]["titel"], "Downloader");
    assert_eq!(v["kopf"]["aktionen"][0]["id"], "auffrischen");
    assert_eq!(v["kopf"]["abzeichen"][0]["text"], "Bereit, ohne ffmpeg");
    let t = tabelle(&v);
    assert_eq!(t["zeilen"][0]["id"], "l-7");
    assert_eq!(t["zeilen"][0]["zellen"][2]["text"], "Lädt, 42 %");
    assert_eq!(t["zeilen"][0]["aktionen"][0]["id"], "abbrechen:l-7");
    assert_eq!(t["zeilen"][0]["aktionen"][0]["stil"], "gefahr");
    assert!(t["zeilen"][1]["aktionen"].as_array().is_none_or(|a| a.is_empty()), "Fertiges bricht man nicht ab");
    assert_eq!(t["zeilen"][1]["zellen"][3]["text"], "5,0 MB");
    assert!(v["inhalt"].as_array().unwrap().iter().any(|e| e["art"] == "fortschritt"), "Fortschritt der offenen");
    assert!(!v.to_string().contains("lauf:l-"), "keine Kacheln mehr");
}

#[test]
fn baukasten_leer_und_toasts_mit_neuer_kennung() {
    host(vec![("holen_bereit", bereit(false)), ("holen_liste", ok(json!({ "laeufe": [] })))]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Start);
    schirm(&mut m, 11);
    let v = oberflaeche(&m);
    assert_eq!(v["kopf"]["abzeichen"][0]["text"], "Nicht bereit");
    assert_eq!(tabelle(&v)["leer"]["titel"], "Noch nichts geholt");
    m.ereignis(Ereignis::Knopf { id: "auffrischen".into() });
    let erste = oberflaeche(&m)["meldungen"][0].clone();
    assert_eq!(erste["ton"], "ok");
    assert!(erste.get("bleibt").is_none(), "eine Erfolgsmeldung verschwindet von selbst: {erste}");
    m.ereignis(Ereignis::Knopf { id: "auffrischen".into() });
    let zweite = oberflaeche(&m)["meldungen"][0]["id"].clone();
    assert_ne!(erste["id"], zweite, "derselbe Satz nach neuem Klick zeigt sich neu");
    // Für die Prüfung der Shell von Jihad (engine/jhmod/display/shell/ansicht.mjs pruefen()).
    if let Ok(p) = std::env::var("DOWNLOADER_OBERFLAECHE") {
        std::fs::write(p, Value::Array(vec![oberflaeche(&m)]).to_string()).unwrap();
    }
}

fn widget_wert(m: &Downloader, g: jhmod_modul::widget::Groesse) -> Value {
    m.widget(g).expect("Widget").wert()
}

#[test]
fn widget_liest_nur_und_zeigt_was_laedt() {
    use jhmod_modul::widget::Groesse;
    let rufe = host(vec![
        ("holen_bereit", bereit(true)),
        ("holen_liste", ok(json!({ "laeufe": [lauf("l1", "laeuft"), lauf("l2", "fertig")] }))),
    ]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Anderes(json!({ "art": "widget", "groesse": "2x2" })));
    assert_eq!(namen(&rufe), ["holen_bereit", "holen_liste"]);
    for g in Groesse::ALLE {
        let w = widget_wert(&m, g);
        assert_eq!(w["widget"]["groesse"], g.name(), "{w}");
        let n = w["inhalt"].as_array().unwrap().len();
        assert!(n >= 1 && n <= g.elemente_max(), "{g:?}: {n} Elemente");
        assert!(w.to_string().contains("1 Download läuft"), "{w}");
    }
    assert!(widget_wert(&m, Groesse::Klein).to_string().contains("42 %"));
    assert!(widget_wert(&m, Groesse::Gross).to_string().contains("w-lauf:l1"));
    // Die Widget-Sitzung bricht nichts ab und startet nichts, auch nicht auf einen Knopf.
    m.ereignis(Ereignis::Knopf { id: "abbrechen:l1".into() });
    m.ereignis(Ereignis::Takt);
    assert_eq!(namen(&rufe), ["holen_bereit", "holen_liste"]);
}

#[test]
fn widget_zeigt_den_satz_des_hosts_wenn_nicht_bereit() {
    use jhmod_modul::widget::Groesse;
    host(vec![("holen_bereit", bereit(false)), ("holen_liste", ok(json!({ "laeufe": [] })))]);
    let mut m = Downloader::neu();
    m.ereignis(Ereignis::Anderes(json!({ "art": "widget", "groesse": "1x1" })));
    let w = widget_wert(&m, Groesse::Klein).to_string();
    assert!(w.contains("yt-dlp fehlt"), "{w}");
}

#[test]
fn livestream_wird_nicht_zum_holen_angeboten() {
    host(vec![("holen_pruefen", ok(json!({ "titel": "Gerade live", "live": true })))]);
    let mut m = Downloader::neu();
    formular(&mut m, "pruefen", "https://www.example.com/watch?v=abc");
    let v = ansicht(&m);
    assert!(v.contains("Live: geht nicht") && v.contains("„Gerade live“ ist ein Livestream."), "{v}");
    assert!(!v.contains("Du kannst es jetzt holen"), "{v}");
}
