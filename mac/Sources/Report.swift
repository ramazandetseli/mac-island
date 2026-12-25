import SwiftUI

struct Report: Equatable {
    var days: [Int]
    var tools: [(tool: Tool, tokens: Int)]
    var projects: Int
    var end: Date

    static func == (a: Report, b: Report) -> Bool {
        a.days == b.days && a.projects == b.projects && a.tools.map(\.tokens) == b.tools.map(\.tokens) && a.tools.map(\.tool) == b.tools.map(\.tool)
    }

    init(_ snapshot: Snapshot, end: Date = Date()) {
        self.end = end
        days = snapshot.week
        tools = snapshot.spent.filter { $0.value > 0 }.map { (tool: $0.key, tokens: $0.value) }.sorted { $0.tokens > $1.tokens }
        let start = Calendar.current.date(byAdding: .day, value: -6, to: Calendar.current.startOfDay(for: end)) ?? end
        projects = Set(snapshot.sessions.filter { $0.date >= start && !$0.cwd.isEmpty }.map(\.cwd)).count
    }

    var total: Int { days.reduce(0, +) }

    var window: Int {
        let most = Double(days.max() ?? 0)
        for size in [1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8] {
            for step in [1, 1.5, 2, 2.5, 3, 4, 5, 7.5] where most / (size * step) <= 70 { return Int(size * step) }
        }
        return 1_000_000_000
    }

    func lit(_ day: Int) -> Int {
        days[day] == 0 ? 0 : max(1, Int((Double(days[day]) / Double(window)).rounded()))
    }

    var title: String {
        L("This week I used \(Self.words(total)) tokens of AI.", "Bu hafta yapay zekaya \(Self.words(total)) token harcadım.")
    }

    var story: String {
        var parts: [String] = []
        let novels = total / 100_000
        if novels > 1 { parts.append(L("About as long as \(novels) novels.", "Yaklaşık \(novels) roman uzunluğunda.")) }
        if let most = days.max(), most > 0, let day = days.lastIndex(of: most) {
            let work = projects > 1 ? L(" and I worked on \(projects)\u{A0}projects", ", \(projects)\u{A0}projede çalıştım") : ""
            parts.append(L("My busiest day was \(name(day))", "En yoğun günüm \(name(day))") + work + ".")
        }
        return parts.joined(separator: " ")
    }

    private func date(_ day: Int) -> Date { Calendar.current.date(byAdding: .day, value: day - 6, to: end) ?? end }

    private func name(_ day: Int) -> String {
        let index = Calendar.current.component(.weekday, from: date(day)) - 1
        return turkish ? ["pazardı", "pazartesiydi", "salıydı", "çarşambaydı", "perşembeydi", "cumaydı", "cumartesiydi"][index]
            : ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"][index]
    }

    func label(_ day: Int) -> String {
        let index = Calendar.current.component(.weekday, from: date(day)) - 1
        return turkish ? ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"][index] : ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][index]
    }

    var span: String {
        let form = DateFormatter()
        form.locale = Locale(identifier: turkish ? "tr" : "en")
        let same = Calendar.current.isDate(date(0), equalTo: end, toGranularity: .month)
        form.dateFormat = turkish ? (same ? "d" : "d MMMM") : "MMMM d"
        let first = form.string(from: date(0))
        form.dateFormat = turkish ? "d MMMM yyyy" : (same ? "d, yyyy" : "MMMM d, yyyy")
        return first + (same ? "–" : " – ") + form.string(from: end)
    }

    static func words(_ number: Int) -> String {
        let units: [(Double, String)] = [(1e9, L("billion", "milyar")), (1e6, L("million", "milyon")), (1e3, L("thousand", "bin"))]
        guard let (size, unit) = units.first(where: { Double(number) >= $0.0 * 0.9995 }) else { return "\(number)" }
        let value = Double(number) / size
        var text = String(format: value < 99.95 && size > 1e3 || value < 9.95 ? "%.1f" : "%.0f", value)
        if text.hasSuffix(".0") { text = String(text.dropLast(2)) }
        return (turkish ? text.replacingOccurrences(of: ".", with: ",") : text) + "\u{A0}" + unit
    }
}

struct ReportCard: View {
    static let size = CGSize(width: 1080, height: 1350)
    static let columns = 5
    var report: Report

    private var tools: [(tool: Tool, tokens: Int)] { Array(report.tools.prefix(4)) }
    private var ground: CGFloat { 930 + CGFloat(4 - tools.count) * 62 }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.black
            LinearGradient(stops: [
                .init(color: Color(red: 0.016, green: 0.024, blue: 0.047), location: 0),
                .init(color: Color(red: 0.043, green: 0.078, blue: 0.157), location: 0.45),
                .init(color: Color(red: 0.114, green: 0.141, blue: 0.267), location: 0.72),
                .init(color: Color(red: 0.290, green: 0.227, blue: 0.333), location: 0.88),
                .init(color: Color(red: 0.725, green: 0.455, blue: 0.290), location: 0.98),
                .init(color: .amber, location: 1),
            ], startPoint: .top, endPoint: .bottom)
            .frame(width: Self.size.width, height: ground)
            Canvas { context, _ in city(&context) }
            NotchShape(flare: 12, corner: 26).fill(Color.black).frame(width: 300, height: 66).offset(x: 390)
            Text(verbatim: "Kavra").font(.system(size: 27, weight: .semibold)).foregroundStyle(Color.light)
                .frame(width: Self.size.width, height: 62)
            VStack(alignment: .leading, spacing: 28) {
                Text(report.title).font(.system(size: 78, weight: .semibold)).tracking(-1.6).foregroundStyle(Color.light)
                Text(report.story).font(.system(size: 32)).lineSpacing(6).foregroundStyle(Color(red: 0.72, green: 0.76, blue: 0.83))
            }
            .frame(width: 920, alignment: .leading)
            .offset(x: 80, y: 146)
            VStack(spacing: 0) { ForEach(tools, id: \.tool) { row($0.tool, $0.tokens) } }
                .frame(width: 920)
                .offset(x: 80, y: ground + 66)
            HStack {
                Text(report.span)
                Spacer()
                Text(L("Each lit window is \(Report.words(report.window)) tokens", "Yanan her pencere \(Report.words(report.window)) token"))
            }
            .font(.system(size: 26)).foregroundStyle(Color.dim)
            .frame(width: 920)
            .offset(x: 80, y: 1268)
        }
        .frame(width: Self.size.width, height: Self.size.height)
        .environment(\.colorScheme, .dark)
    }

    private func row(_ tool: Tool, _ tokens: Int) -> some View {
        HStack(spacing: 20) {
            if let icon = Badge.icon(tool) {
                Image(nsImage: icon).resizable().frame(width: 46, height: 46)
            } else {
                Text(String(tool.title.prefix(2))).font(.system(size: 20, weight: .bold)).foregroundStyle(Color.light)
                    .frame(width: 40, height: 40)
                    .background(RoundedRectangle(cornerRadius: 9).fill(Color.light.opacity(0.16)))
                    .frame(width: 46, height: 46)
            }
            Text(tool.title).font(.system(size: 32, weight: .medium))
            Spacer()
            Text(short(tokens, turkish: turkish)).font(.system(size: 32, weight: .semibold)).monospacedDigit()
        }
        .foregroundStyle(Color.light)
        .frame(height: 62)
    }

    private func city(_ context: inout GraphicsContext) {
        let pane = CGSize(width: 12, height: 15)
        let gap = CGSize(width: 10, height: 11)
        let width = CGFloat(Self.columns) * (pane.width + gap.width) - gap.width + 28
        let step = (920 - width) / 6
        for day in 0..<7 {
            let left = 80 + CGFloat(day) * step
            let lit = report.lit(day)
            let rows = (lit + Self.columns - 1) / Self.columns
            if rows > 0 {
                let height = CGFloat(rows) * (pane.height + gap.height) + gap.height + 8
                context.fill(Path(CGRect(x: left, y: ground - height, width: width, height: height)), with: .color(Color(red: 0.024, green: 0.035, blue: 0.063)))
                var on = Path()
                var off = Path()
                for index in 0..<(rows * Self.columns) {
                    let spot = CGRect(x: left + 14 + CGFloat(index % Self.columns) * (pane.width + gap.width),
                                      y: ground - CGFloat(index / Self.columns + 1) * (pane.height + gap.height),
                                      width: pane.width, height: pane.height)
                    if index < lit { on.addRect(spot) } else { off.addRect(spot) }
                }
                context.fill(off, with: .color(.white.opacity(0.07)))
                let color = Self.color(Double(day) / 6)
                context.drawLayer { layer in
                    layer.addFilter(.shadow(color: color.opacity(0.8), radius: 5))
                    layer.fill(on, with: .color(color))
                }
            }
            context.draw(Text(report.label(day)).font(.system(size: 26, weight: .medium)).foregroundColor(day == 6 ? .light : .dim),
                         at: CGPoint(x: left + width / 2, y: ground + 34))
        }
    }

    private static func color(_ share: Double) -> Color {
        let (amber, light, ice) = ((1.0, 0.70, 0.34), (0.93, 0.95, 0.98), (0.49, 0.73, 1.0))
        let (from, to, part) = share < 0.5 ? (amber, light, share * 2) : (light, ice, share * 2 - 1)
        return Color(red: from.0 + (to.0 - from.0) * part, green: from.1 + (to.1 - from.1) * part, blue: from.2 + (to.2 - from.2) * part)
    }

    @MainActor static func png(_ report: Report) -> Data? {
        let renderer = ImageRenderer(content: ReportCard(report: report))
        renderer.scale = 1
        guard let image = renderer.cgImage else { return nil }
        return NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
    }
}
