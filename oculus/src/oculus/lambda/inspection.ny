# Inspect the active desk's committed instruments and port topology.
module oculus.lambda.inspection

import nil.std.core
import nil.std.collections
import anomalous.desk
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.wiring
import lambda.surface.wiring_view
import lambda.surface.monitor
import lambda.surface.desktop
import lambda.surface.reactor
import lambda.surface.launcher
import oculus.lambda.history
import oculus.lambda.stage

pub struct saved_wire
    source: i32
    target: i32
end struct

pub struct Workbench
    desk: Desktop
    names: vec<text>
    ui: Launcher
    stage: Stage
    history: History
    snap: bool
    lens: WireView
    wires: Wiring
    pending: array<saved_wire>
    link_revision: i64
end struct

const usage_type: text = "application/vnd.anomalous.usage-permille.v1"

# A personal desk can combine several packages. Its tab names the owner of
# the arrangement, while each instrument retains its own Reactor provenance.
fn owner_of(kind: i32) -> text
    if kind == desk_none then return "" end if
    for entry in [reactor_time, reactor_workspace, reactor_monitor, reactor_signal]
        if reactor_piece(entry, 0) == kind or reactor_piece(entry, 1) == kind then
            return reactor_id(entry)
        end if
    end for
    return ""
end fn

fn producer(kind: i32) -> bool
    return kind == desk_cpu or kind == desk_memory
end fn

fn monitor_state(installed: bool, allowed: bool, status: i32) -> text
    if not installed then return "unavailable" end if
    if not allowed or status == monitor_locked then return "locked" end if
    if status == monitor_live then return "live" end if
    if status == monitor_stale then return "stale" end if
    return "waiting"
end fn

# The wire has already been resolved against both card and atom identities
# by wire_source. Check delivery to this input without opening the sample ring.
fn receiving(book: Workbench, target: i32) -> bool
    let page = book.desk.page
    let card = edge(page.card_id, target)
    let atom = edge(page.atom_id, edge(page.card_first_atom, target))
    let mut i: i32 = 0
    while i < wire_count(book.wires)
        if edge(book.wires.targets, i) == card and edge(book.wires.target_atoms, i) == atom then
            return value_at(book.wires.received, i) > 0
        end if
        i = i + 1
    end while
    return false
end fn

# The caller supplies current_book(strip's owner) from this same presentation.
# Only copied metadata leaves this boundary. Neither the staged replica nor a
# drag preview supplies identities or ordering.
pub fn desk_metadata(strip: desk_strip, book: Workbench, monitor: bool, signal: bool,
        allowed: bool, feed_status: i32) -> Result<desk_snapshot, text>
    let page = book.desk.page
    let count = card_count(page)
    if not check(page) or atom_count(page) != count then
        return Result.Error("Invalid instrument page")
    end if
    let shapes: array<desk_shape> = []
    let ports: array<shape_port> = []
    let links: array<desk_wire> = []
    let pending: array<i32> = []
    let selected = text_of(book.names, edge(page.card_id, book.desk.selected))
    let status = monitor_state(monitor, allowed, feed_status)
    let mut i: i32 = 0
    while i < count
        let atom = edge(page.card_first_atom, i)
        let card_id = text_of(book.names, edge(page.card_id, i))
        let atom_id = text_of(book.names, edge(page.atom_id, atom))
        let kind = instrument(book.desk, book.names, i)
        let owner = owner_of(kind)
        if owner == "" or card_named(page, book.names, card_id) != i
            or edge(page.atom_card, atom) != i or edge(page.atom_next, atom) != none_index then
            return Result.Error("Invalid instrument identity")
        end if
        let mut state = "ready"
        let mut direction = ""
        if producer(kind) then
            state = status
            direction = "out"
        else if kind == desk_peak then
            state = "unconnected"
            if not signal then state = "unavailable" end if
            direction = "in"
        end if
        let staged = on_stage(book.stage) and (book.stage.first == card_id or book.stage.second == card_id)
        shapes.push(desk_shape { card_id: card_id, atom_id: atom_id, module_id: instrument_id(kind),
            package_id: owner, title: instrument_title(kind), state: state, selected: card_id == selected,
            staged: staged })
        if direction != "" then
            ports.push(shape_port { atom_id: atom_id, port_id: "usage", direction: direction, content_type: usage_type })
        end if
        pending.push(none_index)
        i = i + 1
    end while

    # Saved proposals are local rows after the host remaps a compaction.
    # Validate every row before indexing and keep the original input order.
    for pair in book.pending
        if pair.source < 0 or pair.source >= count or pair.target < 0 or pair.target >= count then
            return Result.Error("Unknown saved wire endpoint")
        end if
        if pending[pair.target] != none_index then return Result.Error("Duplicate saved input") end if
        pending[pair.target] = pair.source
    end for
    let active = monitor and signal and allowed and book.wires.allowed and book.wires.compatible
    let mut resolved: i32 = 0
    i = 0
    while i < count
        let mut source = none_index
        if active then source = wire_source(book.wires, book.desk, i) end if
        let connected = source != none_index
        if connected then
            if pending[i] != none_index then return Result.Error("Duplicate wire input") end if
            resolved = resolved + 1
        else
            source = pending[i]
        end if
        if source != none_index then
            if source < 0 or source >= count or not producer(instrument(book.desk, book.names, source))
                or instrument(book.desk, book.names, i) != desk_peak then
                return Result.Error("Invalid usage endpoints")
            end if
            links.push(desk_wire { source_atom: shapes[source].atom_id, source_port: "usage",
                target_atom: shapes[i].atom_id, target_port: "usage", connected: connected })
            if connected then
                shapes[i].state = "waiting"
                if status == "stale" then shapes[i].state = "stale"
                else if status == "live" and receiving(book, i) then shapes[i].state = "live" end if
            else if signal then
                shapes[i].state = "saved"
            end if
        end if
        i = i + 1
    end while
    if active and resolved != wire_count(book.wires) then return Result.Error("Stale wire identity") end if
    return inspect_desk(strip, page.revision as i64, book.link_revision, shapes, ports, links)
end fn

# Browse by atom ID, preserving the desk selection.
pub fn shape_at(snapshot: desk_snapshot, atom_id: text) -> i64
    let mut at: i64 = 0
    let mut i: i64 = 0
    for item in snapshot.shapes
        if item.atom_id == atom_id then return i end if
        if item.selected then at = i end if
        i = i + 1
    end for
    return at
end fn

pub fn shape_route(snapshot: desk_snapshot, item: desk_shape) -> text
    let mut route = ""
    let mut count: i64 = 0
    for wire in snapshot.wires
        if wire.source_atom == item.atom_id or wire.target_atom == item.atom_id then
            if count == 0 then
                let source = inspect_shape(snapshot, wire.source_atom).unwrap()
                let target = inspect_shape(snapshot, wire.target_atom).unwrap()
                route = source.title + "  →  " + target.title
                if not wire.connected then route = route + "    /    saved" end if
            end if
            count = count + 1
        end if
    end for
    if count > 1 then route = route + "    +" + Convert.i64_to_text(count - 1) end if
    if route != "" then return route end if
    for port in snapshot.ports
        if port.atom_id == item.atom_id then return port.port_id + "    /    " + port.direction end if
    end for
    return item.package_id
end fn
