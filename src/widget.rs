//! Das Widget des Downloaders auf dem Desktop des Hosts (Ansicht 13): was gerade lädt und was zuletzt fertig wurde.
//!
//! Die Widget-Sitzung ist eine zweite Instanz neben der großen Ansicht. Sie liest nur (`holen_bereit`, `holen_liste`)
//! und startet oder bricht nichts ab: das tun die große Ansicht, andere Module und die KI. Knöpfe hat das Widget darum
//! keine; ein Klick darauf öffnet beim Host den Downloader.
use jhmod_modul::ansicht::{marke, text, Kachel, Ton};
use jhmod_modul::widget::{Groesse, Widget};
use jhmod_modul::Value;

use crate::{kurz, offen, Downloader};

/// Zeichen für einen Titel im Widget: weniger als in der großen Ansicht.
const TITEL_ZEICHEN: usize = 48;

fn titel(l: &Value) -> String {
    let e = &l["ergebnis"];
    let t = e["datei"].as_str().or(l["url"].as_str()).or(l["lauf"].as_str()).unwrap_or("?");
    kurz(t, TITEL_ZEICHEN)
}

fn prozent(l: &Value) -> Option<u64> {
    l["fortschritt"].as_f64().map(|f| (f.clamp(0.0, 1.0) * 100.0).round() as u64)
}

pub fn widget(m: &Downloader, g: Groesse) -> Widget {
    let mut w = Widget::neu(g, "Downloader");
    // Nicht bereit (Freigabe fehlt, yt-dlp fehlt, Not-Aus): das zuerst, mit dem Satz des Hosts.
    let bereit = match &m.bereit {
        Ok(b) if b["bereit"] == true => true,
        Ok(b) => {
            let t = b["hinweis"].as_str().unwrap_or("Der Downloader ist noch nicht bereit.");
            w = w.mit(text(kurz(t, 200), Ton::Warnung));
            false
        }
        Err(n) => {
            w = w.mit(text(kurz(&n.satz(), 200), Ton::Warnung));
            false
        }
    };
    if let Some(n) = &m.laeufe_nein {
        if bereit {
            w = w.mit(text(kurz(&format!("Die Aufträge lassen sich nicht lesen: {}", n.satz()), 200), Ton::Warnung));
        }
        return w;
    }
    let laufend: Vec<&Value> = m.laeufe.iter().filter(|l| offen(l)).collect();
    let fertig: Vec<&Value> = m.laeufe.iter().filter(|l| l["zustand"] == "fertig").collect();
    w = w.mit(match laufend.len() {
        0 if bereit => text("Nichts lädt gerade", Ton::Gedaempft),
        0 => marke("nichts lädt", Ton::Gedaempft),
        1 => text("1 Download läuft", Ton::Info),
        n => text(format!("{n} Downloads laufen"), Ton::Info),
    });
    match g {
        Groesse::Klein => {
            if let Some(p) = laufend.first().and_then(|l| prozent(l)) {
                w = w.mit(marke(format!("{p} %"), Ton::Info));
            } else if !fertig.is_empty() {
                w = w.mit(marke(format!("{} fertig", fertig.len()), Ton::Ok));
            }
        }
        Groesse::Breit => {
            for l in laufend.iter().take(2) {
                let p = prozent(l).map(|p| format!(" – {p} %")).unwrap_or_default();
                w = w.mit(marke(format!("{}{p}", titel(l)), Ton::Normal));
            }
            if laufend.is_empty() {
                if let Some(l) = fertig.first() {
                    w = w.mit(marke(format!("Fertig: {}", titel(l)), Ton::Ok));
                }
            }
        }
        Groesse::Gross => {
            for l in laufend.iter().take(3) {
                let id = l["lauf"].as_str().unwrap_or("?");
                let mut fakten =
                    vec![("Art".to_string(), if l["art"] == "audio" { "Nur Ton" } else { "Video" }.to_string())];
                if let Some(p) = prozent(l) {
                    fakten.push(("Fortschritt".into(), format!("{p} %")));
                }
                w = w.mit(
                    Kachel {
                        id: format!("w-lauf:{id}"),
                        titel: titel(l),
                        marken: vec![marke(if l["zustand"] == "wartet" { "Wartet" } else { "Lädt" }, Ton::Info)],
                        fakten,
                        ..Kachel::default()
                    }
                    .wert(),
                );
            }
            for l in fertig.iter().take(3usize.saturating_sub(laufend.len().min(3)).max(1)) {
                w = w.mit(marke(format!("Fertig: {}", titel(l)), Ton::Ok));
            }
        }
    }
    w
}
