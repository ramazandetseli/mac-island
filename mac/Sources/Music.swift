import Foundation

enum Player: String, CaseIterable {
    case spotify = "com.spotify.client"
    case music = "com.apple.Music"

    var title: String { self == .spotify ? "Spotify" : "Apple Music" }

    var channel: String {
        self == .spotify ? "com.spotify.client.PlaybackStateChanged" : "com.apple.Music.playerInfo"
    }

    func tell(_ words: String) -> String {
        "tell application id \"\(rawValue)\" to \(words)"
    }

    var question: String {
        """
        tell application id "\(rawValue)"
            if player state is playing then
                set mood to "Playing"
            else if player state is paused then
                set mood to "Paused"
            else
                return ""
            end if
            return mood & linefeed & (name of current track) & linefeed & (artist of current track)
        end tell
        """
    }
}

struct Song: Equatable {
    enum Move: String, CaseIterable {
        case next = "music next", pause = "music pause", back = "music back"

        var words: String {
            switch self {
            case .next: return "next track"
            case .pause: return "playpause"
            case .back: return "previous track"
            }
        }

        var number: Int {
            switch self {
            case .pause: return 2
            case .next: return 4
            case .back: return 5
            }
        }

        var key: Int {
            switch self {
            case .pause: return 16
            case .next: return 17
            case .back: return 18
            }
        }
    }

    var player: Player?
    var app: String
    var title: String
    var artist: String
    var playing: Bool

    init?(player: Player, info: [AnyHashable: Any]) {
        self.init(player: player, state: info["Player State"] as? String, title: info["Name"] as? String, artist: info["Artist"] as? String)
    }

    init?(player: Player, answer: String) {
        let lines = answer.components(separatedBy: "\n")
        guard lines.count >= 3 else { return nil }
        self.init(player: player, state: lines[0], title: lines[1], artist: lines[2])
    }

    private init?(player: Player, state: String?, title: String?, artist: String?) {
        guard let state, state == "Playing" || state == "Paused", let title, !title.isEmpty else { return nil }
        self.player = player
        app = player.title
        self.title = title
        self.artist = artist ?? ""
        playing = state == "Playing"
    }

    init?(_ line: Feed.Line) {
        guard let title = line.title, !title.isEmpty else { return nil }
        self.title = title
        artist = line.artist ?? ""
        app = line.app ?? ""
        playing = line.playing ?? false
    }

    static func newest(_ heard: Song?, from player: Player, over current: Song?) -> Song? {
        guard let current, current.player != player else { return heard }
        if let heard, heard.playing || !current.playing { return heard }
        return current
    }
}

enum Feed {
    struct Line: Decodable, Equatable {
        var title: String?
        var artist: String?
        var app: String?
        var playing: Bool?
        var missing: Bool?
    }

    static func read(_ buffer: inout Data) -> Line? {
        guard let end = buffer.lastIndex(of: 10) else { return nil }
        let ready = buffer[..<end]
        buffer = Data(buffer[(end + 1)...])
        let last = ready.split(separator: 10).last ?? ready
        return try? JSONDecoder().decode(Line.self, from: Data(last))
    }

    private static let load = """
    ObjC.import('AppKit');
    $.NSBundle.bundleWithPath('/System/Library/PrivateFrameworks/MediaRemote.framework/').load;
    """

    static let watch = load + """

    function run(argv) {
        const out = $.NSFileHandle.fileHandleWithStandardOutput;
        const say = line => out.writeData($(JSON.stringify(line) + '\\n').dataUsingEncoding($.NSUTF8StringEncoding));
        const request = $.NSClassFromString('MRNowPlayingRequest');
        if (!request || request.isNil()) { say({ missing: true }); return; }
        const text = (info, key) => { const value = info.valueForKey('kMRMediaRemoteNowPlayingInfo' + key); return value.isNil() ? null : value.js; };
        let before = '', empty = 0;
        for (let round = 0; round < 700; round++) {
            if ($.NSRunningApplication.runningApplicationWithProcessIdentifier(Number(argv[0])).isNil()) return;
            let line = {};
            try {
                const info = request.localNowPlayingItem.nowPlayingInfo;
                line = { title: text(info, 'Title'), artist: text(info, 'Artist'), playing: Number(text(info, 'PlaybackRate')) > 0 };
                line.app = request.localNowPlayingPlayerPath.client.displayName.js || '';
            } catch (error) {}
            empty = line.title ? 0 : empty + 1;
            const now = JSON.stringify(line);
            if (now !== before && (empty === 0 || empty > 2 || round === 0)) { say(line); before = now; }
            delay(1.2);
        }
    }
    """

    static func press(_ move: Song.Move) -> String {
        load + "\n$.NSClassFromString('MRNowPlayingController').localRouteController.sendCommandOptionsCompletion(\(move.number), $.NSDictionary.dictionary, null); delay(0.3);"
    }
}
