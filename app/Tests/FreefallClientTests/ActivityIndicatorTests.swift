import AppKit
import CoreGraphics
import Testing

@testable import FreefallClient

/// While Freefall acts, the user sees it and can stop it, in every mode, with
/// the companion on or off. Quartz points, y down.
@Suite(.serialized) struct ActivityIndicatorTests {
    /// 1440 x 900 main screen: 25 pt menu bar, 70 pt Dock at the bottom.
    static let visible = CGRect(x: 0, y: 25, width: 1440, height: 805)
    static let size = CGSize(width: 200, height: 28)

    final class Box: @unchecked Sendable {
        var t: Double
        var pointer: CGPoint = .zero
        var injected: String?
        var answers: [(String, Bool)] = []
        var log: [String] = []
        init(at t: Double) { self.t = t }
    }

    func confirmingModel(at base: Double, countdown: Double = 60) -> (BuddyModel, Box) {
        let m = BuddyModel()
        let b = Box(at: base)
        m.clock = { b.t }
        m.injectedReason = { b.injected }
        m.onConfirm = { id, ok in b.answers.append((id, ok)) }
        m.onLog = { b.log.append($0.text) }
        m.requestConfirm(id: "c1", summary: "Press Send", countdown: countdown)
        return (m, b)
    }

    /// A headless overlay controller with both companion-off confirmation
    /// controls set up: the pill at `pillPoint`, the capsule at `capsulePoint`.
    @MainActor
    func confirmingController(at base: Double) -> (c: OverlayController, m: BuddyModel, b: Box,
                                                   capsulePoint: CGPoint, pillPoint: CGPoint)
    {
        _ = NSApplication.shared
        let c = OverlayController()
        let m = c.model
        let b = Box(at: base)
        m.clock = { b.t }
        m.injectedReason = { b.injected }
        m.onConfirm = { id, ok in b.answers.append((id, ok)) }
        m.onLog = { b.log.append($0.text) }
        m.visible = false
        m.followPointer = false
        let pill = CGRect(x: 700, y: 400, width: 220, height: 28)
        let capsule = CGRect(x: 300, y: 608, width: 200, height: 28)
        m.requestConfirm(id: "c1", summary: "Press Send", countdown: 600)
        m.pillRect = pill
        m.capsuleRect = capsule
        m.capsuleOrigin = capsule.origin
        c.capsulePlacedAt = base + 1000  // keep step() off live window enumeration
        c.readPointer = { b.pointer }
        let pillPoint = CGPoint(x: pill.maxX - 30, y: pill.midY)
        let capsulePoint = CGPoint(x: capsule.midX, y: capsule.midY)
        return (c, m, b, capsulePoint, pillPoint)
    }

    @Test func everyTaskStateShowsAnIndicatorWithTheCompanionOnOrOff() {
        for s in [BuddyState.thinking, .working, .waiting, .paused] {
            #expect(ActivityIndicator.acting(s))
            #expect(ActivityIndicator.kind(state: s, companionOn: true) == .pill)
            #expect(ActivityIndicator.kind(state: s, companionOn: false) == .capsule)
        }
        // The done mark and an error end the task in the same place.
        #expect(ActivityIndicator.kind(state: .done, companionOn: false) == .capsule)
        #expect(ActivityIndicator.kind(state: .error, companionOn: false) == .capsule)
        #expect(ActivityIndicator.kind(state: .idle, companionOn: false) == .none)
        // A confirmation always shows, also with the companion off (it used
        // to be hidden with the buddy and could only time out).
        #expect(ActivityIndicator.kind(state: .idle, companionOn: false, confirmPending: true) == .capsule)
    }

    @Test func seenMeansOrderedInOpaqueUncoveredAndDrawn() {
        let on = ActivityIndicator.Seen(orderedIn: true, alpha: 1, occlusionVisible: true, drawn: true)
        #expect(ActivityIndicator.seen(on))
        var s = on; s.orderedIn = false; #expect(!ActivityIndicator.seen(s))
        s = on; s.alpha = 0.2; #expect(!ActivityIndicator.seen(s))
        s = on; s.occlusionVisible = false; #expect(!ActivityIndicator.seen(s))
        s = on; s.drawn = false; #expect(!ActivityIndicator.seen(s))
    }

    @Test func capsuleSitsOutsideTheFrontWindow() {
        let window = CGRect(x: 300, y: 100, width: 800, height: 500)
        let o = ActivityIndicator.capsuleOrigin(size: Self.size, frontWindow: window, visible: Self.visible)
        let r = CGRect(origin: o, size: Self.size)
        #expect(!r.intersects(window))
        #expect(Self.visible.contains(r))
        #expect(o == CGPoint(x: 300, y: 608))  // just below the window's bottom-left
    }

    @Test func capsuleNeverTakesTheTopRight() {
        // A window filling the visible frame (or a full-screen app): no room
        // outside it, so the capsule goes to the bottom-left corner.
        for window in [Self.visible, CGRect(x: 0, y: 0, width: 1440, height: 900)] {
            let o = ActivityIndicator.capsuleOrigin(size: Self.size, frontWindow: window, visible: Self.visible)
            #expect(o == CGPoint(x: 8, y: Self.visible.maxY - 8 - Self.size.height))
        }
        let o = ActivityIndicator.capsuleOrigin(size: Self.size, frontWindow: nil, visible: Self.visible)
        #expect(o.x < Self.visible.midX && o.y > Self.visible.midY)
    }

    @Test func capsuleOnlyTakesClicksOnItsStopButton() {
        let capsule = CGRect(x: 300, y: 608, width: 200, height: 28)
        let stop = CGRect(x: 440, y: 610, width: 56, height: 24)
        let pill = CGRect(x: 700, y: 400, width: 220, height: 28)
        let off = OverlayController.clickRect(companionOn: false, confirmPending: false, yields: false,
                                              pill: nil, capsule: capsule, stop: stop)
        #expect(off == stop.insetBy(dx: -2, dy: -2))
        #expect(!(off?.contains(CGPoint(x: 310, y: 620)) ?? true))  // the label part lets agent clicks through
        // A confirmation takes its whole capsule; the companion pill as before.
        #expect(OverlayController.clickRect(companionOn: false, confirmPending: true, yields: true,
                                            pill: nil, capsule: capsule, stop: stop) == capsule.insetBy(dx: -2, dy: -2))
        #expect(OverlayController.clickRect(companionOn: true, confirmPending: false, yields: false,
                                            pill: pill, capsule: nil, stop: stop) == pill.insetBy(dx: -2, dy: -2))
        #expect(OverlayController.clickRect(companionOn: false, confirmPending: false, yields: true,
                                            pill: nil, capsule: capsule, stop: stop) == nil)
    }

    @Test func companionOffConfirmationTakesClicksOnPillAndCapsule() {
        let capsule = CGRect(x: 300, y: 608, width: 200, height: 28)
        let stop = CGRect(x: 440, y: 610, width: 56, height: 24)
        let pill = CGRect(x: 700, y: 400, width: 220, height: 28)
        let capsulePad = capsule.insetBy(dx: -2, dy: -2)
        let pillPad = pill.insetBy(dx: -2, dy: -2)
        for yields in [false, true] {
            let rects = OverlayController.clickRects(companionOn: false, confirmPending: true, yields: yields,
                                                     pill: pill, capsule: capsule, stop: stop)
            #expect(rects.count == 2)
            #expect(rects.contains(capsulePad) && rects.contains(pillPad))
            #expect(rects.first == capsulePad)  // clickRect first, then the pill
            // Both the Now button on the pill and the capsule take the click.
            let now = CGPoint(x: pill.maxX - 30, y: pill.midY)
            #expect(rects.contains { $0.contains(now) })
            #expect(rects.contains { $0.contains(CGPoint(x: capsule.midX, y: capsule.midY)) })
        }
    }

    @Test func clickRectsHandlesMissingEqualAndUnrelatedRects() {
        let capsule = CGRect(x: 300, y: 608, width: 200, height: 28)
        let stop = CGRect(x: 440, y: 610, width: 56, height: 24)
        let pill = CGRect(x: 700, y: 400, width: 220, height: 28)
        let capsulePad = capsule.insetBy(dx: -2, dy: -2)
        let stopPad = stop.insetBy(dx: -2, dy: -2)
        let pillPad = pill.insetBy(dx: -2, dy: -2)
        // Companion off with a confirmation: whichever pill was drawn is clickable.
        #expect(OverlayController.clickRects(companionOn: false, confirmPending: true, yields: false,
                                             pill: pill, capsule: nil, stop: stop) == [pillPad])
        #expect(OverlayController.clickRects(companionOn: false, confirmPending: true, yields: false,
                                             pill: nil, capsule: capsule, stop: stop) == [capsulePad])
        #expect(OverlayController.clickRects(companionOn: false, confirmPending: true, yields: false,
                                             pill: nil, capsule: nil, stop: stop).isEmpty)
        #expect(OverlayController.clickRects(companionOn: false, confirmPending: true, yields: false,
                                             pill: capsule, capsule: capsule, stop: stop) == [capsulePad])
        // Companion off, no confirmation: only Stop, and nothing while yielding.
        #expect(OverlayController.clickRects(companionOn: false, confirmPending: false, yields: false,
                                             pill: pill, capsule: capsule, stop: stop) == [stopPad])
        #expect(OverlayController.clickRects(companionOn: false, confirmPending: false, yields: true,
                                             pill: pill, capsule: capsule, stop: stop).isEmpty)
        // Companion on: only the pill, with or without a confirmation; never the capsule.
        for confirmPending in [false, true] {
            #expect(OverlayController.clickRects(companionOn: true, confirmPending: confirmPending, yields: false,
                                                 pill: pill, capsule: capsule, stop: stop) == [pillPad])
        }
        #expect(OverlayController.clickRects(companionOn: true, confirmPending: true, yields: true,
                                             pill: pill, capsule: capsule, stop: stop) == [pillPad])
        #expect(OverlayController.clickRects(companionOn: true, confirmPending: false, yields: true,
                                             pill: pill, capsule: capsule, stop: stop).isEmpty)
        // Empty, zero and null rects never become clickable 4x4 rects.
        for bad in [CGRect.null, .zero, CGRect(x: 10, y: 10, width: 0, height: 34)] {
            #expect(OverlayController.clickRect(companionOn: true, confirmPending: false, yields: false,
                                                pill: bad, capsule: nil, stop: nil) == nil)
            #expect(OverlayController.clickRect(companionOn: false, confirmPending: false, yields: false,
                                                pill: nil, capsule: bad, stop: bad) == nil)
            #expect(OverlayController.clickRects(companionOn: false, confirmPending: true, yields: false,
                                                 pill: bad, capsule: bad, stop: bad).isEmpty)
        }
    }

    @MainActor
    @Test func companionOffConfirmationStepPublishesBothRectsAndIsolatesRest() throws {
        _ = NSApplication.shared
        let c = OverlayController()
        let m = c.model
        var panel: OverlayPanel?
        if let screen = NSScreen.screens.first {
            let id = (screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value ?? CGMainDisplayID()
            let p = OverlayPanel(screen: screen, displayID: id)
            panel = p
            c.panels = [p]
        }
        defer {
            if let p = panel {
                p.orderOut(nil)
                OwnWindows.set(p.windowNumber, ignoresMouseEvents: false)
            }
            OwnWindows.setTakingClicks([])
            IndicatorWatch.reset()
        }
        let base = BuddyModel.now
        var t = base
        m.clock = { t }
        m.injectedReason = { nil }
        var answers: [(String, Bool)] = []
        m.onConfirm = { id, ok in answers.append((id, ok)) }
        m.visible = false
        m.followPointer = false
        let pill = CGRect(x: 700, y: 400, width: 220, height: 28)
        let capsule = CGRect(x: 300, y: 608, width: 200, height: 28)
        m.requestConfirm(id: "c1", summary: "Press Send", countdown: 60)
        m.pillRect = pill
        m.capsuleRect = capsule
        m.capsuleOrigin = capsule.origin
        c.capsulePlacedAt = base + 1000  // keep step() off live window enumeration
        let pillPoint = CGPoint(x: pill.maxX - 30, y: pill.midY)
        let capsulePoint = CGPoint(x: capsule.midX, y: capsule.midY)
        var pointer = pillPoint
        c.readPointer = { pointer }

        // Rest on the pill survives the poll.
        t = base + 1
        m.hoverConfirm(true)
        c.step()
        if let p = panel { #expect(p.ignoresMouseEvents == false) }
        let published = OwnWindows.snapshot().takingClicks
        #expect(published.contains(pill.insetBy(dx: -2, dy: -2)))
        #expect(published.contains(capsule.insetBy(dx: -2, dy: -2)))
        #expect(OwnWindows.takingClicksKind(at: pillPoint) == "confirmation pill")
        #expect(OwnWindows.takingClicksKind(at: capsulePoint) == "confirmation pill")
        #expect(m.confirm?.hoverStart != nil)
        #expect(m.confirm?.restStart != nil)

        // A direct jump to the disjoint capsule ends the rest and its safeguard.
        t = base + 2
        pointer = capsulePoint
        c.step()
        #expect(m.confirm?.hoverStart == nil)
        #expect(m.confirm?.restStart == nil)
        m.answerConfirm(true, source: .click)
        #expect(m.confirm != nil && answers.isEmpty)

        // Rest on the capsule, then a direct jump to the pill, ends it too.
        t = base + 3
        m.hoverConfirm(true, on: .capsule)
        c.step()
        #expect(m.confirm?.hoverStart != nil)
        #expect(m.confirm?.restStart != nil)
        t = base + 4.2
        pointer = pillPoint
        c.step()
        #expect(m.confirm?.hoverStart == nil)
        #expect(m.confirm?.restStart == nil)
        m.answerConfirm(true, source: .click)
        #expect(m.confirm != nil && answers.isEmpty)

        // Moving off both ends the rest and lets clicks through.
        t = base + 5
        m.hoverConfirm(true)
        c.step()
        #expect(m.confirm?.hoverStart != nil && m.confirm?.restStart != nil)
        pointer = CGPoint(x: 50, y: 50)
        c.step()
        if let p = panel { #expect(p.ignoresMouseEvents == true) }
        #expect(m.confirm != nil)
        #expect(m.confirm?.hoverStart == nil)
        #expect(m.confirm?.restStart == nil)
    }

    /// Rest on one confirmation control never authorizes a click on the other
    /// before the next poll, in either direction. A fresh hover on the new
    /// control restarts the rest even with no poll between.
    @Test func restOnOneControlNeverApprovesTheOtherWithoutAPoll() {
        for (a, b) in [(BuddyModel.ConfirmControl.capsule, BuddyModel.ConfirmControl.pill),
                        (BuddyModel.ConfirmControl.pill, BuddyModel.ConfirmControl.capsule)] {
            let (m, box) = confirmingModel(at: 100)
            box.t = 101
            m.hoverConfirm(true, on: a)
            box.t = 101.9  // rested 0.9 s on a
            #expect(m.confirm!.armed(at: box.t))
            // The pointer jumps to b with no hover exit and no poll.
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm != nil && box.answers.isEmpty)
            #expect(box.log.last?.contains("ignored") == true)

            // A fresh hover on b resets the rest before any poll runs.
            box.t = 102
            m.hoverConfirm(true, on: b)
            #expect(m.confirm?.hoverControl == b)
            #expect(m.confirm?.restStart == 102)
            box.t = 102.1
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm != nil && box.answers.isEmpty)
            box.t = 102.9  // 0.9 s on b
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm == nil && box.answers.count == 1 && box.answers[0] == ("c1", true))
        }
    }

    /// A clean exit from one control and enter on the other before the next
    /// poll survives that poll, so a click after resting on the new control
    /// still counts (both directions).
    @MainActor
    @Test func newControlHoverSurvivesPollAfterCleanExitFromOld() {
        for (a, b) in [(BuddyModel.ConfirmControl.capsule, BuddyModel.ConfirmControl.pill),
                        (BuddyModel.ConfirmControl.pill, BuddyModel.ConfirmControl.capsule)] {
            let base = BuddyModel.now
            let f = confirmingController(at: base)
            let (c, m, box) = (f.c, f.m, f.b)
            defer {
                OwnWindows.setTakingClicks([])
                IndicatorWatch.reset()
            }
            box.pointer = a == .capsule ? f.capsulePoint : f.pillPoint
            box.t = base + 1
            m.hoverConfirm(true, on: a)
            c.step()
            #expect(m.confirm?.hoverControl == a)
            #expect(m.confirm?.restStart == base + 1)

            box.t = base + 1.9  // rested 0.9 s on a
            #expect(m.confirm!.armed(at: box.t))
            // Leave a and enter b before step() polls.
            m.hoverConfirm(false, on: a)
            m.hoverConfirm(true, on: b)
            box.pointer = b == .capsule ? f.capsulePoint : f.pillPoint
            c.step()
            #expect(m.confirm?.hoverControl == b)
            #expect(m.confirm?.hoverStart == box.t)
            #expect(m.confirm?.restStart == box.t)

            box.t += 0.9
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm == nil && box.answers.count == 1 && box.answers[0] == ("c1", true))
        }
    }

    /// A late hover exit from the control the pointer already left must not
    /// clear the new control's hover or rest (both directions).
    @Test func lateExitFromOldControlDoesNotClobberNewControl() {
        for (a, b) in [(BuddyModel.ConfirmControl.capsule, BuddyModel.ConfirmControl.pill),
                        (BuddyModel.ConfirmControl.pill, BuddyModel.ConfirmControl.capsule)] {
            let (m, box) = confirmingModel(at: 100)
            box.t = 101
            m.hoverConfirm(true, on: a)
            box.t = 101.2
            m.hoverConfirm(true, on: b)
            box.t = 101.5
            m.hoverConfirm(false, on: a)  // late exit from a
            #expect(m.confirm?.hoverControl == b)
            #expect(m.confirm?.hoverStart == 101.2)
            #expect(m.confirm?.restStart == 101.2)

            box.t = 102.1  // 0.9 s on b
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm == nil && box.answers.count == 1 && box.answers[0] == ("c1", true))
        }
    }

    /// A jump to the other control with no hover events is caught by the
    /// poll: the old control's rest is cleared, and neither control's click
    /// counts until a fresh rest on it (both directions).
    @MainActor
    @Test func pollAfterMissedExitClearsRestOnTheOldControl() {
        for (a, b) in [(BuddyModel.ConfirmControl.capsule, BuddyModel.ConfirmControl.pill),
                        (BuddyModel.ConfirmControl.pill, BuddyModel.ConfirmControl.capsule)] {
            let base = BuddyModel.now
            let f = confirmingController(at: base)
            let (c, m, box) = (f.c, f.m, f.b)
            defer {
                OwnWindows.setTakingClicks([])
                IndicatorWatch.reset()
            }
            box.pointer = a == .capsule ? f.capsulePoint : f.pillPoint
            box.t = base + 1
            m.hoverConfirm(true, on: a)
            c.step()
            box.t = base + 1.9  // rested 0.9 s on a
            #expect(m.confirm?.hoverControl == a)
            #expect(m.confirm!.armed(at: box.t))

            // The pointer jumps to b without any hover events; the poll sees it.
            box.pointer = b == .capsule ? f.capsulePoint : f.pillPoint
            box.t = base + 2
            c.step()
            #expect(m.confirm?.hoverControl == nil)
            #expect(m.confirm?.hoverStart == nil)
            #expect(m.confirm?.restStart == nil)

            // Neither control's click counts until a fresh rest on it.
            m.answerConfirm(true, source: .click, from: a)
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm != nil && box.answers.isEmpty)

            m.hoverConfirm(true, on: b)
            #expect(m.confirm?.hoverControl == b && m.confirm?.restStart == base + 2)
            box.t = base + 2.1
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm != nil && box.answers.isEmpty)
            box.t = base + 2.9  // 0.9 s on b
            m.answerConfirm(true, source: .click, from: b)
            #expect(m.confirm == nil && box.answers.count == 1 && box.answers[0] == ("c1", true))
        }
    }

    @Test func watchCountsWhatTheBrainGotWithNothingOnScreen() {
        IndicatorWatch.reset()
        defer { IndicatorWatch.reset() }
        IndicatorWatch.check(.frame, at: 1)  // no task: not counted
        IndicatorWatch.publish(acting: true, shown: false, at: 10)
        IndicatorWatch.check(.frame, at: 10.1)  // inside the grace for a new task
        IndicatorWatch.publish(acting: true, shown: true, at: 10.2)
        IndicatorWatch.check(.command, at: 10.3)
        IndicatorWatch.publish(acting: true, shown: false, at: 11)  // hidden mid-task
        IndicatorWatch.check(.frame, at: 11)
        IndicatorWatch.check(.command, at: 11)
        #expect(IndicatorWatch.counts == .init(frames: 2, frameMisses: 1, commands: 2, commandMisses: 1))
        IndicatorWatch.publish(acting: false, shown: false, at: 12)
        IndicatorWatch.check(.frame, at: 12)
        #expect(IndicatorWatch.counts.misses == 2)
    }

    @Test func stopHasAWordAndA24PointTarget() {
        #expect(LabelPill.stopHit == 24)
    }
}
