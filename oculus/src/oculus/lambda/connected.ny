# Data-bearing cards use Lambda's checked endpoints and current readings.
# A temporary stage has its own card arena. Never look up a live wire with
# the temporary arena's indices or use the projection to authorize an edit.
module oculus.lambda.connected

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.wiring
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.surface.monitor
import oculus.lambda.peak_adapter
import lambda.surface.scene
import lambda.surface.wiring_view
import oculus.lambda.unibar
import oculus.lambda.stage

pub fn offers_ports(d: Desktop, names: vec<text>) -> bool
    let mut i: i32 = 0
    while i < card_count(d.page)
        let kind = instrument(d, names, i)
        if kind == desk_cpu or kind == desk_memory or kind == desk_peak then return true end if
        i = i + 1
    end while
    return false
end fn

# A handle is meaningful only in the retained string table of this desk.
# Both card and atom must survive a compaction or undo.
pub fn surviving_port(old: Desktop, next: Desktop, index: i32) -> i32
    let card = edge(old.page.card_id, index)
    let atom = edge(old.page.atom_id, edge(old.page.card_first_atom, index))
    if card < 0 or atom < 0 then return none_index end if
    let mut i: i32 = 0
    while i < card_count(next.page)
        if edge(next.page.card_id, i) == card and
           edge(next.page.atom_id, edge(next.page.card_first_atom, i)) == atom then return i end if
        i = i + 1
    end while
    return none_index
end fn

pub fn connection_hint(ui: WireView, wires: Wiring, desk: Desktop, names: vec<text>) -> text
    if ui.note != "" then return ui.note end if
    if not wires.compatible then return "Matching Monitor and Signal ports required" end if
    if not wires.allowed then return "Allow Monitor access to share usage with Peak" end if
    if ui.source >= 0 then
        let mut to = ui.focus
        if ui.hover >= 0 and ui.hover != ui.source then to = ui.hover end if
        if to < 0 then return "Add a Peak input from Signal" end if
        let refusal = wire_refusal(wires, desk, names, ui.source, to)
        if refusal != "" then return refusal end if
        return "Choose a Peak input    /    Enter to connect    /    Esc to cancel"
    end if
    if wire_source(wires, desk, ui.focus) >= 0 then
        return "Click the connected input or press Delete to disconnect"
    end if
    if ui.focus >= 0 and instrument(desk, names, ui.focus) == desk_peak then
        return "Choose a CPU or Memory output    /    Tab for next port"
    end if
    return "Drag an output to Peak    /    Tab for next port    /    Enter to select"
end fn

pub fn connected_stage(stage: Stage, desk: Desktop, names: vec<text>, v: Viewport,
        feed: Monitor, wires: Wiring, signal: bool) -> (Scene, vec<text>)
    let (scene, words) = describe_connected_desktop(stage.desk, stage.names, v, feed,
        new_wiring(false), signal, true)
    let layout = desktop_layout(stage.desk)
    let mut out = scene
    let mut i: i32 = 0
    while i < card_count(stage.desk.page)
        if instrument(stage.desk, stage.names, i) == desk_peak then
            let mut id = stage.first
            if i == 1 then id = stage.second end if
            let target = card_named(desk.page, names, id)
            let at = desktop_rect(stage.desk, layout, i)
            let mut input = ""
            let mut title = "PEAK    /    30 S"
            let source = wire_source(wires, desk, target)
            if source >= 0 then
                input = instrument_title(instrument(desk, names, source))
                title = "PEAK    /    " + input + "    /    30 S"
            end if
            out = fill(out, depth_surface, role_field, at.x, at.y, at.width, at.height)
            out = corner_marks(out, depth_surface, role_line, at.x, at.y, at.width, at.height, 13)
            out = staged_peak(out, words, at, wire_reading(wires, desk, target), input,
                signal, wires.compatible, wires.allowed, v.width, v.height)
            out = bar_caption(out, words, at.x + 22, at.y + 17, title, text_ambient, role_ink)
        end if
        i = i + 1
    end while
    return (out, words)
end fn
