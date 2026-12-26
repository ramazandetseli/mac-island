import SwiftUI

/// Shows a newcomer around in half a minute. The light under the notch says how far it is.
struct TourView: View {
    @ObservedObject var store: Store

    enum Page: CaseIterable {
        case hello, glance, door, drop, phone, end
    }

    static let size = CGSize(width: 520, height: 236)

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 7) {
                Text(title).font(.system(size: 19, weight: .semibold)).foregroundStyle(Color.light)
                Text(text).font(.system(size: 13)).foregroundStyle(Color(red: 0.72, green: 0.76, blue: 0.83)).lineSpacing(2).fixedSize(horizontal: false, vertical: true)
            }
            picture.frame(maxWidth: .infinity, maxHeight: .infinity)
            HStack(spacing: 8) {
                if store.tour == .door, !store.doorOn {
                    Button(L("Connect Claude Code", "Claude Code'u bağla")) { store.toggleDoor() }.buttonStyle(Pill(strong: true))
                    Button(L("Not now", "Şimdi değil")) { store.nextTour() }.buttonStyle(Pill(strong: false))
                } else if store.tour == .phone, !store.remote.paired {
                    if let link = store.remote.link {
                        Button(L("Open Telegram here", "Bu Mac'te aç")) { URL(string: link).map { _ = NSWorkspace.shared.open($0) } }.buttonStyle(Pill(strong: true))
                    } else {
                        Button(L("Connect my phone", "Telefonumu bağla")) { store.sharePhone() }.buttonStyle(Pill(strong: true))
                    }
                    Button(L("Not now", "Şimdi değil")) { store.nextTour() }.buttonStyle(Pill(strong: false))
                } else {
                    Button(store.tour == .hello ? L("Show me", "Göster") : store.tour == .end ? L("Start", "Başla") : L("Next", "Devam")) { store.nextTour() }.buttonStyle(Pill(strong: true))
                }
                Spacer(minLength: 0)
                if store.tour != .end { Button(L("Skip", "Geç")) { store.endTour() }.buttonStyle(Pill(strong: false)) }
            }
        }
        .padding(.horizontal, 26)
        .padding(.top, 10)
        .padding(.bottom, 18)
        .id(store.tour)
        .transition(.opacity)
    }

    private var title: String {
        switch store.tour {
        case .hello: return L("Hi, this is Kavra", "Selam, ben Kavra")
        case .glance: return L("Your limits, always in sight", "Limitlerin hep gözünün önünde")
        case .door: return L("Answer Claude from here", "Claude'a buradan cevap ver")
        case .drop: return L("Drop a file on the notch", "Çentiğe dosya bırak")
        case .phone: return store.remote.paired ? L("Your phone is connected", "Telefonun bağlandı") : L("Take it with you", "Telefonundan da takip et")
        case .end: return L("That is it", "Hepsi bu")
        }
    }

    private var text: String {
        switch store.tour {
        case .hello: return L("I live in the notch and keep an eye on your AI coding tools. This takes half a minute.", "Çentikte yaşıyorum, yapay zeka araçlarına göz kulak oluyorum. Yarım dakikada göstereyim.")
        case .glance: return L("What is left stands beside the notch. Point at it for your latest work and your tokens.", "Kalan limitin çentiğin yanında durur. Fareyi üstüne getir, son işlerin ve token'ların açılsın.")
        case .door:
            if store.doorOn { return L("Connected. When Claude asks for permission or has a question, it opens here. The terminal still works too.", "Bağlandı. Claude izin isteyince ya da soru sorunca burada açılır. Terminalden de cevap verebilirsin.") }
            return L("When Claude Code asks for permission or has a question, press the answer here. This adds one line to Claude Code's settings.", "Claude Code izin isteyince ya da soru sorunca cevabına buradan bas. Bunun için Claude Code'un ayarına bir satır ekler.")
        case .drop: return L("Turn a PDF into Word, a picture into PNG, keep it for later, or hand it to your AI.", "PDF'i Word'e, resmi PNG'ye çevir, sonrası için rafa koy ya da yapay zekaya ver.")
        case .phone:
            if store.remote.paired { return L("I wrote to you in Telegram. The buttons there show your limits, your week and your music. You choose what else the phone may do under Phone connection in the menu.", "Telegram'dan sana yazdım. Oradaki düğmelerle limitlerine, karnene ve müziğine bakarsın. Telefonun başka ne yapabileceğini menüdeki Telefon bağlantısı'ndan seçersin.") }
            if let note = store.phoneNote { return note }
            if store.remote.link != nil { return L("Point your phone's camera at the code and press Start in Telegram.", "Telefonunun kamerasını koda tut, Telegram'da Başlat'a bas.") }
            return L("Kavra's Telegram bot tells you when a job is done or a limit runs low. It answers only about your own Mac. No account, no key.", "Kavra'nın Telegram botu iş bitince ve limit azalınca haber verir. Sana sadece kendi Mac'ini anlatır. Hesap da anahtar da istemez.")
        case .end: return L("Music, phone control, lips and taps are in the ring in the menu bar. You can see this again from there.", "Müzik, telefondan yönetme, dudak okuma ve vuruşlar menü çubuğundaki halkada. Bu turu da oradan tekrar açabilirsin.")
        }
    }

    @ViewBuilder private var picture: some View {
        switch store.tour {
        case .hello:
            HStack(spacing: 14) { ForEach([Tool.claude, .codex, .antigravity, .cursor], id: \.self) { face($0) } }
        case .glance:
            HStack(spacing: 0) {
                limit(.claude, 80)
                RoundedRectangle(cornerRadius: 8).fill(Color.white.opacity(0.1)).frame(width: 130, height: 30)
                limit(.antigravity, 64)
            }
        case .door:
            HStack(spacing: 10) {
                Text("npm run build").font(.system(size: 12, design: .monospaced)).foregroundStyle(Color.light)
                Text(L("Allow", "İzin ver")).font(.system(size: 11, weight: .semibold)).foregroundStyle(Color.black).padding(.horizontal, 9).frame(height: 21).background(Capsule().fill(store.doorOn ? Color.ice : Color.light))
            }
            .padding(.leading, 13)
            .padding(.trailing, 8)
            .frame(height: 37)
            .background(RoundedRectangle(cornerRadius: 11).fill(Color.white.opacity(0.1)))
        case .drop:
            HStack(spacing: 16) {
                paper("PDF", .ember)
                Image(systemName: "arrow.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.dim)
                paper("DOCX", .ice)
            }
        case .phone:
            if let link = store.remote.link, let code = Desk.code(link) {
                Image(nsImage: code).resizable().frame(width: 104, height: 104).background(Color.light)
            } else {
                Image(systemName: store.remote.paired ? "checkmark.circle.fill" : "iphone.radiowaves.left.and.right").font(.system(size: 38)).foregroundStyle(store.remote.paired ? Color.ice : Color.light)
            }
        case .end:
            HStack(spacing: 22) {
                ForEach(["music.note", "iphone", "mouth", "hand.tap"], id: \.self) { Image(systemName: $0).font(.system(size: 19)).foregroundStyle(Color.light) }
                Image(systemName: "circle.circle").font(.system(size: 21, weight: .medium)).foregroundStyle(Color.amber)
            }
        }
    }

    @ViewBuilder private func face(_ tool: Tool) -> some View {
        if let icon = Badge.icon(tool) {
            Image(nsImage: icon).resizable().frame(width: 38, height: 38)
        } else {
            Text(tool.title).font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.light).padding(.horizontal, 11).frame(height: 32).background(RoundedRectangle(cornerRadius: 9).fill(Color.white.opacity(0.1)))
        }
    }

    private func limit(_ tool: Tool, _ left: Int) -> some View {
        Badge(tool: tool, left: left).scaleEffect(1.25).frame(width: 84)
    }

    private func paper(_ name: String, _ tint: Color) -> some View {
        Text(name).font(.system(size: 11, weight: .bold)).foregroundStyle(tint).frame(width: 46, height: 56).background(RoundedRectangle(cornerRadius: 7).fill(Color.white.opacity(0.1)))
    }
}

extension Store {
    var tourShare: Double { Double((TourView.Page.allCases.firstIndex(of: tour) ?? 0) + 1) / Double(TourView.Page.allCases.count) }

    func startTour() {
        tour = .hello
        change(.tour)
    }

    func nextTour() {
        let all = TourView.Page.allCases
        guard let index = all.firstIndex(of: tour), index + 1 < all.count else { return endTour() }
        var next = all[index + 1]
        if next == .door, !hasClaude { next = .drop }
        if next == .phone, Relay.home == nil || remote.paired { next = .end }
        phoneNote = nil
        withAnimation(.easeOut(duration: 0.25)) { tour = next }
    }

    func endTour() {
        UserDefaults.standard.set(true, forKey: "toured")
        change(.closed)
    }

    // MARK: Claude Code's questions

    var hasClaude: Bool { FileManager.default.fileExists(atPath: FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".claude").path) }

    func toggleDoor() {
        let on = !doorOn
        guard let binary = Bundle.main.executablePath, binary.contains(".app/") else { return }
        let backup = Door.folder.deletingLastPathComponent().appendingPathComponent("claude-settings-backup.json")
        guard Door.connect(on, home: FileManager.default.homeDirectoryForCurrentUser, binary: binary, backup: backup) else {
            guard mode != .tour else { return nextTour() }
            return show(.note(L("I could not change Claude Code's settings", "Claude Code'un ayarını değiştiremedim")))
        }
        withAnimation(.easeOut(duration: 0.25)) { doorOn = on }
        if on { openDoor() } else { closeDoor() }
    }

    func openDoor() {
        guard doorOn, doorWatch == nil else { return }
        let files = FileManager.default
        try? files.createDirectory(at: Door.folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        for old in (try? files.contentsOfDirectory(at: Door.folder, includingPropertiesForKeys: nil)) ?? [] { try? files.removeItem(at: old) }
        try? "\(getpid())".write(to: Door.folder.appendingPathComponent("here"), atomically: true, encoding: .utf8)
        // Sleeps until a file comes, so waiting costs nothing.
        let handle = open(Door.folder.path, O_EVTONLY)
        guard handle >= 0 else { return }
        let watch = DispatchSource.makeFileSystemObjectSource(fileDescriptor: handle, eventMask: .write, queue: .main)
        watch.setEventHandler { [weak self] in self?.lookOutside() }
        watch.setCancelHandler { close(handle) }
        watch.resume()
        doorWatch = watch
    }

    private func closeDoor() {
        doorWatch?.cancel()
        doorWatch = nil
        try? FileManager.default.removeItem(at: Door.folder.appendingPathComponent("here"))
        receive([])
    }

    private func lookOutside() {
        let files = (try? FileManager.default.contentsOfDirectory(at: Door.folder, includingPropertiesForKeys: nil)) ?? []
        let found = files.filter { $0.pathExtension == "json" }.compactMap { file -> Ask? in
            guard let data = try? Data(contentsOf: file), let ask = try? JSONDecoder().decode(Ask.self, from: data), file.lastPathComponent == ask.id + ".json" else { return nil }
            guard Door.alive(ask.process) else {
                try? FileManager.default.removeItem(at: file)
                return nil
            }
            return files.contains(file.deletingPathExtension().appendingPathExtension("answer")) ? nil : ask
        }
        // Those already on the screen keep their place.
        receive(asks.filter(found.contains) + found.filter { !asks.contains($0) })
    }

    private func receive(_ next: [Ask]) {
        if next.first != asks.first {
            doorPage = 0
            ticks = []
            sure = false
            replies = [:]
            doorShown = Date()
            withAnimation(.easeOut(duration: 0.2)) { asks = next }
            if mode == .door { next.isEmpty ? change(.closed) : resize(size) }
        } else if next != asks {
            asks = next
        }
        guard !next.isEmpty else { return }
        if [.closed, .peek, .home].contains(mode) {
            doorShown = Date()
            change(.door)
        }
        guard !doorTicking else { return }
        doorTicking = true
        later(0.7) {
            self.doorTicking = false
            self.lookOutside()
        }
    }

    /// The panel opens by itself, so a click that was meant for something else must not answer.
    private var ready: Bool { Date().timeIntervalSince(doorShown) > 0.7 }

    func allow(_ ask: Ask) {
        guard ready else { return }
        if ask.deletes, !sure {
            doorShown = Date()
            return withAnimation(.easeOut(duration: 0.15)) { sure = true }
        }
        answer(ask, .init(allow: true))
    }

    func answer(_ ask: Ask, _ answer: Door.Answer) {
        guard ready, let data = try? JSONEncoder().encode(answer) else { return }
        try? data.write(to: Door.folder.appendingPathComponent(ask.id + ".answer"), options: .atomic)
        receive(asks.filter { $0.id != ask.id })
    }

    func tick(_ index: Int, _ ask: Ask, _ question: Ask.Question) {
        guard ready else { return }
        guard question.many else {
            ticks = [index]
            return answered(ask, question)
        }
        if ticks.contains(index) { ticks.remove(index) } else { ticks.insert(index) }
    }

    func answered(_ ask: Ask, _ question: Ask.Question) {
        replies[question.text] = ticks.sorted().map { question.options[$0].label }.joined(separator: ", ")
        if doorPage + 1 < ask.questions.count {
            withAnimation(.easeOut(duration: 0.2)) {
                doorPage += 1
                ticks = []
            }
            return resize(size)
        }
        answer(ask, .init(answers: replies))
    }
}
