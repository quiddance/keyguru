import AppKit
import SwiftUI

struct LayerStrip: NSViewRepresentable {
    let layers: [KeyboardLayer]
    let selection: Int
    let enabled: Bool
    let reduceMotion: Bool
    let select: (Int) -> Void
    let rename: (Int) -> Void
    let delete: (Int) -> Void
    let move: (Int, Int) async -> [KeyboardLayer]?

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSScrollView()
        scroll.drawsBackground = false
        scroll.hasHorizontalScroller = true
        scroll.autohidesScrollers = true
        scroll.scrollerStyle = .overlay
        scroll.documentView = LayerStripView()
        return scroll
    }
    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let strip = scroll.documentView as? LayerStripView else { return }
        strip.select = select; strip.rename = rename; strip.delete = delete; strip.move = move
        strip.reduceMotion = reduceMotion
        strip.update(layers: layers, selection: selection, enabled: enabled)
    }
}

// AppKit owns the drag session so Escape, outside drops, and the exact button image stay native.
final class LayerStripView: NSView, NSDraggingSource {
    static let pasteboardType = NSPasteboard.PasteboardType("io.keyguru.layer")
    static let height: CGFloat = 30
    static let gap: CGFloat = 6
    var select: (Int) -> Void = { _ in }
    var rename: (Int) -> Void = { _ in }
    var delete: (Int) -> Void = { _ in }
    var move: (Int, Int) async -> [KeyboardLayer]? = { _, _ in nil }
    var reduceMotion = false
    private var layers: [KeyboardLayer] = []
    private var buttons: [LayerPillButton] = []
    private let placeholder = LayerDropPlaceholder()
    private var dragged: Int?
    private var insertion: Int?
    private var originalFrame = NSRect.zero
    private var pending = false
    private var selection = 0
    private var enabled = true
    override var isFlipped: Bool { true }

    override init(frame: NSRect) {
        super.init(frame: frame)
        registerForDraggedTypes([Self.pasteboardType])
        addSubview(placeholder)
        placeholder.isHidden = true
        setAccessibilityRole(.group)
        setAccessibilityLabel("Layout layers")
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    func update(layers: [KeyboardLayer], selection: Int, enabled: Bool, force: Bool = false) {
        let unchanged = self.selection == selection && self.layers.count == layers.count && zip(self.layers, layers).allSatisfy { $0.position == $1.position && $0.title == $1.title }
        self.selection = selection; self.enabled = enabled
        for button in buttons { button.isEnabled = enabled && !pending }
        guard dragged == nil, !pending else { return }
        if unchanged && !force { return }
        self.layers = layers
        for button in buttons { button.removeFromSuperview() }
        buttons = layers.map { layer in
            let button = LayerPillButton(layer: layer, selected: layer.position == selection)
            button.strip = self
            button.isEnabled = enabled
            button.target = self; button.action = #selector(choose(_:))
            addSubview(button)
            return button
        }
        arrange(animated: false)
    }
    @objc private func choose(_ button: LayerPillButton) { select(button.layerIndex) }
    @objc private func renameLayer(_ item: NSMenuItem) { rename(item.tag) }
    @objc private func deleteLayer(_ item: NSMenuItem) { delete(item.tag) }
    @objc private func moveLayerLeft(_ item: NSMenuItem) { commit(from: item.tag, to: item.tag - 1) }
    @objc private func moveLayerRight(_ item: NSMenuItem) { commit(from: item.tag, to: item.tag + 1) }

    func menu(for index: Int) -> NSMenu {
        let menu = NSMenu()
        for (title, action, allowed) in [
            ("Rename Layer…", #selector(renameLayer(_:)), true),
            ("Move Left", #selector(moveLayerLeft(_:)), index > 0),
            ("Move Right", #selector(moveLayerRight(_:)), index < layers.count - 1),
            ("Delete Layer…", #selector(deleteLayer(_:)), layers.count > 1)
        ] {
            let item = NSMenuItem(title: title, action: action, keyEquivalent: "")
            item.target = self; item.tag = index; item.isEnabled = enabled && !pending && allowed
            menu.addItem(item)
        }
        menu.autoenablesItems = false
        return menu
    }

    static func frames(widths: [CGFloat], dragged: Int?, insertion: Int?) -> (buttons: [Int: NSRect], placeholder: NSRect?, width: CGFloat) {
        var x: CGFloat = 0
        var frames: [Int: NSRect] = [:]
        var drop: NSRect?
        let remaining = widths.indices.filter { $0 != dragged }
        for slot in 0...remaining.count {
            if slot == insertion, let dragged {
                drop = NSRect(x: x, y: 2, width: widths[dragged], height: height)
                x += widths[dragged] + gap
            }
            if slot < remaining.count {
                let index = remaining[slot]
                frames[index] = NSRect(x: x, y: 2, width: widths[index], height: height)
                x += widths[index] + gap
            }
        }
        return (frames, drop, max(0, x - gap))
    }
    private func arrange(animated: Bool) {
        let layout = Self.frames(widths: buttons.map(\.pillWidth), dragged: dragged, insertion: insertion)
        // Keep the scroll extent stable while the original slot collapses.
        let fullWidth = buttons.reduce(CGFloat(0)) { $0 + $1.pillWidth + Self.gap }
        setFrameSize(NSSize(width: max(enclosingScrollView?.contentSize.width ?? 0, fullWidth), height: 36))
        NSAnimationContext.runAnimationGroup { context in
            context.duration = animated && !reduceMotion ? 0.2 : 0
            context.timingFunction = CAMediaTimingFunction(controlPoints: 0.16, 1, 0.3, 1)
            for (index, button) in buttons.enumerated() {
                button.isHidden = index == dragged
                if let frame = layout.buttons[index] { button.animator().frame = frame }
            }
            placeholder.isHidden = layout.placeholder == nil
            if let frame = layout.placeholder { placeholder.animator().frame = frame }
        }
    }
    func startDrag(_ button: LayerPillButton, event: NSEvent, grabPoint: NSPoint) {
        guard enabled, !pending, dragged == nil,
              let bitmap = button.bitmapImageRepForCachingDisplay(in: button.bounds) else { return }
        button.cacheDisplay(in: button.bounds, to: bitmap)
        let image = NSImage(size: button.bounds.size)
        image.addRepresentation(bitmap)
        let item = NSPasteboardItem()
        item.setString(String(button.layerIndex), forType: Self.pasteboardType)
        let draggingItem = NSDraggingItem(pasteboardWriter: item)
        let cursor = button.convert(event.locationInWindow, from: nil)
        draggingItem.setDraggingFrame(button.bounds.offsetBy(dx: cursor.x - grabPoint.x, dy: cursor.y - grabPoint.y), contents: image)
        originalFrame = button.frame
        dragged = button.layerIndex
        let session = button.beginDraggingSession(with: [draggingItem], event: event, source: self)
        session.animatesToStartingPositionsOnCancelOrFail = true
        session.draggingFormation = .none
    }
    func draggingSession(_ session: NSDraggingSession, sourceOperationMaskFor context: NSDraggingContext) -> NSDragOperation {
        context == .withinApplication ? .move : []
    }
    func ignoreModifierKeys(for session: NSDraggingSession) -> Bool { true }
    func draggingSession(_ session: NSDraggingSession, willBeginAt screenPoint: NSPoint) { arrange(animated: true) }
    func draggingSession(_ session: NSDraggingSession, endedAt screenPoint: NSPoint, operation: NSDragOperation) {
        dragged = nil; insertion = nil
        if !pending { arrange(animated: true) }
    }
    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation { draggingUpdated(sender) }
    override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation {
        guard sender.draggingSource as? LayerStripView === self, let dragged, !pending else { return [] }
        let point = convert(sender.draggingLocation, from: nil)
        if let event = NSApp.currentEvent { _ = autoscroll(with: event) }
        guard insertion != nil || !originalFrame.contains(point) else { return .move }
        let layout = Self.frames(widths: buttons.map(\.pillWidth), dragged: dragged, insertion: insertion)
        // A placeholder is a stable dead zone; animated sibling frames never choose the destination.
        if let drop = layout.placeholder, point.x >= drop.minX - Self.gap / 2, point.x <= drop.maxX + Self.gap / 2 { return .move }
        let remaining = buttons.indices.filter { $0 != dragged }
        let next = remaining.firstIndex { point.x < layout.buttons[$0]!.midX } ?? remaining.count
        if insertion != next {
            insertion = next
            NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
            arrange(animated: true)
        }
        return .move
    }
    override func draggingExited(_ sender: NSDraggingInfo?) { insertion = nil; arrange(animated: true) }
    override func prepareForDragOperation(_ sender: NSDraggingInfo) -> Bool { dragged != nil && insertion != nil }
    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        guard sender.draggingSource as? LayerStripView === self, let from = dragged, let to = insertion else { return false }
        dragged = nil; insertion = nil
        commit(from: from, to: to)
        return true
    }
    private func commit(from: Int, to: Int) {
        guard from != to, enabled, !pending else { arrange(animated: true); return }
        let original = layers
        var reordered = buttons
        reordered.insert(reordered.remove(at: from), at: to)
        buttons = reordered
        pending = true
        for button in buttons { button.isEnabled = false }
        arrange(animated: true)
        Task { @MainActor in
            let result = await move(from, to)
            pending = false
            update(layers: result ?? original, selection: selection, enabled: enabled, force: true)
        }
    }
}

final class LayerPillButton: NSButton {
    weak var strip: LayerStripView?
    let layerIndex: Int
    let selected: Bool
    private let legend: NSAttributedString
    var pillWidth: CGFloat { ceil(legend.size().width) + 24 }
    init(layer: KeyboardLayer, selected: Bool) {
        layerIndex = layer.position; self.selected = selected
        let color = selected ? NSColor.white : .labelColor
        let title = NSMutableAttributedString(string: "\(layer.position)", attributes: [.font: NSFont.monospacedDigitSystemFont(ofSize: 11, weight: .regular), .foregroundColor: color])
        title.append(NSAttributedString(string: "  \(layer.name)", attributes: [.font: NSFont.systemFont(ofSize: 13), .foregroundColor: color]))
        legend = title
        super.init(frame: .zero)
        isBordered = false
        setButtonType(.momentaryPushIn)
        self.title = "\(layer.position), \(layer.name)"
        setAccessibilityLabel(self.title)
        setAccessibilityValue(selected ? "Selected" : "")
        toolTip = "Drag to rearrange. Right-click to rename, move, or delete."
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
    override func draw(_ dirtyRect: NSRect) {
        (selected ? NSColor(Theme.ink) : NSColor(Theme.plate)).setFill()
        NSBezierPath(roundedRect: bounds, xRadius: bounds.height / 2, yRadius: bounds.height / 2).fill()
        legend.draw(at: NSPoint(x: 12, y: (bounds.height - legend.size().height) / 2))
    }
    override var focusRingMaskBounds: NSRect { bounds }
    override func drawFocusRingMask() { NSBezierPath(roundedRect: bounds, xRadius: bounds.height / 2, yRadius: bounds.height / 2).fill() }
    override func menu(for event: NSEvent) -> NSMenu? { strip?.menu(for: layerIndex) }
    override func mouseDown(with event: NSEvent) {
        guard isEnabled, let window else { return }
        let origin = event.locationInWindow
        while let next = window.nextEvent(matching: [.leftMouseDragged, .leftMouseUp]) {
            if next.type == .leftMouseUp {
                if bounds.contains(convert(next.locationInWindow, from: nil)) { performClick(nil) }
                return
            }
            if hypot(next.locationInWindow.x - origin.x, next.locationInWindow.y - origin.y) >= 4 {
                strip?.startDrag(self, event: next, grabPoint: convert(origin, from: nil))
                return
            }
        }
    }
}

private final class LayerDropPlaceholder: NSView {
    override func draw(_ dirtyRect: NSRect) {
        let path = NSBezierPath(roundedRect: bounds.insetBy(dx: 1, dy: 1), xRadius: bounds.height / 2, yRadius: bounds.height / 2)
        NSColor(Theme.action).setStroke()
        path.lineWidth = 1.5
        path.setLineDash([4, 3], count: 2, phase: 0)
        path.stroke()
    }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}
