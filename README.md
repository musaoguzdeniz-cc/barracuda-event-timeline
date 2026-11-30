# Barracuda Windows Olay Zaman Çizelgesi

[Windows EXE'yi indir](https://github.com/musaoguzdeniz-cc/barracuda-event-timeline/releases/latest/download/BarracudaEventTimeline.exe)

Windows 10/11 için yerel olay günlüğü okuyucusu. **Canlı günlükleri oku** son yedi günde System, Application ve Windows Update günlüklerindeki ilgili olayları getirir. **.evtx dosyalarını aç** ile başka bir bilgisayardan alınmış System ve Application günlükleri birlikte incelenebilir.

- **Açılış çevresi** seçili açılış işaretinden önceki ve sonraki 30 dakikayı aynı bilgisayar için gösterir.
- Tür filtreleri ve arama, uygulama çökmelerini, güncellemeleri, servis olaylarını ve yeniden başlatma kayıtlarını bulmayı kolaylaştırır.
- Olay listesinde **↑** ve **↓** ile görünen önceki veya sonraki olayı seçebilirsin.
- **Olay yorumu**, sık karşılaşılan kayıtları Türkçe açıklar, XML’deki ilgili alanları okunabilir adlarla gösterir ve gerektiğinde hangi kayıtlara bakılabileceğini belirtir. Bu açıklamalar canlı günlüklerde ve EVTX dosyalarında çevrimdışı çalışır. Özgün içerik **Windows mesajı** ve **Olay XML’i** sekmelerinde görülebilir.
- **Bilgisayar neden yeniden başladı?** seçili açılışın çevresindeki kapanma isteklerini, beklenmeyen kapanma işaretlerini, çökmeleri, hizmet olaylarını ve güncellemeleri toplar. Özet, günlükte bulunan kanıtları belirtir.
- İşaretlediğin olayları **HTML raporu kaydet** ile paylaşabilirsin. Maskeleme açıkken rapora ham Windows mesajı ve bilgisayar bilgileri yerine zaman, olay kimliği ve genel Türkçe açıklama eklenir.
- **Görünüm → Tema** altında sekiz Barracuda teması bulunur. Seçim yerelde saklanır.

Canlı okuma ilgili hata, uyarı ve bilgi olaylarıyla sınırlıdır. Her kaynak için en yeni 850 eşleşme, tek seferde en fazla beş EVTX dosyası okunur. Uzun açıklama ve XML önizlemeleri kısaltılabilir. Okuma sorunları ve sınırlar ekranda gösterilir. Zamanlar görüntüleyen bilgisayarın yerel saatine çevrilir. Yakın zamanlı olaylar bir arada görünür ve bir olayın diğerine neden olduğunu göstermez.

Windows x64 ve Rust ile derleme:

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\BarracudaEventTimeline.exe
```
