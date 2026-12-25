import SwiftUI

struct Grip: NSViewRepresentable {
    var files: [URL]
    var taken: ([URL]) -> Void

    func makeNSView(context: Context) -> GripView { GripView(frame: .zero) }

    func updateNSView(_ view: GripView, context: Context) {
        view.files = files
        view.taken = taken
    }
}

final class GripView: NSView, NSDraggingSource {
    var files: [URL] = []
    var taken: ([URL]) -> Void = { _ in }

    private static var dragging: GripView?
    private var pressed: NSEvent?
    private var carried: [URL] = []

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseDown(with event: NSEvent) {
        pressed = event
    }

    override func mouseUp(with event: NSEvent) {
        pressed = nil
    }

    override func mouseDragged(with event: NSEvent) {
        guard let pressed, hypot(event.locationInWindow.x - pressed.locationInWindow.x, event.locationInWindow.y - pressed.locationInWindow.y) > 4 else { return }
        self.pressed = nil
        carried = files.filter { FileManager.default.fileExists(atPath: $0.path) }
        guard !carried.isEmpty else { return }
        let point = convert(pressed.locationInWindow, from: nil)
        let items = carried.enumerated().map { index, file -> NSDraggingItem in
            let item = NSDraggingItem(pasteboardWriter: file as NSURL)
            let shift = CGFloat(min(index, 5)) * 5
            item.setDraggingFrame(NSRect(x: point.x - 20 + shift, y: point.y - 20 - shift, width: 40, height: 40), contents: NSWorkspace.shared.icon(forFile: file.path))
            return item
        }
        Self.dragging = self
        beginDraggingSession(with: items, event: pressed, source: self)
    }

    func draggingSession(_ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext) -> NSDragOperation { .copy }

    func draggingSession(_ session: NSDraggingSession, endedAt screenPoint: NSPoint, operation: NSDragOperation) {
        if !operation.isEmpty { taken(carried) }
        Self.dragging = nil
    }
}

struct ShelfView: View {
    @ObservedObject var store: Store

    var body: some View {
        HStack(spacing: 6) {
            if store.shelf.count > 1 {
                tile(name: L("All \(store.shelf.count)", "Hepsi, \(store.shelf.count)"), files: store.shelf) {
                    Image(systemName: "square.stack").font(.system(size: 20)).foregroundStyle(Color.ice)
                }
            }
            ForEach(Array(store.shelf.prefix(4)), id: \.self) { file in
                tile(name: file.lastPathComponent, files: [file]) {
                    Image(nsImage: NSWorkspace.shared.icon(forFile: file.path)).resizable()
                }
            }
            Spacer(minLength: 0)
            Button("AirDrop") { store.airDrop() }.buttonStyle(Pill(strong: false))
            Button(L("Clear", "Boşalt")) { store.clearShelf() }.buttonStyle(Pill(strong: false))
        }
        .frame(height: 54)
    }

    @MainActor private func tile<Icon: View>(name: String, files: [URL], @ViewBuilder icon: () -> Icon) -> some View {
        VStack(spacing: 3) {
            icon().frame(width: 32, height: 32)
            Text(name).font(.system(size: 10)).foregroundStyle(Color.dim).lineLimit(1).truncationMode(.middle)
        }
        .frame(width: 58, height: 54)
        .overlay(Grip(files: files) { store.taken($0) })
        .help(L("Drag it where you need it", "İstediğin yere sürükle"))
    }
}
