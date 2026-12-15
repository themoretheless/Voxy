// End-to-end accessibility checks on windows of one explicitly launched Voxy process.
import ApplicationServices
import AppKit
import Foundation

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data(("Voxy AX failed — " + message + "\n").utf8))
    exit(1)
}

guard AXIsProcessTrusted(), CommandLine.arguments.count == 4,
      let pid = pid_t(CommandLine.arguments[1]), pid > 1 else {
    fail("requires an authorized Accessibility client, process ID, host and game")
}
let host = CommandLine.arguments[2]
let game = CommandLine.arguments[3]
let editor = host == "editor"
let application = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(application, 2)
let names = [
    "sky-relay": ["PODIUM  >", "<  PLAY AGAIN"],
    "river-run": ["LOOKOUT  >", "<   CROSSING"],
    "atelier": ["DETAIL   >", "<   GALLERY"],
    "fields": ["PODIUM  >", "<  PLAY AGAIN"],
]
guard let buttons = names[game] else { fail("unknown game") }

func attr(_ node: AXUIElement, _ name: String) -> CFTypeRef? {
    var result: CFTypeRef?
    return AXUIElementCopyAttributeValue(node, name as CFString, &result) == .success ? result : nil
}

func elements() -> [AXUIElement] {
    func inside(_ node: AXUIElement, _ depth: Int) -> [AXUIElement] {
        if depth >= 6 { return [node] }
        let children = attr(node, "AXChildren") as? [AXUIElement] ?? []
        return [node] + children.flatMap { inside($0, depth + 1) }
    }
    // Stay within the game's own windows. The application's system menus are out of scope.
    let windows = attr(application, "AXWindows") as? [AXUIElement] ?? []
    return windows.flatMap { inside($0, 0) }
}

func expect(_ label: String, _ check: () -> Bool) {
    let start = ProcessInfo.processInfo.systemUptime
    while ProcessInfo.processInfo.systemUptime - start < 30 {
        if check() {
            print("PASS",label)
            fflush(stdout)
            return
        }
        Thread.sleep(forTimeInterval: 0.12)
    }
    let tree = elements().prefix(40).map { item in
        (read(item, "AXRole") ?? "-") + " " + (read(item, "AXTitle") ?? "-")
    }
    fail(label + " — " + tree.joined(separator: " | "))
}

// An empty accessibility tree is also possible while swapping two game screens.
// Confirm the editor actually finished stopping before attempting to start again.
func mode(_ playing: Bool) -> Bool {
    guard let data = try? Data(contentsOf: URL(fileURLWithPath: "live/status.json")),
          let status = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any],
          status["pid"] as? Int == Int(pid), status["playing"] as? Bool == playing else {
        return false
    }
    return playing || (status["panelsVisible"] as? Bool == true
                       && status["panelsReady"] as? Bool == true)
}

func node(_ name: String) -> AXUIElement? {
    elements().first { attr($0, "AXTitle") as? String == name }
}

func read(_ node: AXUIElement, _ name: String = "AXValue") -> String? {
    attr(node, name) as? String
}

func set(_ node: AXUIElement, _ key: String, _ value: CFTypeRef) {
    let status = AXUIElementSetAttributeValue(node, key as CFString, value)
    if status != .success { fail("\(key) error \(status.rawValue)") }
}

func press(_ item: AXUIElement) {
    let status = AXUIElementPerformAction(item, "AXPress" as CFString)
    if status != .success { fail("press error \(status.rawValue)") }
}

func key(_ code: CGKeyCode) {
    // Post only to the test process, even if the user activates another window.
    for down in [true,false] {
        guard let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down) else {
            fail("cannot construct keyboard event")
        }
        event.flags = code == 97 ? .maskSecondaryFn : []
        if code == 46 {
            var letter: UniChar = 109
            event.keyboardSetUnicodeString(stringLength:1,unicodeString:&letter)
        }
        event.postToPid(pid)
        Thread.sleep(forTimeInterval:0.08)
    }
}

func screen(_ i: Int) {
    expect("button " + buttons[i]) {
        // Check both titles in a single traversal. Two traversals can span a transition.
        let tree = elements().map { ($0, read($0,"AXTitle")) }
        guard let (button, _) = tree.first(where: { $0.1 == buttons[i] }) else { return false }
        return read(button, "AXRole") == "AXButton" && !tree.contains { $0.1 == buttons[1-i] }
    }
}

func fields() {
    guard let slider = node("Speed"), let box = node("Music"),
          let input = node("Callsign"), let disabled = node("Locked") else {
        fail("missing test widgets")
    }
    expect("hidden, disabled and named controls") {
        node("Secret") == nil && attr(disabled, "AXEnabled") as? Bool == false
            && read(slider, "AXRole") == "AXSlider"
            && read(box, "AXRole") == "AXCheckBox"
            && read(input, "AXRole") == "AXTextField"
            && read(input, "AXHelp") == "Test Callsign"
            && read(input) == "Pilot"
            && attr(slider, "AXValue") as? Int == 2
            && attr(box, "AXValue") as? Int == 0
    }
    set(slider, "AXValue", 7 as NSNumber)
    press(box)
    set(input, "AXFocused", kCFBooleanTrue)
    expect("live value, checkbox and focus") {
        attr(slider, "AXValue") as? Int == 7 && attr(box, "AXValue") as? Int == 1
            && attr(input, "AXFocused") as? Bool == true
    }
    set(input, "AXValue", "Иван 猫!" as CFString)
    expect("non-Latin value") { read(input) == "Иван 猫!" }
    var range = CFRangeMake(1, 3)
    set(input, "AXSelectedTextRange", AXValueCreate(.cfRange, &range)!)
    expect("UTF-16 selection") { read(input, "AXSelectedText") == "ван" }
    key(46)
    expect("localized replacement from keyboard") { read(input) == "Иm 猫!" }
    set(input, "AXValue", String(repeating:"Ж", count:2049) as CFString)
    set(slider, "AXValue", 8 as NSNumber)
    expect("over-budget value rejected before subsequent action") {
        attr(slider, "AXValue") as? Int == 8 && read(input) == "Иm 猫!"
    }
    for value in [String(repeating:"Ж", count:2048), "", "Pilot"] {
        set(input, "AXValue", value as CFString)
        expect("value length \(value.utf8.count)") { read(input) == value }
    }
}

expect("window") { elements().contains { read($0,"AXRole") == "AXWindow" } }
set(application,"AXFrontmost",kCFBooleanTrue)
Thread.sleep(forTimeInterval:0.5)
if editor {
    expect("editor ready") { mode(false) }
    key(97)
    expect("Play started") { mode(true) }
}
screen(0)
if game == "fields" { fields() }
for i in [0,1] {
    guard let button = node(buttons[i]) else { fail("lost button") }
    press(button)
    screen(1-i)
}
if editor {
    key(97)
    expect("Stop removes game UI") {
        mode(false) && node(buttons[0]) == nil && node(buttons[1]) == nil
    }
    key(97)
    expect("Play restarted") { mode(true) }
    screen(0)
}
print("PASS",game,host)

