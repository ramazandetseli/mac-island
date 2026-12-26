# Security

*Türkçesi aşağıda.*

Kavra can show your screen to your phone and start jobs on your computer. So this page says what protects you, and what does not.

**What protects you**

- A new phone can only look at the numbers. Jobs, the screen and files open when you allow them in Kavra's settings on the computer, and you can close them there at any time.
- A computer belongs to one Telegram account. The code that connects them works once, for 10 minutes. Messages from anybody else are dropped.
- The live screen has a new address each time that nobody can guess. The computer also checks Telegram's own signature, so knowing the address is not enough. The line is encrypted, and it closes by itself when nobody watches.
- Jobs from the phone ask before they run a command. The question shows the whole command, and one that is too long to show can only be refused. Kavra says above it when a command leaves the project, goes to the internet, changes the system or hides what it does, and asks a second time. One that looks at passwords or keys cannot be allowed from the phone. Commands that delete are stopped, and the project is copied first.
- An update is installed only if it is exactly the file that GitHub lists.
- The password of a wireless network goes to Windows and nowhere else.

**What does not**

- Whoever holds the phone's unlocked Telegram has what you allowed the phone. Lock Telegram with a code, and turn on its two-step verification.
- The shared bot runs on a small server. Whoever controls that server or the bot's key could send messages to connected computers. That is why jobs and the screen start closed. You can also [run your own](relay/README.md).
- These warnings and the stop for commands that delete are a safety net and no wall. Somebody who wants to can write a command that gets through, so read what you allow. On Windows, jobs do not run in a sandbox as they do on the Mac.
- Kavra is not signed with a paid certificate, so Windows and macOS warn when you open it for the first time.

**Found something?** Please open an [issue](https://github.com/ramazandetseli/mac-island/issues/new) that only says that you did, without the details, and we find a private way to talk.

# Güvenlik

Kavra ekranını telefonuna gösterebilir ve bilgisayarında iş başlatabilir. Bu sayfa seni neyin koruduğunu ve neyin korumadığını anlatır.

**Seni koruyanlar**

- Yeni bağlanan telefon sadece sayılara bakabilir. İşler, ekran ve dosyalar, bilgisayarda Kavra'nın ayarlarından izin verince açılır. İstediğin an oradan kapatırsın.
- Bilgisayar tek bir Telegram hesabına bağlıdır. Bağlama kodu bir kez ve 10 dakika çalışır. Başkasından gelen mesaj yok sayılır.
- Canlı ekranın adresi her seferinde yenidir ve tahmin edilemez. Bilgisayar ayrıca Telegram'ın imzasına bakar, yani adresi bilmek yetmez. Bağlantı şifrelidir, izleyen olmayınca kendiliğinden kapanır.
- Telefondan verilen iş, komut çalıştırmadan önce sorar. Soruda komutun tamamı görünür. Sığmayacak kadar uzun olana izin verilemez, sadece reddedilir. Komut projenin dışına çıkıyorsa, internete bağlanıyorsa, sistemi değiştiriyorsa ya da ne yaptığını gizliyorsa Kavra bunu üstüne yazar ve ikinci kez sorar. Şifrelere ya da anahtarlara bakan komuta telefondan izin verilemez. Silen komutlar durdurulur ve projenin önce kopyası alınır.
- Güncelleme, sadece GitHub'daki dosyanın birebir aynısıysa kurulur.
- Wi-Fi şifresi Windows'a gider, başka yere gitmez.

**Korumayanlar**

- Telefonunda açık duran Telegram'ı eline alan kişi, telefona verdiğin izinleri de almış olur. Telegram'a kod koy ve iki adımlı doğrulamayı aç.
- Ortak bot küçük bir sunucuda çalışır. O sunucuyu ya da botun anahtarını ele geçiren biri, bağlı bilgisayarlara mesaj gönderebilir. İşler ve ekran bu yüzden kapalı başlar. İstersen [kendi botunu](relay/README.md) da kurabilirsin.
- Bu uyarılar ve silen komutları durdurmak bir emniyet ağıdır, duvar değildir. Uğraşan biri bunu aşan bir komut yazabilir, o yüzden izin verdiğini oku. Windows'ta işler, Mac'teki gibi korumalı alanda çalışmaz.
- Kavra ücretli bir sertifikayla imzalı değil. Bu yüzden Windows ve macOS ilk açılışta uyarır.

**Bir açık mı buldun?** Ayrıntıya girmeden, sadece bir açık bulduğunu söyleyen bir [issue](https://github.com/ramazandetseli/mac-island/issues/new) aç. Gerisini özelden konuşuruz.
