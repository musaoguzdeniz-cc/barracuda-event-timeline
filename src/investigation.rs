use crate::events::{Event, Kind, TimelineData};
use crate::explanation;
use chrono::{Duration, Local};
use std::fmt::Write;

pub fn boot_choices(data: &TimelineData) -> Vec<usize> {
    data.events
        .iter()
        .enumerate()
        .filter_map(|(index, event)| {
            if !event.boot_marker() {
                return None;
            }
            let priority = |event: &Event| {
                if event.from("Microsoft-Windows-Kernel-General") {
                    0
                } else if event.id == 6005 {
                    1
                } else if event.id == 41 {
                    2
                } else {
                    3
                }
            };
            let rank = priority(event);
            let nearby = data
                .events
                .partition_point(|other| other.time < event.time - Duration::minutes(2));
            let duplicate = data.events[nearby..]
                .iter()
                .take_while(|other| other.time <= event.time + Duration::minutes(2))
                .any(|other| {
                    other.boot_marker()
                        && other.computer.eq_ignore_ascii_case(&event.computer)
                        && priority(other) < rank
                });
            (!duplicate).then_some(index)
        })
        .collect()
}

pub fn evidence(data: &TimelineData, boots: &[usize], anchor: usize) -> Vec<usize> {
    let boot = &data.events[anchor];
    let same_host = |other: &Event| other.computer.eq_ignore_ascii_case(&boot.computer);
    let previous = boots
        .iter()
        .copied()
        .rev()
        .find(|&i| i < anchor && same_host(&data.events[i]));
    let next = boots
        .iter()
        .copied()
        .find(|&i| i > anchor && same_host(&data.events[i]));
    let start = data
        .events
        .partition_point(|event| event.time < boot.time - Duration::minutes(30))
        .max(previous.map_or(0, |i| i + 1));
    let end = data
        .events
        .partition_point(|event| event.time <= boot.time + Duration::minutes(30))
        .min(next.unwrap_or(data.events.len()));
    (start..end)
        .filter(|&i| same_host(&data.events[i]) && data.events[i].kind() != Kind::Other)
        .collect()
}

pub fn assessment(data: &TimelineData, rows: &[usize], anchor: usize) -> &'static str {
    let boot = &data.events[anchor];
    let unexpected = rows.iter().any(|&index| {
        let event = &data.events[index];
        (event.time - boot.time).abs() <= Duration::minutes(5)
            && ((event.from("Microsoft-Windows-Kernel-Power") && event.id == 41)
                || (event.from("EventLog") && event.id == 6008))
    });
    let requested = rows.iter().any(|&index| {
        let event = &data.events[index];
        event.time <= boot.time && event.from("User32") && event.id == 1074
    });
    match (unexpected, requested) {
        (true, true) => "Beklenmeyen kapanma işareti ve önceki bir kapanma isteği bulundu.",
        (true, false) => "Beklenmeyen kapanma işareti bulundu.",
        (false, true) => "Açılıştan önce bir kapanma veya yeniden başlatma isteği bulundu.",
        (false, false) => "Bu zaman aralığında doğrudan kapanma kanıtı bulunamadı.",
    }
}

fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn html(data: &TimelineData, rows: &[usize], masked: bool) -> String {
    let mut html = String::from(
        "<!doctype html><html lang=\"tr\"><meta charset=\"utf-8\"><title>Windows olay raporu</title><style>body{font:16px system-ui;margin:2rem;max-width:75rem}article{border-top:1px solid #aaa;padding:1rem 0}pre{white-space:pre-wrap;overflow-wrap:anywhere}</style><h1>Windows olay raporu</h1>",
    );
    if masked {
        html.push_str("<p>Bilgisayar ve kullanıcı bilgileri için maskeleme açık. Rapor yalnızca olay kimliği, zaman ve genel açıklamaları içerir.</p>");
    }
    for &index in rows {
        let event = &data.events[index];
        let note = explanation::for_event(event);
        let _ = write!(
            html,
            "<article><h2>{} · {}</h2><p>{} · {}</p>",
            event.id,
            note.as_ref()
                .map_or(event.kind().label(), |note| note.title),
            event
                .time
                .with_timezone(&Local)
                .format("%d.%m.%Y %H:%M:%S %:z"),
            event.level_label()
        );
        if let Some(note) = note {
            let _ = write!(html, "<p>{}</p>", escaped(note.meaning));
            if let Some(status) = explanation::driver_status(event) {
                let _ = write!(html, "<pre>{}</pre>", escaped(&status));
            }
            if !note.check.is_empty() {
                let _ = write!(html, "<p>{}</p>", escaped(note.check));
            }
        }
        if !masked {
            let _ = write!(
                html,
                "<p>{} · {} · {}</p><pre>{}</pre>",
                escaped(&event.computer),
                escaped(&event.provider),
                escaped(&event.channel),
                escaped(&event.message)
            );
        }
        html.push_str("</article>");
    }
    html.push_str("</html>");
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn event(computer: &str, provider: &str, id: u32, minute: u32) -> Event {
        Event {
            time: Utc.with_ymd_and_hms(2026, 11, 13, 12, minute, 0).unwrap(),
            computer: computer.into(),
            provider: provider.into(),
            id,
            channel: "System".into(),
            record: None,
            level: Some(2),
            source: "fixture.evtx".into(),
            message: "ALICE <script> & host".into(),
            xml: "<Event/>".into(),
            clipped: false,
        }
    }

    #[test]
    fn investigation_links_one_host_and_masked_report_excludes_raw_fields() {
        let mut data = TimelineData {
            events: vec![
                event("private-host", "Service Control Manager", 7031, 5),
                event("different-host", "Application Error", 1000, 6),
                event("private-host", "User32", 1074, 7),
                event("private-host", "Microsoft-Windows-Kernel-General", 12, 8),
                event("private-host", "Microsoft-Windows-Kernel-Power", 41, 9),
                event("private-host", "EventLog", 6005, 9),
                event("private-host", "Microsoft-Windows-Kernel-General", 12, 18),
            ],
            ..TimelineData::default()
        };
        data.organize();
        let boots = boot_choices(&data);
        assert_eq!(boots, [3, 6]);
        let rows = evidence(&data, &boots, boots[0]);
        assert_eq!(rows, [0, 2, 3, 4, 5]);
        assert!(assessment(&data, &rows, boots[0]).contains("kapanma isteği"));
        let masked = html(&data, &rows, true);
        assert!(masked.contains("Windows düzgün kapanmadan yeniden başladı"));
        assert!(!masked.contains("private-host") && !masked.contains("ALICE"));
        let original = html(&data, &rows, false);
        assert!(original.contains("ALICE &lt;script&gt; &amp; host"));
        assert!(!original.contains("<script>"));
    }
}
