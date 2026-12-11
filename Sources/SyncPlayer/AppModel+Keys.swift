import AppKit
import SwiftUI
import UniformTypeIdentifiers
import ServiceManagement
import AVFoundation

/// Keys and the row / arrow selection helpers.
/// Moved out of AppModel.swift without changing it (2026-12-04, docs/map.md R-4); stored properties stay in AppModel.
extension AppModel {
    // MARK: keys


    /// ↑ ↓ in the layer list: the row above or below becomes the selected one (picks are dropped).
    func stepLayerRow(_ d: Int) {
        let order = layersInListOrder.map(\.id)
        guard let cur = selectedLayer, let i = order.firstIndex(of: cur) else { return }
        let j = min(max(i + d, 0), order.count - 1)
        guard j != i else { return }
        rowClicking = true; defer { rowClicking = false }
        layerPicks = []
        selectedLayer = order[j]
    }
    /// ↑ ↓ in the footage list.
    func stepClipRow(_ d: Int) {
        let order = clipsInListOrder.map(\.id)
        guard let cur = selectedClip, let i = order.firstIndex(of: cur) else { return }
        let j = min(max(i + d, 0), order.count - 1)
        guard j != i else { return }
        clipPicks = []
        selectedClip = order[j]
    }

    func installKeys() {
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] e in
            guard let self else { return e }
            // Only in our own windows, and never while a text field is being typed in.
            guard let w = NSApp.keyWindow, w === self.control || self.outputs.values.contains(where: { $0.window === w })
            else { return e }
            if w.firstResponder is NSText {
                // esc leaves the field without keeping what was typed (FieldEsc), so space and the
                // arrows work again.
                if e.keyCode == 53 { FieldEsc.at = ProcessInfo.processInfo.systemUptime; w.makeFirstResponder(nil); return nil }
                return e
            }
            // After a layer or footage row is clicked, ↑ ↓ move the selection in that list, not the playhead.
            // Also while E / W editing: the list was clicked after the preview, so the arrows go to the
            // list (Akira's ↑ ↓ did nothing with W on: they moved a mesh point). A click on the
            // preview clears this, and then the arrows move the point again.
            if (e.keyCode == 125 || e.keyCode == 126), let step = self.arrowTarget, w === self.control,
               !e.modifierFlags.contains(.command) {
                if e.modifierFlags.contains(.shift) { self.extendRows(layers: self.layerListActive, e.keyCode == 125 ? 1 : -1) }   // ⇧ ↑ ↓ extend
                else { step(e.keyCode == 125 ? 1 : -1) }
                return nil
            }
            // The layer or footage list has the keyboard (clicked) but the row's click did not set
            // the target: tell the list from its rows (Akira 2026-11-26).
            if (e.keyCode == 125 || e.keyCode == 126), w === self.control,
               !e.modifierFlags.contains(.command), let t = w.firstResponder as? NSTableView, let k = ListMark.kind(of: t) {
                let d = e.keyCode == 125 ? 1 : -1
                if k == .layers {
                    if self.selectedLayer == nil { self.selectedLayer = self.layersInListOrder.first?.id } else { self.stepLayerRow(d) }
                } else {
                    if self.selectedClip == nil { self.selectedClip = self.clipsInListOrder.first?.id } else { self.stepClipRow(d) }
                }
                return nil
            }
            if (e.keyCode == 125 || e.keyCode == 126) && w.firstResponder is NSTableView { return e }
            return self.key(e) ? nil : e
        }
        // A click anywhere outside the text field being typed in leaves it. Otherwise a field
        // clicked once (a name, a number) kept the keys, and space no longer played (Pro, 2026-11-25).
        clickMonitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] e in
            // A click outside the left lists (preview, tabs, output windows) forgets what delete
            // would remove, so delete never removes something picked long ago (check 39).
            AppModel.undoHold = false   // a leftover drag's undo hold ends with the next click (check 47 L3)
            self?.previewKeys = false   // a click in the Preview sets it again (pressed)
            self?.lastClickAt = Date()
            if let self, self.deleteTarget != nil || self.arrowTarget != nil {
                var v: NSView? = nil
                if let w = e.window, let cv = w.contentView {
                    v = cv.hitTest(cv.superview?.convert(e.locationInWindow, from: nil) ?? e.locationInWindow)
                }
                var inList = false
                while let x = v { if x is NSTableView { inList = true; break }; v = x.superview }
                if !inList || e.window !== self.control { self.deleteTarget = nil; self.arrowTarget = nil }
            }
            // A click outside the layer / footage list also takes the keyboard from it (the preview and
            // the icons take no keys, so the list kept it and ↑ ↓ kept moving rows; check 55 M2).
            // Any list in the control window (outputs too, check 57 L4).
            if let c = self?.control, let t = c.firstResponder as? NSTableView {
                var v: NSView? = nil
                if e.window === c, let cv = c.contentView { v = cv.hitTest(cv.superview?.convert(e.locationInWindow, from: nil) ?? e.locationInWindow) }
                var inside = false
                while let x = v { if x === t { inside = true; break }; v = x.superview }
                if !inside { c.makeFirstResponder(nil) }
            }
            guard let w = e.window, let editor = w.firstResponder as? NSTextView, editor.isFieldEditor,
                  let field = editor.delegate as? NSView else { return e }
            let p = field.convert(e.locationInWindow, from: nil)
            // Leave only if that same field is still being typed in (a click on another field moved there).
            // The field editor is shared by the window, so compare the field it is editing.
            if !field.bounds.contains(p) {
                DispatchQueue.main.async {
                    if let now = w.firstResponder as? NSTextView, now.isFieldEditor, (now.delegate as? NSView) === field {
                        w.makeFirstResponder(nil)
                    }
                }
            }
            return e
        }
    }

    /// The overlay to nudge in pixels: the selected output's window, else the preview.
    var nudgeOverlay: EditOverlay? {
        if let id = selectedOutput, let w = outputs[id] { return w.picture.overlay }
        return preview?.overlay
    }

    /// One frame of the longest movie (s), 1/30 s until known.
    var frameStep: Double {
        let f = transport.primary?.frameDuration ?? 0
        return f > 0 ? f : 1.0 / 30
    }

    func key(_ e: NSEvent) -> Bool {
        let shift = e.modifierFlags.contains(.shift)
        let cmd = e.modifierFlags.contains(.command)
        let editing = editMode != .none
        let px = shift ? 10.0 : 1.0
        var s = selectedLook ?? DisplaySettings()
        let hasLayer = selectedLook != nil

        if cmd {
            // ⌥⌘← / ⌥⌘→: the workspace before / after.
            if e.modifierFlags.contains(.option), e.keyCode == 123 || e.keyCode == 124, NSApp.keyWindow === control {
                layoutStore.step(e.keyCode == 123 ? -1 : 1); return true
            }
            guard let c = e.charactersIgnoringModifiers?.lowercased(), let ch = c.first else { return false }
            switch ch {
            case "a" where cutSelectAll != nil && cutEditorClickAt >= lastClickAt && NSApp.keyWindow === control
                           && !(NSApp.keyWindow?.firstResponder is NSTextView):
                cutSelectAll?(); return true      // ⌘A in the Cut outline editor: all points (Illustrator)
            case "a" where screenListActive && NSApp.keyWindow === control && !(NSApp.keyWindow?.firstResponder is NSTextView):
                selectAllScreens(); return true      // ⌘A in the Screens list: every Screen
            case "a" where arrowTarget != nil && NSApp.keyWindow === control && !(NSApp.keyWindow?.firstResponder is NSTextView):
                selectAllRows(layers: layerListActive); return true      // ⌘A in the Layers / Footage list: every row
            case "a" where NSApp.keyWindow === control && !(NSApp.keyWindow?.firstResponder is NSTextView) && !layersInListOrder.isEmpty:
                selectAllRows(layers: true); return true      // ⌘A after a click in the Preview: every Layer of the shown Screen (Akira 2026-12-07)
            case "d" where layerListActive && arrowTarget != nil && NSApp.keyWindow === control && (selectedLayer != nil || !layerPicks.isEmpty):
                duplicateLayers(layerPicks.isEmpty ? Set([selectedLayer].compactMap { $0 }) : layerPicks); return true   // ⌘D: duplicate (Adobe)
            case "c" where layerListActive && NSApp.keyWindow === control && (selectedLayer != nil || !layerPicks.isEmpty):
                copyLayers(); return true         // ⌘C in the Layers list (a text field never gets here)
            case "v" where layerListActive && NSApp.keyWindow === control && (selectedLayer != nil || !layerPicks.isEmpty || copiedClipsLast):
                pasteLayers(); return true
            case "c" where !layerListActive && arrowTarget != nil && NSApp.keyWindow === control && (selectedClip != nil || !clipPicks.isEmpty)
                           && !(NSApp.keyWindow?.firstResponder is NSTextView):
                copyClips(); return true          // ⌘C in the Footage list
            case "v" where !layerListActive && arrowTarget != nil && NSApp.keyWindow === control && !(NSApp.keyWindow?.firstResponder is NSTextView):
                return pasteFilesIntoFootage()    // ⌘V in Footage: movie files copied in Finder (false = the menu's text paste)
            case "l" where NSApp.keyWindow === control && !(NSApp.keyWindow?.firstResponder is NSTextView) && (selectedLayer != nil || !layerPicks.isEmpty):
                // ⌘L lock the picked layers, ⌥⌘L unlock all (Illustrator's ⌘2 / ⌥⌘2 are the workspaces here)
                if e.modifierFlags.contains(.option) { unlockAllLayers() } else { toggleLockOfPicked() }
                return true
            case _ where ["]", "}", "[", "{"].contains(ch) && NSApp.keyWindow === control && !(NSApp.keyWindow?.firstResponder is NSTextView) && !orderTargets.isEmpty:
                // ⌘] forward, ⌘[ backward, ⇧⌘] front, ⇧⌘[ back (Illustrator)
                let fwd = ch == "]" || ch == "}"
                if shift { orderLayers(toFront: fwd) } else { orderLayers(step: fwd ? 1 : -1) }
                return true
            case "r" where NSApp.keyWindow === control && !(NSApp.keyWindow?.firstResponder is NSTextView): rulersOn.toggle(); return true   // ⌘R: rulers on the Preview (Illustrator)
            case "o": openShow(); return true
            case "s": saveShowAs(); return true
            case "e" where shift: showCollectWindow(); return true
            case "z": if shift { redoShow() } else { undoShow() }; return true
            case ",": showSettingsWindow(); return true
            case "y" where shift: AppModel.toggleUI("ui.hideStatus"); return true
            case "m" where shift: showSeatMapWindow(); return true
            case "1", "2", "3", "4", "5", "6":      // ⌘1–⌘6: the first six workspaces
                layoutStore.select(index: Int(String(ch))! - 1); return true
            case "0": AppModel.toggleUI(e.modifierFlags.contains(.option) ? "ui.hideRight" : "ui.hideLeft"); return true
            default: return false   // ⌘Q, copy / paste and the rest go to the menu
            }
        }

        // After a click in the Preview, the arrows move the picked layers by 1 Screen pixel (⇧: 10), like Illustrator.
        if previewKeys, !editing, (123...126).contains(Int(e.keyCode)), NSApp.keyWindow === control, !nudgeTargets.isEmpty {
            let dx = e.keyCode == 123 ? -px : e.keyCode == 124 ? px : 0
            let dy = e.keyCode == 126 ? px : e.keyCode == 125 ? -px : 0
            nudgeLayers(dxPx: dx, dyPx: dy)
            return true
        }

        switch e.keyCode {
        case 51, 117:                                                   // delete, forward delete
            // A point of a Cut outline picked in the Footage panel's editor goes first (undoable, no question).
            if !shift, let del = cutPointDelete, cutEditorClickAt >= lastClickAt, NSApp.keyWindow === control {
                del()
                return true
            }
            // Deletes the row last clicked in the left lists (seat, output, layer, clip), asking first.
            // Only in the control window, and only until something outside the lists is clicked.
            guard let del = deleteTarget, !shift, NSApp.keyWindow === control else { return false }
            deleteTarget = nil
            del()
            return true
        case 49: master?.togglePlay(); return true                      // space
        case 48: nudgeOverlay?.selectNext(shift ? -1 : 1); return true   // tab
        case 53:                                                        // esc
            if editing { toggleEdit(editMode) }
            else if arrowTarget != nil, NSApp.keyWindow === control { deselectRows(layers: layerListActive) }   // nothing picked
            return true
        case 115, 119:                                                  // home / end: first / last row of the list
            guard arrowTarget != nil, NSApp.keyWindow === control else { return false }
            let order = layerListActive ? layersInListOrder.map(\.id) : clipsInListOrder.map(\.id)
            guard !order.isEmpty else { return false }
            let n = e.keyCode == 115 ? -order.count : order.count   // far enough to hit the end
            if shift { extendRows(layers: layerListActive, n) } else {
                if layerListActive { rowClicking = true; layerPicks = []; selectedLayer = e.keyCode == 115 ? order.first : order.last; rowClicking = false }
                else { clipPicks = []; selectedClip = e.keyCode == 115 ? order.first : order.last }
            }
            return true
        case 36, 76:                                                    // return / enter: rename the picked layer
            guard arrowTarget != nil, layerListActive, !shift, NSApp.keyWindow === control, !multipleLayersPicked, let id = selectedLayer else { return false }
            layerRenameRequest = id
            return true
        // Like Premiere / After Effects: ← → one frame (shift: 1 s), ↑ to the start, ↓ to 3 s before
        // the loop point (to look at the seam). While editing corners they move the point.
        case 123:                                                       // ←
            if editing { nudgeOverlay?.nudge(dx: -px, dy: 0) } else { master?.jump(by: shift ? -1 : -frameStep) }
            return true
        case 124:                                                       // →
            if editing { nudgeOverlay?.nudge(dx: px, dy: 0) } else { master?.jump(by: shift ? 1 : frameStep) }
            return true
        case 125:                                                       // ↓
            if editing { nudgeOverlay?.nudge(dx: 0, dy: -px) }
            else if transport.duration > 3 { master?.jump(to: transport.duration - 3) }
            return true
        case 126:                                                       // ↑
            if editing { nudgeOverlay?.nudge(dx: 0, dy: px) } else { master?.jump(to: 0) }
            return true
        default: break
        }

        guard let c = e.charactersIgnoringModifiers?.lowercased(), let ch = c.first else { return false }
        switch ch {
        case "r": master?.jump(to: 0)
        case "m": toggleRole()
        case "s": toggleControl()
        case "i": setInfoShown(!infoShownNow)
        case "h", "?":
            showHelp.toggle()
            defer { objectWillChange.send() }   // the I switch under the preview follows both ways (check 48 L5, 49 L4)
            if showHelp {
                helpSaved = (infoHidden, infoOnFull)
                infoHidden = false; infoOnFull = true
            } else if let h = helpSaved {
                (infoHidden, infoOnFull) = h   // back to how it was before H

                helpSaved = nil
            }
            refreshInfo()
        case "f": toggleFullscreen()
        case "d": moveToNextScreen()
        case "o": selectNextOutput()
        case "l": selectNextLayer()
        case "a": setAudio(!audioOn)
        case "n": toggleIdent()
        case "t": showLabels.toggle()
        case "p": handTool.toggle()
        case "c": cropKey.toggle()   // the crop frame on the Preview (Illustrator-style)
        case "'": previewGrid.toggle()   // Illustrator's Show Grid
        case ";": snapToGrid.toggle(); snapToObjects = snapToGrid   // snapping on / off
        case "v": handTool = false   // the selection (arrow) tool, the default
        case "z": if shift { fitPreviewToLayer() } else { return false }
        case "q": NSApp.terminate(nil)
        case "g", "e", "w", "b", "+", "=", "-", "_", "[", "]", "0":
            guard hasLayer else { notify(L("レイヤーを選んでください", "Select a layer")); return true }
            switch ch {
            case "g": s.showGrid.toggle()
            case "e": toggleEdit(.corners); return true
            case "w": toggleEdit(.bezier); return true   // one mesh mode with handles (Akira 2026-12-03)
            case "b": toggleEdit(.bezier); return true
            case "+", "=": s.scale *= shift ? 1.1 : 1.01
            case "-", "_": s.scale /= shift ? 1.1 : 1.01
            case "[": s.rotation += shift ? 5 : 0.5
            case "]": s.rotation -= shift ? 5 : 0.5
            default:
                switch editMode {
                case .corners: s.resetCorners()
                case .bezier: s.resetMesh(); s.resetMeshTangents()
                case .none: s.resetTransform()
                }
            }
            updateLook(s)
        default: return false
        }
        return true
    }
}
