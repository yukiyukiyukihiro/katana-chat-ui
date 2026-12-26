import AppKit
import Foundation

final class ReferenceTextView: NSTextView {
    static let diagnosticSourceID = "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese"
    let trace: TraceWriter
    private let referenceTextStorage: NSTextStorage
    private var commandSequence = 0
    private var lastObservedText = ""
    private var lastObservedMarked = false
    private var commitObserver = NativeCommitObserver()
    private var stateTimer: Timer?
    private var didApplyDiagnosticContextSource = false

    init(frame: NSRect, trace: TraceWriter) {
        self.trace = trace
        let storage = NSTextStorage()
        let layoutManager = NSLayoutManager()
        let container = NSTextContainer(size: frame.size)
        container.widthTracksTextView = true
        container.heightTracksTextView = true
        storage.addLayoutManager(layoutManager)
        layoutManager.addTextContainer(container)
        referenceTextStorage = storage
        super.init(frame: frame, textContainer: container)
        isEditable = true
        isSelectable = true
        isRichText = false
        allowsUndo = false
        font = NSFont.systemFont(ofSize: 14)
        textColor = .labelColor
        drawsBackground = true
        backgroundColor = .textBackgroundColor
        textContainerInset = NSSize(width: 8, height: 8)
        string = ""
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is unavailable") }

    override var acceptsFirstResponder: Bool { true }

    override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        guard string.isEmpty else { return }
        let attributes: [NSAttributedString.Key: Any] = [
            .font: font ?? NSFont.systemFont(ofSize: 14),
            .foregroundColor: NSColor.secondaryLabelColor
        ]
        let rect = NSRect(x: textContainerInset.width,
                          y: textContainerInset.height,
                          width: bounds.width - textContainerInset.width * 2,
                          height: 22)
        ("Ask anything" as NSString).draw(in: rect, withAttributes: attributes)
    }

    override func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) {
        writeNativeEvent("setMarkedText", text: textValue(string), before: nativeState())
        super.setMarkedText(string, selectedRange: selectedRange, replacementRange: replacementRange)
        writeNativeEvent("setMarkedText.after", text: self.string, before: nativeState())
    }

    override func unmarkText() {
        writeNativeEvent("unmarkText", text: self.string, before: nativeState())
        super.unmarkText()
        let state = nativeState()
        writeNativeEvent("unmarkText.after", text: self.string, before: state)
    }

    override func insertText(_ string: Any, replacementRange: NSRange) {
        writeNativeEvent("insertText", text: textValue(string), before: nativeState())
        super.insertText(string, replacementRange: replacementRange)
        let state = nativeState()
        writeNativeEvent("insertText.after", text: self.string, before: state)
    }

    override func keyDown(with event: NSEvent) {
        trace.write(["kind": "key-event", "phase": "before", "keyCode": event.keyCode,
                     "characters": event.characters.map { $0 as Any } ?? NSNull(),
                     "charactersIgnoringModifiers": event.charactersIgnoringModifiers.map { $0 as Any } ?? NSNull(),
                     "modifiers": event.modifierFlags.rawValue, "timestamp": event.timestamp,
                     "state": nativeState()])
        if ProcessInfo.processInfo.environment["KCU_REFERENCE_CONTEXT_SOURCE"] == Self.diagnosticSourceID,
           !didApplyDiagnosticContextSource {
            guard let context = inputContext else {
                trace.write(["kind": "context-source", "phase": "before-super", "error": "own input context is unavailable"])
                exit(1)
            }
            let before = context.selectedKeyboardInputSource
            trace.write(["kind": "context-source", "phase": "before-super",
                         "selectedBefore": before.map { $0 as Any } ?? NSNull(),
                         "requested": Self.diagnosticSourceID])
            context.selectedKeyboardInputSource = Self.diagnosticSourceID
            let after = context.selectedKeyboardInputSource
            trace.write(["kind": "context-source", "phase": "after-select",
                         "selectedAfter": after.map { $0 as Any } ?? NSNull(),
                         "requested": Self.diagnosticSourceID])
            guard after == Self.diagnosticSourceID else {
                trace.write(["kind": "context-source", "phase": "error",
                             "error": "input context rejected requested source"])
                exit(1)
            }
            didApplyDiagnosticContextSource = true
        }
        super.keyDown(with: event)
        traceInputContextAfterSuper()
        trace.write(["kind": "key-event", "phase": "after", "keyCode": event.keyCode,
                     "characters": event.characters.map { $0 as Any } ?? NSNull(),
                     "charactersIgnoringModifiers": event.charactersIgnoringModifiers.map { $0 as Any } ?? NSNull(),
                     "modifiers": event.modifierFlags.rawValue, "timestamp": event.timestamp,
                     "state": nativeState()])
    }

    private func traceInputContextAfterSuper() {
        guard let ownContext = inputContext else {
            trace.write(["kind": "input-context", "phase": "after-super", "available": false])
            return
        }
        let availableSources = ownContext.keyboardInputSources ?? []
        let japaneseSources = availableSources.filter { $0.contains("Japanese") || $0.contains("Kotoeri") }
        let currentContext = NSTextInputContext.current
        let ownClientIsSelf = (ownContext.client as AnyObject) === self
        let currentClientIsSelf = currentContext.map { ($0.client as AnyObject) === self } ?? false
        trace.write(["kind": "input-context", "phase": "after-super", "available": true,
                     "ownClientIsSelf": ownClientIsSelf,
                     "currentContextClientIsSelf": currentClientIsSelf,
                     "sameAsCurrent": currentContext.map { $0 === ownContext } ?? false,
                     "selectedKeyboardInputSource": ownContext.selectedKeyboardInputSource.map { $0 as Any } ?? NSNull(),
                     "availableJapaneseContainsRomaji": japaneseSources.contains(Self.diagnosticSourceID),
                     "availableJapaneseCount": japaneseSources.count,
                     "allowedInputSourceLocales": ownContext.allowedInputSourceLocales.map { $0 as Any } ?? NSNull()])
    }

    override func doCommand(by selector: Selector) {
        trace.write(["kind": "command-selector", "phase": "before", "selector": NSStringFromSelector(selector),
                     "state": nativeState()])
        super.doCommand(by: selector)
        trace.write(["kind": "command-selector", "phase": "after", "selector": NSStringFromSelector(selector),
                     "state": nativeState()])
    }

    func startNativeStateObservation() {
        let initial = nativeState()
        lastObservedText = string
        lastObservedMarked = hasMarkedText()
        trace.write(["kind": "native-state", "state": initial])
        let timer = Timer(timeInterval: 0.05, repeats: true) { [weak self] _ in
            self?.observeNativeState()
        }
        stateTimer = timer
        RunLoop.main.add(timer, forMode: .common)
    }

    func stopNativeStateObservation() {
        stateTimer?.invalidate()
        stateTimer = nil
    }

    private func observeNativeState() {
        let state = nativeState()
        let marked = hasMarkedText()
        if string != lastObservedText || marked != lastObservedMarked {
            trace.write(["kind": "native-state", "state": state])
        }
        if let committedText = commitObserver.observe(text: string, isMarked: marked) {
            publishCommittedText(committedText, state: state)
        }
        lastObservedText = string
        lastObservedMarked = marked
    }

    private func publishCommittedText(_ text: String, state: [String: Any]) {
        commandSequence += 1
        let quoted = String(reflecting: text)
        trace.write(["kind": "command", "seq": commandSequence,
                     "command": "DraftChanged(\(quoted))", "draft": text,
                     "source": "native-state.poll", "state": state])
    }

    private func writeNativeEvent(_ event: String, text: String, before state: [String: Any]) {
        trace.write(["kind": "native-ime", "event": event, "text": text,
                     "state": state])
    }

    private func nativeState() -> [String: Any] {
        let range = markedRange()
        return ["hasMarkedText": hasMarkedText(),
                "markedRange": ["location": range.location, "length": range.length],
                "firstResponder": window?.firstResponder === self,
                "string": string]
    }

    private func textValue(_ value: Any) -> String {
        if let value = value as? NSAttributedString { return value.string }
        if let value = value as? NSString { return value as String }
        return String(describing: value)
    }
}
