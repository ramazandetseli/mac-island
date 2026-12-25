import SwiftUI

extension Color {
    static let light = Color(red: 0.93, green: 0.95, blue: 0.98)
    static let dim = Color(red: 0.58, green: 0.62, blue: 0.69)
    static let amber = Color(red: 1.0, green: 0.70, blue: 0.34)
    static let ice = Color(red: 0.49, green: 0.73, blue: 1.0)
    static let ember = Color(red: 1.0, green: 0.42, blue: 0.36)
}

let horizon = LinearGradient(colors: [.amber, .light, .ice], startPoint: .leading, endPoint: .trailing)

struct NotchShape: Shape {
    var flare: CGFloat
    var corner: CGFloat

    var animatableData: AnimatablePair<CGFloat, CGFloat> {
        get { AnimatablePair(flare, corner) }
        set {
            flare = newValue.first
            corner = newValue.second
        }
    }

    func path(in rect: CGRect) -> Path {
        var path = Path()
        let left = rect.minX
        let right = rect.maxX
        path.move(to: CGPoint(x: left - flare, y: rect.minY))
        path.addQuadCurve(to: CGPoint(x: left, y: rect.minY + flare), control: CGPoint(x: left, y: rect.minY))
        path.addLine(to: CGPoint(x: left, y: rect.maxY - corner))
        path.addQuadCurve(to: CGPoint(x: left + corner, y: rect.maxY), control: CGPoint(x: left, y: rect.maxY))
        path.addLine(to: CGPoint(x: right - corner, y: rect.maxY))
        path.addQuadCurve(to: CGPoint(x: right, y: rect.maxY - corner), control: CGPoint(x: right, y: rect.maxY))
        path.addLine(to: CGPoint(x: right, y: rect.minY + flare))
        path.addQuadCurve(to: CGPoint(x: right + flare, y: rect.minY), control: CGPoint(x: right, y: rect.minY))
        return path
    }
}

struct RootView: View {
    @ObservedObject var store: Store

    var body: some View {
        let open = store.mode != .closed
        let shape = NotchShape(flare: open ? 10 : store.resting ? 0 : 5, corner: open ? 26 : 11)
        ZStack(alignment: .top) {
            shape.fill(Color.black)
            Wings(store: store)
            content
                .padding(.top, store.notch.height)
        }
        .frame(width: store.size.width, height: store.size.height)
        .clipShape(shape)
        .overlay(EdgeLight(shape: shape, ratio: open ? glow.ratio : rest, tint: open ? glow.tint : nil).opacity(open ? 1 : 0.75))
        .animation(.easeOut(duration: 0.25), value: store.lively)
        .animation(.easeOut(duration: 0.25), value: store.side)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .ignoresSafeArea()
        .environment(\.colorScheme, .dark)
    }

    /// The light under the closed notch keeps its length however far the notch reaches.
    private var rest: Double { 0.46 * store.notch.width / (store.size.width + 2 * store.size.height) }

    private var glow: (ratio: Double, tint: Color?) {
        if store.mode == .train { return (store.progress, nil) }
        if store.mode == .tour { return (store.tourShare, nil) }
        if store.mode == .door { return (0.5, store.asks.first?.deletes == true ? .ember : .amber) }
        if let quiz = store.quiz, let picked = store.picked {
            return picked == quiz.answer ? (1, .ice) : (store.score.ratio, .ember)
        }
        return (store.score.ratio, nil)
    }

    @ViewBuilder private var content: some View {
        switch store.mode {
        case .closed: EmptyView()
        case .peek: PeekView(store: store).transition(.opacity)
        case .home: HomeView(store: store).transition(.opacity)
        case .quiz: QuizView(store: store).transition(.opacity)
        case .hole: HoleView(store: store).transition(.opacity)
        case .pilot: PilotView(store: store, pilot: store.pilot).transition(.opacity)
        case .listen: ListenView(store: store, lips: store.lips).transition(.opacity)
        case .train: TrainView(store: store, lips: store.lips).transition(.opacity)
        case .phone: PhoneView(store: store).transition(.opacity)
        case .knock: KnockView(store: store).transition(.opacity)
        case .door: DoorView(store: store).transition(.opacity)
        case .tour: TourView(store: store).transition(.opacity)
        }
    }
}

struct EdgeLight: View {
    var shape: NotchShape
    var ratio: Double
    var tint: Color?

    var body: some View {
        let half = ratio / 2
        let style = tint.map { AnyShapeStyle($0) } ?? AnyShapeStyle(horizon)
        ZStack {
            shape.trim(from: 0.5 - half, to: 0.5 + half).stroke(style, lineWidth: 5).blur(radius: 6).opacity(0.7)
            shape.trim(from: 0.5 - half, to: 0.5 + half).stroke(style, style: StrokeStyle(lineWidth: 1.5, lineCap: .round))
        }
        .animation(.easeOut(duration: 0.7), value: ratio)
        .allowsHitTesting(false)
    }
}

struct Wings: View {
    @ObservedObject var store: Store

    var body: some View {
        let closed = store.mode == .closed
        let badges = closed ? store.badges : []
        HStack(spacing: 0) {
            HStack(spacing: 0) {
                if !closed || store.lively { sign.frame(width: closed ? store.notch.height + 1 : nil) }
                if let first = badges.first { Badge(tool: first.tool, left: first.left) }
            }
            .frame(width: closed ? store.side : nil)
            .frame(maxWidth: closed ? nil : .infinity, alignment: .leading)
            Spacer(minLength: store.notch.width)
            HStack(spacing: 0) {
                if !closed || store.counts {
                    Text(corner)
                        .font(.system(size: closed ? 11 : 13, weight: .semibold))
                        .monospacedDigit()
                        .foregroundStyle(store.focusing ? Color.ice : Color.light)
                        .lineLimit(1)
                        .minimumScaleFactor(0.7)
                        .frame(width: closed ? store.notch.height + 1 : nil)
                }
                ForEach(badges.dropFirst(), id: \.tool) { Badge(tool: $0.tool, left: $0.left) }
            }
            .frame(width: closed ? store.side : nil)
            .frame(maxWidth: closed ? nil : .infinity, alignment: .trailing)
        }
        .padding(.horizontal, closed ? 0 : 20)
        .opacity(store.resting ? 0 : 1)
        .frame(height: store.notch.height)
    }

    @ViewBuilder private var sign: some View {
        if store.mode == .tour {
            EmptyView()
        } else if [.home, .quiz, .door].contains(store.mode) {
            Text(store.mode == .quiz ? store.quizProject : store.mode == .door ? store.asks.first?.project ?? "" : store.project)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(Color.light)
                .lineLimit(1)
        } else if store.watched {
            Image(systemName: "iphone").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.amber)
        } else if store.showsSong?.playing == true, store.quiz == nil, !store.working, !store.asking, !store.converting {
            Bars()
        } else {
            Signal(working: store.working || store.asking || store.converting, waiting: store.quiz != nil)
        }
    }

    private var corner: String {
        if store.mode == .tour { return "" }
        if store.mode == .door {
            let pages = store.asks.first?.questions.count ?? 0
            if pages > 1 { return "\(store.doorPage + 1)/\(pages)" }
            return store.asks.count > 1 ? L("\(store.asks.count - 1) more", "\(store.asks.count - 1) tane daha") : ""
        }
        if store.focusing { return L("\(store.minutes) min", "\(store.minutes) dk") }
        if store.mode == .closed, !store.counts { return "" }
        return store.snapshot.total == 0 ? "" : short(store.snapshot.total, turkish: turkish)
    }
}

struct Bars: View {
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 10, paused: still)) { time in
            let now = time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1000)
            HStack(alignment: .bottom, spacing: 2) {
                ForEach(0..<3, id: \.self) { bar in
                    Capsule().fill(Color.ice).frame(width: 3, height: 7 + 4 * sin(now * (4.1 + Double(bar) * 1.3) + Double(bar) * 2))
                }
            }
        }
        .frame(width: 13, height: 12, alignment: .bottom)
    }
}

struct Signal: View {
    var working: Bool
    var waiting: Bool
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        if waiting {
            Image(systemName: "questionmark")
                .font(.system(size: 12, weight: .heavy))
                .foregroundStyle(Color.amber)
        } else if working {
            TimelineView(.animation(minimumInterval: 1.0 / 30, paused: still)) { time in
                Circle()
                    .trim(from: 0, to: 0.7)
                    .stroke(AngularGradient(colors: [.amber.opacity(0), .amber, .ice], center: .center), style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
                    .rotationEffect(.degrees(time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.4) / 1.4 * 360))
            }
            .frame(width: 13, height: 13)
        } else {
            Circle().stroke(Color.dim, lineWidth: 1.5).frame(width: 11, height: 11)
        }
    }
}

struct PeekView: View {
    @ObservedObject var store: Store

    var body: some View {
        Text(message)
            .font(.system(size: 13, weight: .medium))
            .foregroundStyle(Color.light)
            .lineLimit(1)
            .truncationMode(.middle)
            .padding(.horizontal, 20)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var message: String {
        switch store.peek {
        case .question(let file):
            let name = (file as NSString).lastPathComponent
            return L("Do you know what changed in \(name)?", "\(name) içinde ne değişti, biliyor musun?")
        case .finished(let project, let count):
            return count == 0 ? L("\(project) is done", "\(project) bitti") : L("\(project) is done, \(count) files changed", "\(project) bitti, \(count) dosya değişti")
        case .ready:
            return L("Tap right ⌥ for lips, hold it to whisper", "Sağ ⌥: dokun dudakla, basılı tut fısılda")
        case .broken:
            return L("commands.json has a mistake, check it", "commands.json dosyasında hata var, kontrol et")
        case .note(let text):
            return text
        case nil:
            return ""
        }
    }
}

struct HomeView: View {
    @ObservedObject var store: Store

    var body: some View {
        VStack(spacing: 14) {
            HStack(alignment: .top, spacing: 28) {
                resume.frame(maxWidth: .infinity, alignment: .leading)
                TokenView(snapshot: store.snapshot, plan: store.planText, lefts: store.lefts, share: store.shareReport).frame(width: 244)
            }
            .frame(maxHeight: .infinity, alignment: .top)
            if store.marketOn { MarketView(store: store) }
            if let song = store.showsSong { SongView(store: store, song: song) }
            if !store.shelf.isEmpty { ShelfView(store: store) }
            if store.focusing { FocusView(store: store) }
            HStack(spacing: 12) {
                Text(store.notice ?? understanding)
                    .font(.system(size: 12))
                    .foregroundStyle(store.notice == nil ? Color.dim : Color.amber)
                    .lineLimit(2)
                Spacer()
                if !store.focusing {
                    Button(L("Focus, 25 min", "Odaklan, 25 dk")) { store.startFocus() }.buttonStyle(Pill(strong: false))
                }
                Button(store.asking ? L("Writing a question…", "Soru hazırlanıyor…") : L("Ask me", "Bana sor")) { store.askNow() }
                    .buttonStyle(Pill(strong: true))
                    .disabled(store.asking || !store.canAsk)
            }
        }
        .padding(.horizontal, 22)
        .padding(.top, 12)
        .padding(.bottom, 18)
    }

    private var understanding: String {
        let score = store.score
        if !store.canAsk && score.total == 0 {
            return L("Questions appear after an AI tool edits your code.", "Bir AI aracı kodunu değiştirince soru gelir.")
        }
        if score.total == 0 { return L("No answers yet in this project.", "Bu projede henüz cevabın yok.") }
        return L("You got \(score.right) of \(score.total) in this project.", "Bu projede \(score.total) sorudan \(score.right) doğru.")
    }

    @ViewBuilder private var resume: some View {
        let recent = store.snapshot.recent(Store.jobs)
        if recent.isEmpty {
            Text(L("Start an AI coding tool in any project. Your work shows up here.", "Bir projede yapay zeka aracı başlat. İşin burada görünür."))
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(Color.light)
        } else {
            VStack(alignment: .leading, spacing: 4) {
                Text(L("Latest work", "Son işler")).font(.system(size: 12)).foregroundStyle(Color.dim).frame(height: 16)
                ForEach(recent, id: \.key) { WorkRow(store: store, session: $0) }
            }
        }
    }
}

struct WorkRow: View {
    @ObservedObject var store: Store
    var session: Session
    @State private var over = false

    var body: some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 1) {
                Text(session.prompt.split(whereSeparator: \.isNewline).joined(separator: " "))
                    .font(.system(size: 13, weight: .medium)).foregroundStyle(Color.light).lineLimit(1)
                Text(line).font(.system(size: 11)).foregroundStyle(busy ? Color.amber : Color.dim).lineLimit(1)
            }
            Spacer(minLength: 0)
            if over, !session.cwd.isEmpty {
                Button { store.copyResume(session) } label: { Image(systemName: "terminal").font(.system(size: 12)).foregroundStyle(Color.light).frame(width: 26, height: 26).contentShape(Rectangle()) }
                    .buttonStyle(.plain)
                    .help(L("Copy the command that goes on with it", "Devam komutunu kopyala"))
            }
        }
        .frame(height: 36)
        .contentShape(Rectangle())
        .onHover { over = $0 }
        .onTapGesture { store.openFolder(session) }
        .help(session.prompt)
    }

    private var busy: Bool { !session.done && Date().timeIntervalSince(session.date) < 180 }

    private var line: String {
        var parts = [session.tool.title]
        if !session.cwd.isEmpty { parts.append(session.project) }
        parts.append(busy ? L("working", "çalışıyor") : since(session.date))
        if let file = session.files.last { parts.append((file as NSString).lastPathComponent) }
        return parts.joined(separator: ", ")
    }
}

func since(_ date: Date, now: Date = Date()) -> String {
    let minutes = Int(now.timeIntervalSince(date) / 60)
    if minutes < 1 { return L("just now", "az önce") }
    if minutes < 60 { return L("\(minutes) min ago", "\(minutes) dk önce") }
    if minutes < 1440 { return L("\(minutes / 60) h ago", "\(minutes / 60) sa önce") }
    return L("\(minutes / 1440) days ago", "\(minutes / 1440) gün önce")
}

struct SongView: View {
    @ObservedObject var store: Store
    var song: Song

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 1) {
                Text(song.title).font(.system(size: 13, weight: .medium)).foregroundStyle(Color.light).lineLimit(1)
                Text(store.volume.map { L("Volume \($0)%", "Ses %\($0)") } ?? [song.artist, song.app].filter { !$0.isEmpty }.joined(separator: ", "))
                    .font(.system(size: 11)).foregroundStyle(Color.dim).lineLimit(1)
            }
            Spacer(minLength: 0)
            tone("speaker.minus.fill", L("Quieter", "Ses kıs"), -10)
            tone("speaker.plus.fill", L("Louder", "Ses aç"), 10)
            key("backward.fill", L("Previous", "Önceki"), .back)
            key(song.playing ? "pause.fill" : "play.fill", song.playing ? L("Pause", "Durdur") : L("Play", "Çal"), .pause)
            key("forward.fill", L("Next", "Sıradaki"), .next)
        }
        .frame(height: 36)
    }

    @MainActor private func key(_ icon: String, _ name: String, _ move: Song.Move) -> some View {
        button(icon, name) { store.press(move) }
    }

    @MainActor private func tone(_ icon: String, _ name: String, _ step: Int) -> some View {
        button(icon, name) { store.louder(step) }
    }

    @MainActor private func button(_ icon: String, _ name: String, _ action: @escaping @MainActor () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: icon).font(.system(size: 14)).foregroundStyle(Color.light).frame(width: 32, height: 32).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(name)
    }
}

struct FocusView: View {
    @ObservedObject var store: Store

    var body: some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.system(size: 13, weight: .medium)).foregroundStyle(Color.light).lineLimit(1)
                Text(store.headOn
                    ? L("Camera on. I warn you if you look down for 30 seconds.", "Kamera açık. Başın 30 saniye eğik kalırsa uyarırım.")
                    : L("Camera off, only the timer runs.", "Kamera kapalı, sadece sayaç çalışıyor."))
                    .font(.system(size: 11)).foregroundStyle(Color.dim).lineLimit(1).minimumScaleFactor(0.8)
            }
            Spacer(minLength: 0)
            if store.headOn { Button(L("I'm taking notes", "Not alıyorum")) { store.restHead() }.buttonStyle(Pill(strong: false)) }
            Button(L("Stop", "Bitir")) { store.endFocus() }.buttonStyle(Pill(strong: false))
        }
        .frame(height: 34)
    }

    private var title: String {
        let left = L("Focus: \(store.minutes) min left", "Odak: \(store.minutes) dakika kaldı")
        return store.slips == 0 ? left : left + L(", drifted \(store.slips)x", ", \(store.slips) kez daldın")
    }
}

struct MarketView: View {
    @ObservedObject var store: Store

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if store.quotes.isEmpty {
                Text(store.quoteFailed ? L("Prices did not come. Trying again in a minute.", "Fiyatlar gelmedi. Bir dakika sonra yeniden deneyeceğim.") : L("Getting prices…", "Fiyatlar geliyor…"))
                    .font(.system(size: 12))
                    .foregroundStyle(Color.dim)
                    .frame(height: 36)
            }
            ForEach(0..<((store.quotes.count + 3) / 4), id: \.self) { row in
                HStack(spacing: 12) {
                    ForEach(0..<4, id: \.self) { column in cell(row * 4 + column) }
                }
            }
            Text(L("Yahoo Finance, may be delayed", "Yahoo Finance, gecikmeli olabilir"))
                .font(.system(size: 10))
                .foregroundStyle(Color.dim)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func cell(_ index: Int) -> some View {
        let quote = store.quotes.indices.contains(index) ? store.quotes[index] : nil
        let up = (quote?.change ?? 0) >= 0
        return VStack(alignment: .leading, spacing: 1) {
            Text(quote?.name ?? "").font(.system(size: 11)).foregroundStyle(Color.dim).lineLimit(1)
            HStack(spacing: 5) {
                Text(quote.map { Market.price($0.price, turkish: turkish) } ?? "")
                    .font(.system(size: 13, weight: .semibold)).monospacedDigit().foregroundStyle(Color.light)
                Text(quote.map { (up ? "▲ %" : "▼ %") + Market.number(abs($0.change), digits: 1, turkish: turkish) } ?? "")
                    .font(.system(size: 11)).monospacedDigit().foregroundStyle(up ? Color.ice : Color.ember)
            }
            .lineLimit(1)
            .minimumScaleFactor(0.7)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .frame(height: 36)
    }
}

struct Badge: View {
    static let width: CGFloat = 53
    var tool: Tool
    var left: Int

    var body: some View {
        HStack(spacing: 3) {
            if let icon = Self.icon(tool) {
                Image(nsImage: icon).resizable().frame(width: 15, height: 15)
            } else {
                Text(String(tool.title.prefix(2))).font(.system(size: 10, weight: .bold)).foregroundStyle(Color.dim)
            }
            Text(percent(left))
                .font(.system(size: 11, weight: .semibold))
                .monospacedDigit()
                .foregroundStyle(Self.tint(left))
                .lineLimit(1)
                .fixedSize()
        }
        .frame(width: Self.width)
    }

    static func tint(_ left: Int) -> Color { left <= 10 ? .ember : left <= 25 ? .amber : .light }

    private static var icons: [Tool: NSImage] = [:]

    static func icon(_ tool: Tool) -> NSImage? {
        if let known = icons[tool] { return known }
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        let place = ["/Applications/", home + "/Applications/"].map { $0 + tool.title + ".app" }.first { FileManager.default.fileExists(atPath: $0) }
        guard let place else { return nil }
        let icon = NSWorkspace.shared.icon(forFile: place)
        icons[tool] = icon
        return icon
    }
}

struct TokenView: View {
    var snapshot: Snapshot
    var plan: String?
    var lefts: (Tool) -> [Left]
    var share: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            HStack(spacing: 0) {
                Text(L("Tokens", "Token")).frame(maxWidth: .infinity, alignment: .leading)
                Text(L("Today", "Bugün")).frame(width: 50, alignment: .trailing)
                Text(L("7 days", "7 gün")).frame(width: 52, alignment: .trailing)
                Text(L("Left", "Kalan")).frame(width: 46, alignment: .trailing)
            }
            .font(.system(size: 12))
            .foregroundStyle(Color.dim)
            .frame(height: 16)
            ForEach(snapshot.found, id: \.self) { tool in
                let tokens = snapshot.today[tool] ?? Tokens()
                HStack(spacing: 0) {
                    Text(tool.title).foregroundStyle(snapshot.spent[tool] == nil ? Color.dim : Color.light).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                    Text(count(tokens.fresh)).foregroundStyle(tokens.fresh == 0 ? Color.dim : Color.light).frame(width: 50, alignment: .trailing)
                    Text(count(snapshot.spent[tool] ?? 0)).foregroundStyle(Color.dim).frame(width: 52, alignment: .trailing)
                    Text(least(tool).map(percent) ?? "–").foregroundStyle(least(tool).map(Badge.tint) ?? Color.dim).frame(width: 46, alignment: .trailing)
                }
                .font(.system(size: 13, weight: .medium)).monospacedDigit()
                .help(detail(tool, tokens))
            }
            if snapshot.found.isEmpty {
                Text(L("None yet", "Henüz yok")).font(.system(size: 13, weight: .medium)).foregroundStyle(Color.light)
            }
            Spacer(minLength: 0)
            HStack(spacing: 0) {
                if let plan { line(plan) }
                Spacer(minLength: 6)
                Button(action: share) { Image(systemName: "square.and.arrow.up").font(.system(size: 12, weight: .semibold)).foregroundStyle(Color.light).frame(width: 26, height: 20).contentShape(Rectangle()) }
                    .buttonStyle(.plain)
                    .disabled(snapshot.spent.isEmpty)
                    .opacity(snapshot.spent.isEmpty ? 0.35 : 1)
                    .help(L("Make a picture of my week", "Haftamın karnesini hazırla"))
            }
            week
        }
    }

    private func line(_ plan: String) -> some View {
        Text(plan)
            .font(.system(size: 11)).monospacedDigit().foregroundStyle(Color.ice).lineLimit(1).minimumScaleFactor(0.7)
            .help(L("Everything you do with Claude on this account, chats included", "Bu hesapta Claude ile yaptığın her şey, sohbetler dahil"))
    }

    private func count(_ tokens: Int) -> String {
        tokens == 0 ? "–" : short(tokens, turkish: turkish)
    }

    private func least(_ tool: Tool) -> Int? {
        lefts(tool).first?.least()
    }

    private func detail(_ tool: Tool, _ tokens: Tokens) -> String {
        var lines = lefts(tool).map { L("Left in ", "Kalan ") + $0.text(renews: true) }
        if tokens == Tokens() {
            lines.append(tool == .claude
                ? L("The Claude app does not write token counts to this Mac, so follow what is left. Only Claude Code tokens can be counted.",
                    "Claude uygulaması token sayısını Mac'e yazmıyor, o yüzden kalana bak. Yalnız Claude Code token'ı sayılabiliyor.")
                : L("No tokens today", "Bugün token yok"))
        } else {
            lines.append(L("Today: input \(tokens.input), output \(tokens.output), read from cache \(tokens.cached)",
                           "Bugün: girdi \(tokens.input), çıktı \(tokens.output), önbellekten okunan \(tokens.cached)"))
        }
        return lines.joined(separator: "\n")
    }

    private var week: some View {
        let top = Double(max(snapshot.week.max() ?? 0, 1))
        return HStack(alignment: .bottom, spacing: 5) {
            ForEach(0..<7, id: \.self) { day in
                VStack(spacing: 3) {
                    RoundedRectangle(cornerRadius: 2)
                        .fill(day == 6 ? Color.ice : Color.dim.opacity(0.45))
                        .frame(height: max(2, 34 * Double(snapshot.week[day]) / top))
                    Text(name(of: day)).font(.system(size: 10)).foregroundStyle(day == 6 ? Color.light : Color.dim)
                }
                .help(short(snapshot.week[day], turkish: turkish))
            }
        }
        .frame(height: 52, alignment: .bottom)
    }

    private func name(of day: Int) -> String {
        let date = Calendar.current.date(byAdding: .day, value: day - 6, to: Date()) ?? Date()
        var calendar = Calendar.current
        calendar.locale = Locale(identifier: turkish ? "tr" : "en")
        return calendar.shortWeekdaySymbols[calendar.component(.weekday, from: date) - 1]
    }
}

struct QuizView: View {
    @ObservedObject var store: Store

    var body: some View {
        if let quiz = store.quiz {
            VStack(alignment: .leading, spacing: 8) {
                HStack(alignment: .top, spacing: 14) {
                    Text(quiz.question)
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(Color.light)
                        .lineLimit(3)
                        .minimumScaleFactor(0.85)
                        .frame(maxWidth: .infinity, minHeight: 42, alignment: .leading)
                    if store.picked == nil {
                        VStack(spacing: 6) {
                            Button(L("Skip", "Geç")) { store.endQuiz() }.buttonStyle(Pill(strong: false))
                            if store.lipsOn { MouthView(lips: store.lips).frame(width: 52, height: 26) }
                        }
                    }
                }
                ForEach(quiz.options.indices, id: \.self) { index in
                    Button { store.pick(index) } label: { row(quiz, index) }
                        .buttonStyle(.plain)
                }
                if store.picked != nil {
                    HStack(alignment: .top, spacing: 14) {
                        Text(quiz.why)
                            .font(.system(size: 13))
                            .foregroundStyle(Color.light)
                            .lineLimit(4)
                            .minimumScaleFactor(0.85)
                        Spacer(minLength: 0)
                        VStack(spacing: 6) {
                            Button(store.studying ? L("Next", "Sıradaki") : L("Got it", "Anladım")) { store.endQuiz() }.buttonStyle(Pill(strong: true))
                            if store.studying { Button(L("Finish", "Bitir")) { store.endStudy() }.buttonStyle(Pill(strong: false)) }
                        }
                    }
                    .padding(.top, 4)
                    .transition(.opacity)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 22)
            .padding(.top, 10)
        } else if store.studying {
            VStack(spacing: 14) {
                Signal(working: true, waiting: false)
                Text(L("Writing questions from your notes…", "Notlarından soru hazırlıyorum…"))
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(Color.light)
                Button(L("Finish", "Bitir")) { store.endStudy() }.buttonStyle(Pill(strong: false))
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func row(_ quiz: Quiz, _ index: Int) -> some View {
        let answered = store.picked != nil
        let right = answered && index == quiz.answer
        let wrong = answered && index == store.picked && index != quiz.answer
        let leaning = !answered && store.leaning == index
        let tint: Color = right ? .ice : wrong ? .ember : leaning ? .amber : .light
        return HStack {
            if store.lipsOn {
                Text(LipReader.quiz[index])
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(leaning ? Color.amber : Color.dim)
                    .frame(width: 38, alignment: .leading)
            }
            Text(quiz.options[index])
                .font(.system(size: 13, weight: right ? .semibold : .regular))
                .foregroundStyle(tint)
                .lineLimit(1)
                .minimumScaleFactor(0.75)
            Spacer()
            if right { Image(systemName: "checkmark").foregroundStyle(tint) }
            if wrong { Image(systemName: "xmark").foregroundStyle(tint) }
        }
        .font(.system(size: 12, weight: .bold))
        .padding(.horizontal, 12)
        .frame(height: 34)
        .background(RoundedRectangle(cornerRadius: 9).fill(tint.opacity(right || wrong || leaning ? 0.18 : 0.09)))
        .contentShape(Rectangle())
        .opacity(answered && !right && !wrong ? 0.45 : 1)
    }
}

struct MouthView: View {
    @ObservedObject var lips: LipReader

    var body: some View {
        if lips.problem != nil {
            Image(systemName: "video.slash").font(.system(size: 13)).foregroundStyle(Color.ember)
        } else {
            Canvas { context, size in
                guard let mouth = lips.mouth else { return }
                let unit = size.width / 1.15
                let color: Color = lips.missed ? .ember : lips.speaking ? .amber : .light
                for (points, width) in [(mouth.outer, 1.8), (mouth.inner, 1.2)] {
                    var path = Path()
                    path.addLines(points.map { CGPoint(x: size.width / 2 + $0.x * unit, y: size.height / 2 - $0.y * unit) })
                    path.closeSubpath()
                    context.stroke(path, with: .color(color), lineWidth: width * max(1, size.width / 90))
                }
            }
        }
    }
}

struct TrainView: View {
    @ObservedObject var store: Store
    @ObservedObject var lips: LipReader

    var body: some View {
        VStack(spacing: 10) {
            if let problem = lips.problem {
                message(problem == .denied
                    ? L("Kavra cannot use the camera. Allow it in System Settings, Privacy and Security, Camera.",
                        "Kavra kamerayı kullanamıyor. Sistem Ayarları, Gizlilik ve Güvenlik, Kamera bölümünden izin ver.")
                    : L("No camera found.", "Kamera bulunamadı."))
                Button(L("Close", "Kapat")) { store.endTraining(use: false) }.buttonStyle(Pill(strong: true))
            } else if let result = lips.result {
                let good = result.right * 10 >= result.total * 8
                message(good
                    ? L("Kavra can tell your words apart: \(result.right) of \(result.total) correct in its own check.",
                        "Kavra kelimelerini ayırt ediyor: kendi denemesinde \(result.total) kelimeden \(result.right) doğru.")
                    : L("Your words look too alike: \(result.right) of \(result.total). Most mixed up: \(result.mixed ?? "-")",
                        "Kelimeler birbirine karışıyor: \(result.total) kelimeden \(result.right). En çok karışan: \(result.mixed ?? "-")"))
                HStack(spacing: 8) {
                    Button(L("Try again", "Tekrar dene")) { lips.trainAgain() }.buttonStyle(Pill(strong: !good))
                    Button(L("Use it", "Kullan")) { store.endTraining(use: true) }.buttonStyle(Pill(strong: good))
                }
            } else {
                Text(hint)
                    .font(.system(size: 12))
                    .foregroundStyle(lips.mouth == nil || lips.stuck ? Color.amber : Color.dim)
                Text(lips.word).font(.system(size: 28, weight: .semibold)).foregroundStyle(Color.light)
                MouthView(lips: lips).frame(width: 170, height: 72)
                HStack(spacing: 8) {
                    Text("\(lips.step + 1) / \(lips.total)").font(.system(size: 12)).monospacedDigit().foregroundStyle(Color.dim)
                    Spacer()
                    Button(L("Redo last", "Öncekini sil")) { lips.undo() }.buttonStyle(Pill(strong: false)).disabled(lips.step == 0)
                    Button(L("Cancel", "Vazgeç")) { store.endTraining(use: false) }.buttonStyle(Pill(strong: false))
                }
            }
        }
        .padding(.horizontal, 22)
        .padding(.top, 10)
        .padding(.bottom, 16)
        .frame(maxHeight: .infinity)
    }

    private var hint: String {
        if lips.mouth == nil { return L("Look at the camera", "Kameraya bak") }
        if lips.stuck { return L("Didn't catch it. Move closer and open your mouth more", "Yakalayamadım. Yaklaş, ağzını daha belirgin aç") }
        return L("Say this without sound, then close your mouth", "Sesini çıkarmadan söyle, sonra ağzını kapat")
    }

    private func message(_ text: String) -> some View {
        Text(text)
            .font(.system(size: 15, weight: .medium))
            .foregroundStyle(Color.light)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
    }
}

struct PilotView: View {
    @ObservedObject var store: Store
    @ObservedObject var pilot: Pilot

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top, spacing: 14) {
                ScrollView {
                    Text(headline)
                        .font(.system(size: pilot.chosen == nil ? 14 : 12, weight: .medium))
                        .foregroundStyle(pilot.waiting ? Color.amber : Color.light)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(height: 78 + 40 * CGFloat(3 - max(1, count)))
                VStack(spacing: 6) {
                    MouthView(lips: store.lips).frame(width: 60, height: 30)
                    if pilot.busy || pilot.hearing { Signal(working: true, waiting: false) }
                }
            }
            ForEach(0..<max(1, count), id: \.self) { index in row(index) }
            HStack(spacing: 8) {
                Text(hint).font(.system(size: 12)).foregroundStyle(Color.dim).lineLimit(1).minimumScaleFactor(0.8)
                Spacer()
                if pilot.offer != nil { Button(L("Learn this", "Bunu öğren")) { store.learn() }.buttonStyle(Pill(strong: true)) }
                if pilot.waiting { Button(L("Run", "Çalıştır")) { pilot.go() }.buttonStyle(Pill(strong: true)) }
                if pilot.plan?.options.isEmpty == false, !pilot.busy { Button(L("Something else", "Başka öner")) { pilot.skip() }.buttonStyle(Pill(strong: false)) }
                Button(L("Stop", "Dur")) { store.closePilot() }.buttonStyle(Pill(strong: false))
            }
        }
        .padding(.horizontal, 22)
        .padding(.top, 10)
        .padding(.bottom, 16)
    }

    private var count: Int { pilot.plan?.options.count ?? 0 }

    @MainActor @ViewBuilder private func row(_ index: Int) -> some View {
        if let options = pilot.plan?.options, options.indices.contains(index) {
            let chosen = pilot.chosen == index
            Button { pilot.choose(index) } label: {
                HStack {
                    Text(LipReader.quiz[index]).font(.system(size: 12, weight: .semibold)).foregroundStyle(chosen ? Color.amber : Color.dim).frame(width: 38, alignment: .leading)
                    Text(options[index].label).font(.system(size: 13, weight: chosen ? .semibold : .regular)).foregroundStyle(chosen ? Color.amber : Color.light).lineLimit(1).minimumScaleFactor(0.75)
                    Spacer()
                }
                .padding(.horizontal, 12)
                .frame(height: 32)
                .background(RoundedRectangle(cornerRadius: 9).fill(chosen ? Color.amber.opacity(0.18) : Color.light.opacity(0.09)))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(pilot.busy)
        } else {
            Spacer(minLength: 0).frame(height: 32)
        }
    }

    private var headline: String {
        if let note = pilot.note { return note }
        if pilot.hearing { return pilot.goal.isEmpty ? L("Whisper what you want…", "Ne istediğini fısılda…") : pilot.goal }
        if let option = pilot.chosenOption { return option.explain(in: pilot.scene, turkish: turkish) }
        if let plan = pilot.plan { return plan.say }
        return pilot.goal.isEmpty ? L("Looking at the screen…", "Ekrana bakıyorum…") : pilot.goal
    }

    private var hint: String {
        if pilot.hearing { return L("Let go of ⌥ when you are done", "Bitince ⌥ tuşunu bırak") }
        if pilot.busy { return L("Working", "Çalışıyorum") }
        if pilot.waiting { return L("Say \"okay\" to run, \"skip\" for another way", "\"Tamam\" çalıştırır, \"geç\" başka yol önerir") }
        if let offer = pilot.offer { return L("\"One\" saves this as \"\(offer)\"", "\"Bir\" bunu \"\(offer)\" adıyla öğrenir") }
        if pilot.plan?.done == true { return L("Say \"okay\" to close", "\"Tamam\" kapatır") }
        return L("Say the number, or hold ⌥ and whisper", "Numarayı söyle ya da ⌥ basılı tutup fısılda")
    }
}

struct ListenView: View {
    @ObservedObject var store: Store
    @ObservedObject var lips: LipReader

    var body: some View {
        VStack(spacing: 12) {
            HStack(spacing: 16) {
                MouthView(lips: lips).frame(width: 84, height: 40)
                Text(line)
                    .font(.system(size: store.pending?.steps == nil ? 14 : 12, weight: .medium))
                    .foregroundStyle(store.pending == nil ? Color.light : Color.amber)
                    .lineLimit(store.pending?.steps == nil ? 2 : 8)
                    .minimumScaleFactor(0.7)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if store.pending == nil, !store.untaught.isEmpty {
                    Button(L("Teach \(store.untaught.count) more", "\(store.untaught.count) komut öğret")) { store.trainCommands(all: false) }
                        .buttonStyle(Pill(strong: false))
                }
            }
            VStack(spacing: 4) {
                ForEach(0..<((store.commands.count + 2) / 3), id: \.self) { row in
                    HStack(spacing: 8) {
                        ForEach(0..<3, id: \.self) { column in
                            word(at: row * 3 + column)
                        }
                    }
                }
            }
        }
        .padding(.horizontal, 22)
        .padding(.top, 10)
        .padding(.bottom, 16)
    }

    private func word(at index: Int) -> some View {
        let command = store.commands.indices.contains(index) ? store.commands[index] : nil
        let chosen = command != nil && command == store.pending
        return Text(command?.say ?? "")
            .font(.system(size: 13, weight: chosen ? .semibold : .regular))
            .foregroundStyle(chosen ? Color.amber : Color.light)
            .opacity(command.map { store.untaught.contains($0.say) } == true ? 0.35 : 1)
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
            .frame(height: 22)
    }

    private var line: String {
        if let problem = lips.problem {
            return problem == .denied
                ? L("Allow the camera in System Settings, Privacy and Security.", "Sistem Ayarları, Gizlilik ve Güvenlik bölümünden kameraya izin ver.")
                : L("No camera found.", "Kamera bulunamadı.")
        }
        if let pending = store.pending {
            switch pending.action {
            case "ask": return L("Ask me a question about my code", "Kodum hakkında soru sor")
            case "convert": return L("Convert the file selected in Finder", "Finder'da seçili dosyayı dönüştür")
            case Song.Move.next.rawValue: return L("Skip to the next song", "Sıradaki şarkıya geç")
            case Song.Move.pause.rawValue: return L("Pause or play the music", "Müziği durdur ya da başlat")
            case Song.Move.back.rawValue: return L("Go back a song", "Önceki şarkıya dön")
            case "pilot": return L("Suggest three things to do here", "Burada yapılacak üç şey öner")
            default:
                if let show = pending.rehearsal {
                    let wait = show.option.risk(in: show.scene) == .free ? "" : L("Say \"okay\" to run.\n", "\"Tamam\" dersen çalışır.\n")
                    return wait + show.option.explain(in: show.scene, turkish: turkish)
                }
                return pending.waits ? L("Say \"okay\" to press \(pending.summary)", "\"Tamam\" dersen basılır: \(pending.summary)") : pending.summary
            }
        }
        if lips.missed { return L("Didn't get that, say it again", "Anlamadım, tekrar söyle") }
        if let notice = store.notice { return notice }
        return L("\(store.placeName): mouth a command, or hold ⌥ and whisper", "\(store.placeName): komutu dudağınla söyle ya da ⌥ basılı tutup fısılda")
    }
}

struct HoleView: View {
    @ObservedObject var store: Store
    @Environment(\.accessibilityReduceMotion) private var still

    @ViewBuilder var body: some View {
        if store.choices.isEmpty {
            HStack(spacing: 0) {
                hole
                if store.canShelve { rack.opacity(store.swallowed == nil ? 1 : 0) }
            }
        } else {
            list
        }
    }

    static let shelfEdge: CGFloat = 124

    private var rack: some View {
        VStack(spacing: 8) {
            Image(systemName: "tray.and.arrow.down").font(.system(size: 26)).foregroundStyle(store.overShelf ? Color.black : Color.ice)
            Text(L("Keep on the shelf", "Rafa koy")).font(.system(size: 13, weight: .medium)).foregroundStyle(store.overShelf ? Color.black : Color.light)
        }
        .frame(width: 150)
        .frame(maxHeight: .infinity)
        .background(RoundedRectangle(cornerRadius: 14).fill(store.overShelf ? Color.ice : Color.light.opacity(0.09)))
        .padding(.top, 14)
        .padding(.bottom, 16)
        .padding(.trailing, 16)
    }

    @MainActor private var list: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 12) {
                Text(headline)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(store.outcome == nil ? Color.light : Color.ice)
                    .lineLimit(2)
                    .minimumScaleFactor(0.8)
                    .frame(maxWidth: .infinity, minHeight: 34, alignment: .leading)
                if store.converting { Signal(working: true, waiting: false) }
                if store.lipsOn || store.commandsOn { MouthView(lips: store.lips).frame(width: 52, height: 26) }
            }
            ForEach(store.shown.indices, id: \.self) { index in
                Button { store.convert(index) } label: {
                    HStack {
                        Text(LipReader.quiz[index]).font(.system(size: 12, weight: .semibold)).foregroundStyle(Color.dim).frame(width: 38, alignment: .leading)
                        Text(store.shown[index].label).font(.system(size: 13)).foregroundStyle(Color.light).lineLimit(1)
                        Spacer()
                    }
                    .padding(.horizontal, 12)
                    .frame(height: 34)
                    .background(RoundedRectangle(cornerRadius: 9).fill(Color.light.opacity(0.09)))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(store.converting)
            }
            if store.choices.count > 3 {
                HStack {
                    Spacer()
                    Button(L("\"Skip\": more choices", "\"Geç\": diğer seçenekler")) { store.morePages() }
                        .buttonStyle(Pill(strong: false))
                        .disabled(store.converting)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 22)
        .padding(.top, 8)
    }

    private var headline: String {
        if store.converting { return store.stage }
        if let outcome = store.outcome { return outcome }
        return store.copied ? L("Prompt copied. Anything else with this file?", "Prompt kopyalandı. Bu dosyayla başka ne yapayım?") : L("What should it become?", "Neye dönüşsün?")
    }

    private var label: String {
        if store.swallowed == nil { return L("Drop an error, document, picture or video", "Hatayı, belgeyi, resmi ya da videoyu bırak") }
        return store.copied ? L("Prompt copied. Paste it into your AI tool.", "Prompt kopyalandı. AI aracına yapıştır.") : ""
    }

    private var hole: some View {
        VStack(spacing: 0) {
            TimelineView(.animation(paused: still)) { time in
                Canvas { context, size in
                    draw(&context, size, at: time.date)
                }
            }
            Text(label)
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(store.swallowed == nil ? Color.dim : Color.light)
                .padding(.bottom, 18)
        }
    }

    private func draw(_ context: inout GraphicsContext, _ size: CGSize, at date: Date) {
        let now = date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 10_000)
        let since = store.swallowed.map { date.timeIntervalSince($0) } ?? 0
        let pull = store.swallowed == nil ? 1 : max(0, 1 - since / 0.9)
        let center = CGPoint(x: size.width / 2, y: size.height / 2 + 4)
        let core = 26.0

        func particles(front: Bool) {
            for index in 0..<520 {
                let seed = Double(index)
                let spread = (seed * 0.61803398875).truncatingRemainder(dividingBy: 1)
                let radius = core * 1.35 + spread * 120 * pull
                let speed = 2.6 * pow(core * 1.35 / (core * 1.35 + spread * 120), 1.5)
                let angle = seed * 4.74303 + (now + since * 2) * speed
                let depth = sin(angle)
                if (depth > 0) != front { continue }
                let x = center.x + cos(angle) * radius
                let y = center.y + depth * radius * 0.26
                let toward = (1 + cos(angle)) / 2
                let dot = (0.5 + (1 - spread) * 0.9) * (0.8 + 0.25 * depth)
                let color = Color(red: 1 - 0.51 * toward, green: 0.70 + 0.03 * toward, blue: 0.34 + 0.66 * toward)
                let fade = (1 - spread * 0.75) * (store.swallowed == nil ? 1 : max(0, 1 - since / 1.1))
                context.fill(Path(ellipseIn: CGRect(x: x - dot, y: y - dot, width: dot * 2, height: dot * 2)), with: .color(color.opacity(fade)))
            }
        }

        particles(front: false)
        let disk = Path(ellipseIn: CGRect(x: center.x - core, y: center.y - core, width: core * 2, height: core * 2))
        let flash = store.swallowed == nil ? 0 : max(0, 1 - abs(since - 0.9) / 0.5)
        var halo = context
        halo.addFilter(.blur(radius: 7 + flash * 10))
        halo.stroke(disk, with: .color(.light.opacity(0.55 + flash * 0.45)), lineWidth: 4 + flash * 10)
        context.fill(disk, with: .color(.black))
        context.stroke(disk, with: .color(.light), lineWidth: 1.4)
        particles(front: true)
    }
}

struct Pill: ButtonStyle {
    var strong: Bool
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 12, weight: .semibold))
            .foregroundStyle(strong ? Color.black : Color.light)
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, 12)
            .frame(height: 26)
            .background(Capsule().fill(strong ? Color.light : Color.light.opacity(0.13)))
            .opacity(!enabled ? 0.4 : configuration.isPressed ? 0.7 : 1)
            .contentShape(Capsule())
    }
}
