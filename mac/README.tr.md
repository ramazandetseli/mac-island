[English](README.md) | **Türkçe**

# Mac rehberi

**Mac'ini hiç ses çıkarmadan yönet.**

Kütüphanede otururken dudağınla "hatayı bul" de, Claude Code işe başlasın. "Safari'yi aç, sakin bir müzik bul" diye fısılda, Mac'in yapsın. Kavra MacBook'un çentiğinde, dudaklarını okuduğu kameranın hemen altında yaşar.

Kurulum ve ilk adımlar [ana sayfada](../README.tr.md#kurulum). Burada Mac'e özel her şey var.

## Neler yapar?

- **Token.** Mac'indeki yapay zeka araçlarının bugünkü ve bu haftaki token'ları: Claude Code, Codex, Antigravity, Cursor, OpenCode, Copilot, Gemini CLI.
- **Kalan limit.** Claude, Codex ve Antigravity limitinden kalan, kapalı çentiğin yanında.
- **Claude Code'a cevap.** İzin isteyince ya da soru sorunca çentik açılır.
- **Telefon.** Mac'ini Telegram'dan takip et ve yönet.
- **Dudak ve fısıltı.** Sağ ⌥ tuşuna dokun, öğrettiğin komutu sessizce söyle. Basılı tutarsan ne istediğini fısılda.
- **Baş hareketi.** İki kez salla "tamam", sağa sola çevir "geç".
- **Vuruş.** Trackpad'in yanına vur, seçtiğin iş olsun.
- **Dönüştürme.** PDF, belge, resim ya da videoyu çentiğe bırak, ne olacağını seç.
- **Raf.** Dosyayı çentiğin sağına bırak, başka uygulamaya geç, oradan sürükle. İstersen hepsini AirDrop ile gönder.
- **Müzik, piyasa ve haftanın karnesi.**

Dudak, fısıltı ve baş hareketi deneme aşamasında.

## Dudak

Önce ayarlarda **Dudak ve fısıltı** bölümünden **Mac'i dudak ve fısıltıyla yönet**'i aç. Mac kamera, mikrofon, konuşma tanıma ve erişilebilirlik izni ister.

Kavra'ya kendi ağzını bir kez öğretirsin, her cümleyi dört kez söyleyerek. Her dilde çalışır. Sadece öğrettiğin cümleleri anlar, serbest konuşmayı anlamaz.

Komut çalışmadan önce 1,4 saniye ekranda durur. "Geç" dersen iptal olur, "tamam" dersen hemen çalışır. Uzun cümleler tek kelimeden daha kolay ayırt edilir. Yanlış okunan bir komut sohbette mesaj göndermesin diye Enter'a sadece terminalde, kod düzenleyicide ve yapay zeka uygulamalarında basılır.

Komutları **Komutları değiştir** ile değiştirirsin. Liste bir metin dosyasıdır:

```json
[
  { "say": "test yaz", "type": "Son değişiklik için test yaz ve çalıştır.", "enter": true },
  { "say": "dosyayı kaydet", "keys": "cmd+s" },
  { "say": "mikrofon", "keys": "cmd+shift+a", "apps": ["us.zoom"], "confirm": true }
]
```

- `apps` komutu bazı uygulamalarla sınırlar. Yazmazsan her yerde çalışır.
- `confirm` çalışmadan önce "tamam" demeni bekler.

## Fısıltı

Sağ ⌥ tuşunu basılı tut, ne istediğini fısılda. Bir yapay zeka ekrandaki düğmelere ve yazılara bakar, işi adım adım yapar.

- Her adım yapılmadan önce görünür. Uygulama açmak, tıklamak ve yazmak 1,4 saniye sonra kendiliğinden olur.
- Enter, internet adresleri ve Gönder, Sil, İzin ver gibi düğmeler senin onayını bekler.
- Satın alma ve ödeme düğmelerine hiç basılmaz. Şifre kutuları okunmaz, doldurulmaz.
- 15 adımdan sonra durur. İstediğin an sağ ⌥ tuşuna dokunup durdurursun.

Bu kontroller düğmenin üstündeki yazıya bakar, bir tanesini kaçırabilir. Çalışırken gözün çentikte olsun. Fısıltı senin Claude planını kullanır. Claude Code yoksa Codex ya da Gemini CLI ile çalışır.

İş bitince Kavra onu kısa bir cümleyle kaydedebilir. Sonra o cümleyi dudağınla söylersin, aynı adımlar yapay zekasız çalışır.

## Dönüştürme

| Bundan | Buna |
|---|---|
| PDF | Word, çevrilmiş Word, küçültülmüş PDF, resim, düz yazı. Birkaç PDF tek PDF olur. |
| Word, RTF, ODT, Pages | PDF, düz yazı, Word, çevrilmiş Word (Pages: PDF ve Word) |
| PowerPoint, Keynote, Excel, Numbers | PDF |
| Resimler, HEIC dahil | PDF, JPG, PNG, resimdeki yazı |
| Video ve ekran kaydı | GIF, küçültülmüş MP4 |

Yeni dosya eskisinin yanına gelir, eskisi değişmez. Her şey Mac'inde olur. Sadece **çeviri** belgenin yazısını yapay zeka aracına gönderir ve planını kullanır.

- **PDF'ten Word'e** yazılar geçer, sayfa düzeni geçmez. Resimler, tablolar ve sütunlar gelmez.
- **Office dosyasından PDF'e** Pages, Keynote, Numbers ya da varsa LibreOffice kullanılır.
- **Çeviriyi** güvenmeden önce kontrol et.

## Müzik ve raf

- **Müzik**, Mac'in o an çaldığı her şeyi gösterir, tarayıcı sekmeleri dahil. Düğmeler için erişilebilirlik izni gerekir. Kavra bunu Apple'ın belgelemediği bir yoldan okur, bir güncelleme bozabilir.
- **Raf** dosyaların yerini hatırlar, onları taşımaz ve kopyalamaz. En fazla 20 dosya tutar.

## Claude Code'a cevap

Ayarlardan **Claude Code'a çentikten cevap ver**'i aç.

- **İzin ver**'e basmadan önce komutun ya da değişikliğin tamamını görürsün. Dosya silebilecek komut kırmızıdır ve ikinci kez basmanı ister. Bu kontrol her silme yolunu bilmez, o yüzden izin verdiğini yine de oku.
- Terminal de aynı anda sorar. İlk gelen cevap geçerlidir.
- Kavra bunun için `~/.claude/settings.json` dosyasına bir satır ekler ve eski halini saklar. Kapatınca satırı siler.
- Kavra kapalıyken her şey terminalde kalır.

## Trackpad'in yanına vurmak

Trackpad'in solundaki ya da sağındaki metale bir, iki ya da üç kez vur. Hangisinin ne yapacağını ayarlarda **Vuruşlar** bölümünden seçersin: müzik, ses, pencere değiştirme, kopyalama, uygulama açma ya da kendi komutun.

Kavra vuruşu M2 ve daha yeni MacBook'lardaki hareket sensörüyle hisseder. Apple bu sensörü belgelemiyor, bir güncelleme bozabilir. Vuruşlar sadece Mac hareketsizken sayılır. Kucağındayken kapalıdır.

## Telefon

Bağlamak ve komutlar [ana sayfada](../README.tr.md#telefonun). Mac'te bunlar da var:

- **Sesli mesaj.** Bota sesli mesaj at. Kavra duyduğunu yazar, onunla iş başlatmayı ya da öndeki uygulamaya yazmayı teklif eder.
- **Hiçbir şey silinmez.** Telefondan verilen iş, silme komutu çalıştıramaz ve sadece proje klasörüne yazabilir. Anahtarlara ve `.env` dosyalarına dokunamaz.
- **Geri al.** Her işten önce projenin kopyası alınır. Son yirmi kopya durur.
- **Arka arkaya işler.** `/is` yaz, altına her satıra başında tire olan bir iş yaz. Sırayla yapılırlar.
- **Limit bitince** Kavra yenilenmesini bekler, aynı konuşmadan devam eder.
- **Biten işe cevap yaz**, oradan devam etsin.
- **Mac ekranında yap**, işi tıklayarak ve yazarak yapar. Mac'in kilidi açık olmalı.
- **Selfie**, Mac'in kamerasıyla bir fotoğraf çeker. Kamera ışığı yanar, fotoğraf Mac'te kalmaz.

Mac açık, internette ve kapağı açık olmalı. Telefon bağlıyken Kavra Mac'i uyanık tutar, pil %20'nin altındaysa tutmaz.

**Kendi botun.** Mesajların ortak sunucudan geçmesini istemiyorsan bağlama ekranında **Kendi botumu kullan**'a bas. Telegram'da ücretsiz bir bot açar, anahtarını yapıştırırsın. Mac o zaman Telegram'a doğrudan sorar.

### Canlı ekranda dokunuşlar

| Telefonda | Mac'te |
|---|---|
| Dokun, iki kez dokun | Tıkla, çift tıkla |
| Basılı tut | Sağ tık |
| Basılı tut, sonra kaydır | Sürükle |
| Bir parmakla kaydır | Sayfayı kaydır |
| İki parmakla aç | Görüntüyü yakınlaştır |
| Üç parmak yana | Sonraki ya da önceki masaüstü |
| Üç parmak yukarı | Mission Control |

Ekran Kaydı ve Erişilebilirlik izni gerekir, Mac'in kilidi açık olmalı. Ayarlarda **Telefon** bölümündeki **Ekran hep açık kalsın**, Mac'in kendiliğinden kilitlenmesini önler. O zaman yanındaki herkes Mac'i kullanabilir.

Görüntü, Cloudflare'ın ücretsiz deneme hizmetinden geçer. Her zaman çalışacağına söz verilmez.

## Piyasa

Ayarlardan **Piyasa**'yı aç, sonra çentiği aç. En fazla sekiz satır eklersin. Kodlar Yahoo Finance'in kullandığı kodlardır: `USDTRY=X`, `THYAO.IS`, `AAPL`.

`GRAM-GOLD-TRY` saf altının gram fiyatıdır, ons fiyatından ve dolardan hesaplanır. Kuyumcunun fiyatı farklıdır.

Fiyatlar gecikebilir ya da yanlış olabilir. Bilgi içindir, yatırım tavsiyesi değildir. Kavra alım satım yapamaz.

## Token'lar

Sayılar, kod araçlarının bu Mac'te tuttuğu kayıtlardan gelir. Sohbetler ve bulutta yapılan iş buraya sayı bırakmaz, onlar token'ı artırmaz, sadece limiti doldurur.

Tablonun altındaki **iki çubuk**, Claude'un 5 saatlik ve haftalık limitinin ne kadar dolduğunu gösterir. Sohbetler ve buluttaki iş bunların içindedir.

**Kalan**, limitten hâlâ kullanabileceğin kısımdır. Çentikte 5 saatlik ve haftalık limitten küçük olanı yazar. %25'in altında turuncu, %10'un altında kırmızı olur. %20'de, %5'te ve limit yenilenince haber verir.

- **Claude:** Claude Code'un kendi `/usage` komutundan gelir, birkaç dakikada bir okunur.
- **Codex:** kendi kayıtlarından gelir, son kullandığın an kadar taze olur.
- **Antigravity:** ayarlarda **Yapay zeka** bölümünden açman gerekir. Google bu yolu belgelemiyor, çalışmaz olabilir.
- **Cursor, OpenCode ve Copilot** Mac'te okunabilir bir limit tutmaz, çizgi görünür.

Gösterilen sayı girdi ve çıktıdır. Önbellekten okunan token'lar sayılmaz, çünkü geri kalan her şeyi gizlerdi. Aracın üstünde beklersen onları da görürsün. Sayılar, şirketin faturasından farklı olabilir.

## Gizlilik

Kavra'da hesap yok. İnternete çıkan ya da özel bir şeye bakan her özellik burada:

- **Kamera.** Dudakla yönetmeyi açana kadar kapalı. Görüntü Mac'inde okunur ve atılır. Telefondan fotoğraf istersen bir resim kendi Telegram sohbetine gider.
- **Mikrofon.** Sadece sağ ⌥ basılıyken açık. Fısıltıyı Apple'ın konuşma tanıması yazıya çevirir. Dilin Mac'inde destekleniyorsa orada, yoksa Apple'ın sunucusunda.
- **Ekranın.** Fısıltıyla yönetirken öndeki pencerenin yazıları ve düğme adları her adımda yapay zeka aracına gider. Paylaşmak istemeyeceğin pencerede kullanma.
- **Belgelerin.** Dosya bırakmak hiçbir yere bir şey göndermez. Sadece çeviri, yazıyı yapay zeka aracına gönderir.
- **Telefonun.** Sen bağlayana kadar kapalı. Mesajlar Telegram'dan ve ortak botta [küçük sunucumuzdan](../relay/README.md#türkçe) geçer. Telegram'ın bot sohbetleri uçtan uca şifreli değildir. Canlı ekranda görüntü Cloudflare'dan geçer, teoride görebilirler. Kilidi açık telefonunu eline alan Mac'ini kullanabilir, ikisini de kilitle.
- **Piyasa.** Sadece çentik açıkken Yahoo'ya sorulur. Yahoo hangi kodlara baktığını görür.
- **Sayım.** Günde bir kez "bir Mac daha" denir, yanında sürüm gider. Ad ve numara gitmez. **Genel** bölümünden kapatırsın.
- **Öneri ve hata.** **Bize yaz** bölümüne yazdığın, sadece Gönder'e basınca Kavra'yı geliştirene gider.
- **Erişilebilirlik.** ⌥ tuşunu fark etmek, pencereyi okumak ve senin yerine yazmak için gerekir. Bastığın tuşlar saklanmaz.

## Kendin derlemek

```bash
git clone https://github.com/ramazandetseli/mac-island
cd mac-island/mac
bash build.sh
```

Xcode ya da Command Line Tools gerekir (`xcode-select --install`).

## Lisans

MIT
