use crate::events::Event;
use xml::reader::{EventReader, XmlEvent};

type FieldLabels = &'static [(&'static str, &'static str)];

pub struct Explanation {
    pub title: &'static str,
    pub meaning: &'static str,
    pub check: &'static str,
    labels: FieldLabels,
}

const UPDATE: FieldLabels = &[("updateTitle", "Güncelleme")];
const SERVICE: FieldLabels = &[("param1", "Hizmet")];
const FAILED_DRIVER_ENTRY: u32 = 0xC0000365;
const FAILED_DRIVER_ENTRY_EXPLANATION: &str = "0xC0000365 (STATUS_FAILED_DRIVER_ENTRY) · Sürücünün başlatma çağrısı başarısız olduğu için Windows sürücüyü bu denemede yükleyemedi.";
const WUDFRD_CONTEXT: &str = "WUDFRd, Windows’un kullanıcı modu sürücülerini çalıştırmasına yardımcı olur. Açılış sırasında gerekli hizmet henüz hazır değilse Windows aygıtı başlatmayı yeniden deneyebilir.";

pub fn for_event(event: &Event) -> Option<Explanation> {
    let provider = event.provider.to_ascii_lowercase();
    let (title, meaning, check, labels): (_, _, _, FieldLabels) = match (
        provider.as_str(),
        event.id,
    ) {
        ("service control manager", 7040) => (
            "Hizmetin başlatma türü değişti",
            "Windows bir hizmetin hangi koşulda başlatılacağını belirleyen ayarı değiştirdi. Bu kayıt değişiklik anındaki ayarı gösterir.",
            "Değişiklik beklenmedikse aynı saatlerdeki güncelleme, kurulum ve ilke kayıtlarına bak.",
            &[
                ("param1", "Hizmet"),
                ("param4", "Hizmetin kısa adı"),
                ("param2", "Önceki başlatma türü"),
                ("param3", "Yeni başlatma türü"),
            ],
        ),
        ("service control manager", 7045) => (
            "Yeni bir hizmet kaydedildi",
            "Bir uygulama, sürücü paketi veya yönetim işlemi Windows’a yeni bir hizmet ekledi.",
            "Hizmet beklenmedikse dosya yolunu ve aynı saatteki kurulum kayıtlarını kontrol et.",
            &[
                ("ServiceName", "Hizmet"),
                ("ImagePath", "Çalıştırma yolu"),
                ("ServiceType", "Hizmet türü"),
                ("StartType", "Başlatma türü"),
                ("AccountName", "Hizmet hesabı"),
            ],
        ),
        ("service control manager", 7000) => (
            "Hizmet başlatılamadı",
            "Hizmet Denetim Yöneticisi belirtilen hizmeti başlatamadı.",
            "Windows mesajındaki hata ayrıntısını ve hizmetin bağımlılıklarını kontrol et.",
            SERVICE,
        ),
        ("service control manager", 7001) => (
            "Hizmetin bağımlılığı başlatılamadı",
            "Hizmetin çalışabilmesi için gereken başka bir hizmet başlatılamadı.",
            "Önce bağımlı olunan hizmete ait hata kaydını bul.",
            &[("param1", "Hizmet"), ("param2", "Bağımlı olunan hizmet")],
        ),
        ("service control manager", 7009 | 7011) => (
            "Hizmet yanıtı zaman aşımına uğradı",
            "Windows hizmetin bağlanmasını veya bir isteğe yanıt vermesini belirli bir süre bekledi.",
            "Olay tekrarlanıyorsa aynı hizmetin başlatma ve çökme kayıtlarına bak.",
            &[("param2", "Hizmet"), ("param1", "Bekleme süresi (ms)")],
        ),
        ("service control manager", 7023) => (
            "Hizmet bir hatayla durdu",
            "Windows, hizmetin hata bildirerek sonlandığını kaydetti.",
            "Windows mesajındaki hata ayrıntısını ve hizmetin kendi günlüğünü incele.",
            SERVICE,
        ),
        ("service control manager", 7031 | 7034) => (
            "Hizmet beklenmedik şekilde durdu",
            "Windows, çalışmakta olan hizmetin beklenmedik şekilde sonlandığını kaydetti.",
            "Aynı saatteki Uygulama Hatası (1000) ve hata raporu (1001) kayıtlarında hizmetin çalıştırılabilir dosyasını ara.",
            &[("param1", "Hizmet"), ("param2", "Sonlanma sayısı")],
        ),
        ("user32", 1074) => (
            "Kapatma veya yeniden başlatma istendi",
            "Bir işlem Windows’a kapatma veya yeniden başlatma isteği gönderdi.",
            "İşlemi, hesabı ve bildirilen nedeni birlikte incele. Kapanmanın devamını görmek için Kernel-General 13 ve sonraki açılış kayıtlarına bak.",
            &[
                ("param1", "İsteği gönderen işlem"),
                ("param7", "İşlemin kullandığı hesap"),
                ("param5", "İşlem türü"),
                ("param3", "Bildirilen neden"),
                ("param4", "Neden kodu"),
                ("param6", "Açıklama"),
            ],
        ),
        ("microsoft-windows-kernel-power", 41) => (
            "Windows düzgün kapanmadan yeniden başladı",
            "Windows açılışta önceki oturumun düzgün kapanmadığını tespit etti. Olası nedenler arasında durma hatası, sistem kilitlenmesi ve güç kaybı bulunur.",
            "Durma hatası kodu sıfırdan farklıysa System günlüğündeki hata raporunu (1001) ve varsa bellek dökümünü incele. Kod sıfırsa kapanmadan hemen önceki olaylara bak.",
            &[("BugcheckCode", "Durma hatası kodu")],
        ),
        ("eventlog", 6008) => (
            "Önceki kapanma beklenmedikti",
            "Olay Günlüğü hizmeti önceki kapanmanın beklenmedik olduğunu kaydetti. Olayın yazıldığı zaman ile önceki kapanmanın zamanı farklı olabilir.",
            "Windows mesajındaki önceki kapanma saatinden hemen önceki System ve Application kayıtlarını incele.",
            &[
                ("Alan 1", "Önceki kapanma saati"),
                ("Alan 2", "Önceki kapanma tarihi"),
            ],
        ),
        ("microsoft-windows-kernel-general", 12) => (
            "Windows açıldı",
            "Windows işletim sisteminin başlatılmasını kaydetti.",
            "",
            &[],
        ),
        ("microsoft-windows-kernel-general", 13) => (
            "Windows kapanıyor",
            "Windows işletim sisteminin kapanma aşamasına girdiğini kaydetti.",
            "Kapanmayı başlatan işlemi görmek için aynı saatlerdeki User32 1074 kaydına bak.",
            &[],
        ),
        ("eventlog", 6005) => (
            "Olay Günlüğü hizmeti başladı",
            "Windows Olay Günlüğü hizmeti çalışmaya başladı. Açılış zamanını doğrulamak için Kernel-General 12 kaydıyla birlikte okunabilir.",
            "",
            &[],
        ),
        ("eventlog", 6006) => (
            "Olay Günlüğü hizmeti durdu",
            "Windows Olay Günlüğü hizmeti durduruldu. Bu olay düzenli kapanma sırasında görülebilir.",
            "",
            &[],
        ),
        ("microsoft-windows-wer-systemerrorreporting", 1001) => (
            "Sistem durma hatası raporlandı",
            "Windows, bir durma hatasının ardından yeniden başlatıldığını raporladı.",
            "Hata kodunu ve varsa bellek dökümü yolunu incele. Döküm, hatanın nedenini araştırmak için kullanılabilir.",
            &[
                ("param1", "Durma hatası bilgileri"),
                ("param2", "Döküm dosyası"),
                ("param3", "Rapor kimliği"),
            ],
        ),
        ("application error", 1000) => (
            "Uygulama çöktü",
            "Windows çöken işlemi, hata kaydındaki modülü ve istisna kodunu kaydetti. Modül adı, hatanın görüldüğü yeri anlamaya yardımcı olur.",
            "Aynı uygulama ve modülle tekrarlayan kayıtları ara. Windows Error Reporting 1001 kaydı ve varsa döküm ek bağlam sağlayabilir.",
            &[
                ("AppName", "Çöken uygulama"),
                ("AppVersion", "Uygulama sürümü"),
                ("ModuleName", "Hatanın kaydedildiği modül"),
                ("ModuleVersion", "Modül sürümü"),
                ("ExceptionCode", "İstisna kodu"),
                ("AppPath", "Uygulama yolu"),
                ("ModulePath", "Modül yolu"),
                ("IntegratorReportId", "Rapor kimliği"),
            ],
        ),
        ("application hang", 1002) => (
            "Uygulama yanıt vermedi",
            "Windows uygulamanın yanıt vermeyi bıraktığını kaydetti.",
            "Uygulama aynı işlem sırasında tekrar takılıyorsa uygulamanın kendi günlüğüne ve Windows sorun geçmişine bak.",
            &[
                ("AppName", "Uygulama"),
                ("AppVersion", "Uygulama sürümü"),
                ("ExeFileName", "Uygulama yolu"),
                ("HangType", "Takılma türü"),
            ],
        ),
        ("windows error reporting", 1001) => (
            "Windows hata raporu oluşturdu",
            "Windows Hata Bildirimi bir sorun için tanılama kaydı oluşturdu. Olay türü raporun hangi sorunla ilgili olduğunu gösterir.",
            "Rapor türünü ve rapor kimliğini, aynı saatlerdeki uygulama hatası veya yanıtsızlık kaydıyla karşılaştır.",
            &[
                ("EventName", "Rapor türü"),
                ("ReportId", "Rapor kimliği"),
                ("Bucket", "Hata grubu"),
            ],
        ),
        (".net runtime", 1026) => (
            ".NET çalışma zamanı hatası",
            ".NET çalışma zamanı bir uygulama hatası kaydetti. İstisna ve varsa çağrı zinciri Windows mesajında yer alır.",
            "Uygulamanın adını ve istisna türünü, aynı saatlerdeki Application Error 1000 kaydıyla karşılaştır.",
            &[("Alan 1", "İstisna ayrıntıları")],
        ),
        ("microsoft-windows-windowsupdateclient", 19) => (
            "Güncelleme başarıyla yüklendi",
            "Windows Update belirtilen paketin kurulumunu başarıyla tamamladığını bildirdi.",
            "",
            UPDATE,
        ),
        ("microsoft-windows-windowsupdateclient", 20) => (
            "Güncelleme yüklenemedi",
            "Windows Update belirtilen paketi yüklerken hata bildirdi.",
            "Güncelleme adını ve hata kodunu Güncelleştirme Geçmişi ile karşılaştır. Aynı paket için sonraki denemelere de bak.",
            &[("updateTitle", "Güncelleme"), ("errorCode", "Hata kodu")],
        ),
        ("microsoft-windows-windowsupdateclient", 43) => (
            "Güncelleme yüklemesi başladı",
            "Windows Update paketin kurulumuna başladı.",
            "Kurulum sonucunu görmek için aynı paketin 19 veya 20 numaralı olaylarına bak.",
            UPDATE,
        ),
        ("microsoft-windows-windowsupdateclient", 44) => (
            "Güncelleme indirmesi başladı",
            "Windows Update bir paketi indirmeye başladı.",
            "",
            UPDATE,
        ),
        ("microsoft-windows-distributedcom", 10010) => (
            "DCOM bileşeni zamanında kaydolmadı",
            "Windows, bir DCOM sunucusunun beklenen süre içinde kaydolmadığını bildirdi.",
            "Bir uygulama açılmıyor veya olay düzenli tekrarlanıyorsa aynı saatteki uygulama ve hizmet hatalarını incele.",
            &[("param1", "Bileşen kimliği")],
        ),
        ("microsoft-windows-kernel-pnp", 219) => (
            "Aygıt sürücüsü yüklenemedi",
            "Windows, belirtilen aygıt için sürücüyü bu denemede yükleyemedi.",
            "Aygıt çalışmıyorsa veya uyarı tekrarlanıyorsa Aygıt Yöneticisi’ndeki durumu ve aynı aygıta ait diğer olayları incele.",
            &[
                ("DriverName", "Aygıt kimliği"),
                ("FailureName", "Sürücü"),
                ("Status", "Durum kodu"),
            ],
        ),
        ("microsoft-windows-wlan-autoconfig", 10002) => (
            "Kablosuz ağ modülü durdu",
            "WLAN Otomatik Yapılandırma hizmeti kablosuz ağ sürücüsünün genişletilebilirlik modülünün durduğunu kaydetti.",
            "Olay bağlantı kopmasıyla aynı zamana denk geliyorsa diğer WLAN kayıtlarına bak.",
            &[("ExtensibleModulePath", "Modül yolu")],
        ),
        ("e1dnexpress", 27) => (
            "Ethernet bağlantısı kesildi",
            "Intel Ethernet sürücüsü fiziksel ağ bağlantısının kesildiğini kaydetti.",
            "Olay bilgisayar çalışırken tekrarlanıyorsa ağ kablosunu ve bağlı olduğu ağ portunu kontrol et.",
            &[],
        ),
        _ => return None,
    };
    Some(Explanation {
        title,
        meaning,
        check,
        labels,
    })
}

pub fn sections(event: &Event, note: Option<&Explanation>) -> Vec<(&'static str, String)> {
    let fields = read_fields(&event.xml);
    let mut sections = Vec::new();
    if let Some(note) = note {
        sections.push(("Ne oldu?", note.meaning.to_owned()));
    }

    let details: Vec<_> = if let Some(note) = note {
        note.labels
            .iter()
            .filter_map(|(key, label)| {
                let value = fields.iter().find(|(name, _)| name == key)?.1.as_str();
                let value = match *key {
                    "BugcheckCode" => value
                        .parse::<u32>()
                        .map_or_else(|_| value.to_owned(), |code| format!("0x{code:08X}")),
                    "Status" => ntstatus(value)
                        .map_or_else(|| value.to_owned(), |code| format!("0x{code:08X}")),
                    "ExceptionCode"
                        if value.eq_ignore_ascii_case("c0000005")
                            || value.eq_ignore_ascii_case("0xc0000005") =>
                    {
                        "0xC0000005 (geçersiz bellek erişimi)".to_owned()
                    }
                    _ => value.to_owned(),
                };
                Some(format!("{label} · {value}"))
            })
            .collect()
    } else {
        fields
            .iter()
            .map(|(name, value)| format!("{name} · {value}"))
            .collect()
    };
    if !details.is_empty() {
        sections.push(("Olay verileri", details.join("\n")));
    }
    if let Some(text) = driver_status_text(event, &fields) {
        sections.push(("Durum kodunun anlamı", text));
    }

    if event.id == 7040
        && event
            .provider
            .eq_ignore_ascii_case("Service Control Manager")
        && fields
            .iter()
            .any(|(name, value)| name == "param4" && value.eq_ignore_ascii_case("BITS"))
    {
        sections.push((
            "BITS ne işe yarar?",
            "Arka planda dosya aktarır. Windows Update gibi bileşenler bu hizmeti kullanabilir."
                .to_owned(),
        ));
    }
    if let Some(note) = note.filter(|note| !note.check.is_empty()) {
        sections.push(("Neye bakmalı?", note.check.to_owned()));
    }
    if note.is_none() && !event.message.is_empty() {
        sections.insert(0, ("Windows mesajı", event.message.clone()));
    }
    sections
}

pub fn driver_status(event: &Event) -> Option<String> {
    if event.id != 219 || !event.from("Microsoft-Windows-Kernel-PnP") {
        return None;
    }
    driver_status_text(event, &read_fields(&event.xml))
}

fn driver_status_text(event: &Event, fields: &[(String, String)]) -> Option<String> {
    let field = |key: &str| {
        fields
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    if event.id != 219
        || !event.from("Microsoft-Windows-Kernel-PnP")
        || field("Status").and_then(ntstatus) != Some(FAILED_DRIVER_ENTRY)
    {
        return None;
    }
    let mut text = FAILED_DRIVER_ENTRY_EXPLANATION.to_owned();
    if field("FailureName").is_some_and(|driver| driver.eq_ignore_ascii_case(r"\Driver\WUDFRd")) {
        text.push('\n');
        text.push_str(WUDFRD_CONTEXT);
    }
    Some(text)
}

fn ntstatus(value: &str) -> Option<u32> {
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value
            .parse::<u32>()
            .ok()
            .or_else(|| value.parse::<i32>().ok().map(|code| code as u32))
    }
}

fn read_fields(xml: &str) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    let mut path = Vec::new();
    let mut field: Option<(String, String)> = None;
    let mut index = 0;
    for token in EventReader::from_str(xml) {
        match token {
            Ok(XmlEvent::StartElement {
                name, attributes, ..
            }) => {
                path.push(name.local_name);
                if path == ["Event", "EventData", "Data"] {
                    index += 1;
                    let name = attributes
                        .into_iter()
                        .find(|attribute| attribute.name.local_name == "Name")
                        .map_or_else(|| format!("Alan {index}"), |attribute| attribute.value);
                    field = Some((name, String::new()));
                }
            }
            Ok(XmlEvent::EndElement { .. }) => {
                if path == ["Event", "EventData", "Data"]
                    && let Some((name, value)) = field.take()
                    && !value.trim().is_empty()
                {
                    fields.push((name, value.trim().to_owned()));
                }
                path.pop();
                if path == ["Event"] && index > 0 {
                    break;
                }
            }
            Ok(XmlEvent::Characters(text) | XmlEvent::CData(text) | XmlEvent::Whitespace(text)) => {
                if let Some((_, value)) = &mut field {
                    value.push_str(&text);
                }
            }
            Err(_) => break,
            _ => {}
        }
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(provider: &str, id: u32, xml: &str) -> Event {
        Event {
            time: chrono::DateTime::UNIX_EPOCH,
            computer: String::new(),
            channel: "System".into(),
            provider: provider.into(),
            id,
            record: None,
            level: Some(4),
            source: String::new(),
            message: String::new(),
            xml: xml.into(),
            clipped: false,
        }
    }

    #[test]
    fn explains_bits_using_fields_even_without_a_windows_message() {
        let event = event(
            "Service Control Manager",
            7040,
            r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events">
                <EventData><Data Name="param1">Arka Plan Akıllı Aktarım Hizmeti</Data>
                <Data Name="param2">isteğe bağlı başlatma</Data>
                <Data Name="param3">otomatik başlatma</Data>
                <Data Name="param4">BITS</Data></EventData></Event>"#,
        );
        let note = for_event(&event).unwrap();
        let result = sections(&event, Some(&note));
        assert!(
            result[1]
                .1
                .contains("Önceki başlatma türü · isteğe bağlı başlatma")
        );
        assert!(
            result[1]
                .1
                .contains("Yeni başlatma türü · otomatik başlatma")
        );
        assert_eq!(result[2].0, "BITS ne işe yarar?");
    }

    #[test]
    fn reads_complete_fields_from_truncated_xml_without_guessing_the_provider() {
        let event = event(
            "Third-party provider",
            7040,
            r#"<Event><System><Data Name="Ignore">x</Data></System><EventData>
               <Data Name="param1">A &amp; B</Data><Data>other</Data>
               <Data Name="param4">BITS</Data><Data Name="Incomplete">part"#,
        );
        assert!(for_event(&event).is_none());
        assert_eq!(
            sections(&event, None),
            vec![(
                "Olay verileri",
                "param1 · A & B\nAlan 2 · other\nparam4 · BITS".to_owned()
            )]
        );
    }

    #[test]
    fn explains_kernel_pnp_219_driver_entry_status_in_decimal_and_hex() {
        for status in ["3221226341", "0xc0000365", "0XC0000365", "-1073740955"] {
            let xml = format!(
                r#"<Event><EventData><Data Name="Status">{status}</Data>
                <Data Name="FailureName">\Driver\WUDFRd</Data></EventData></Event>"#
            );
            let event = event("Microsoft-Windows-Kernel-PnP", 219, &xml);
            let note = for_event(&event).unwrap();
            let sections = sections(&event, Some(&note));
            assert!(sections[1].1.contains("Durum kodu · 0xC0000365"));
            assert_eq!(sections[2].0, "Durum kodunun anlamı");
            assert!(sections[2].1.contains("STATUS_FAILED_DRIVER_ENTRY"));
            assert!(sections[2].1.contains("yeniden deneyebilir"));
            assert_eq!(driver_status(&event).as_ref(), Some(&sections[2].1));
        }
    }

    #[test]
    fn limits_driver_status_explanation_to_the_matching_event_and_code() {
        let xml = r#"<Event><EventData><Data Name="Status">0xC0000365</Data></EventData></Event>"#;
        assert!(driver_status(&event("Other provider", 219, xml)).is_none());
        assert!(driver_status(&event("Microsoft-Windows-Kernel-PnP", 220, xml)).is_none());
        let pnp = event("Microsoft-Windows-Kernel-PnP", 219, xml);
        assert_eq!(
            driver_status(&pnp).as_deref(),
            Some(FAILED_DRIVER_ENTRY_EXPLANATION)
        );
        let other_code = xml.replace("0xC0000365", "0xC0000366");
        assert!(driver_status(&event("Microsoft-Windows-Kernel-PnP", 219, &other_code)).is_none());
    }
}
