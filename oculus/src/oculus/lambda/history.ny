# One history per open desk. The name table grows with that desk and keeps
# its existing handles. Replacing the desk or its table starts a new history.
module oculus.lambda.history

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.permission
import lambda.host.surface
import lambda.surface.desktop

# Match the Antimatter arrangement store. Neither stack contains authority.
const history_limit: i64 = 50

pub struct History
    past: array<Lattice>
    future: array<Lattice>
end struct

pub fn empty_history() -> History
    let past: array<Lattice> = []
    let future: array<Lattice> = []
    return History { past: past, future: future }
end fn

# Never mutate a previously returned stack. Its entries are private snapshots,
# copied on the way in and again when promoted to an editable page.
fn window(pages: array<Lattice>, first: i64, limit: i64) -> array<Lattice>
    let mut kept: array<Lattice> = []
    let mut i = first
    while i < limit
        kept.push(pages[i])
        i = i + 1
    end while
    return kept
end fn

fn pushed(pages: array<Lattice>, page: Lattice) -> array<Lattice>
    let mut first = pages.len() + 1 - history_limit
    if first < 0 then first = 0 end if
    let mut kept = window(pages, first, pages.len())
    kept.push(copy_of(page))
    return kept
end fn

# Call once after a successful edit, including an entire Reactor placement.
pub fn remember(h: History, old_page: Lattice) -> History
    if not check(old_page) then return h end if
    let future: array<Lattice> = []
    return History { past: pushed(h.past, old_page), future: future }
end fn

pub fn can_replay(h: History, backwards: bool) -> bool
    if backwards then return h.past.len() > 0 end if
    return h.future.len() > 0
end fn

fn handles_fit(column: vec<i32>, count: i32) -> bool
    let mut i: i32 = 0
    while i < vec_length(column)
        let id = value_at(column, i)
        if id < none_index or id >= count then return false end if
        i = i + 1
    end while
    return true
end fn

fn fits(page: Lattice, count: i32) -> bool
    return check(page) and handles_fit(page.cell_id, count)
        and handles_fit(page.card_id, count) and handles_fit(page.card_molecule, count)
        and handles_fit(page.card_title, count) and handles_fit(page.atom_id, count)
        and handles_fit(page.atom_type, count) and handles_fit(page.prop_key, count)
        and handles_fit(page.prop_value, count)
end fn

fn idle(page: Lattice, policy: Policy, reason: text) -> Desktop
    # Lambda owns the defaults for transient state, including the identities
    # held by Home. Never carry a gesture or a held stage across a replay.
    let (fresh, _) = new_desktop()
    fresh.page = page
    fresh.policy = policy
    fresh.reason = reason
    fresh.held = snapshot_of(page)
    return fresh
end fn

pub fn replay(h: History, d: Desktop, names: vec<text>, backwards: bool) -> (History, Desktop, vec<text>)
    if not can_replay(h, backwards) then return (h, d, names) end if
    let mut source = h.past
    let mut verb = "undo"
    if not backwards then
        source = h.future
        verb = "redo"
    end if
    let target = source[source.len() - 1]
    if d.page.revision >= 2147483647 then
        return (h, idle(d.page, d.policy, "Page revision exhausted."), names)
    end if
    if target.version != d.page.version or target.revision < 0 or target.revision >= d.page.revision
        or not fits(target, vec_length(names)) or not fits(d.page, vec_length(names)) then
        return (h, idle(d.page, d.policy, "Invalid arrangement history."), names)
    end if

    # The person requests a new arrangement against the current policy. Both
    # outcomes retain the actual ledger and the handle naming this decision.
    let (operation, table) = intern(names, verb)
    let request = act_request(person(), operation, consequence_arrangement)
    let now = ledger_forgotten(d.policy) + ledger_length(d.policy)
    let (policy, verdict) = submit(d.page, snapshot_of(d.page), d.policy, table, request, now)
    if not is_allowed(verdict) then return (h, idle(d.page, policy, verdict.because), table) end if

    # A prior revision may still be held by a gesture or another observer.
    let page = copy_of(target)
    page.revision = d.page.revision + 1
    let remaining = window(source, 0, source.len() - 1)
    let next = idle(page, policy, "")
    if backwards then
        return (History { past: remaining, future: pushed(h.future, d.page) }, next, table)
    end if
    return (History { past: pushed(h.past, d.page), future: remaining }, next, table)
end fn

# Antimatter's facing-edge test requires overlap along at least 35% of the
# shorter span. The desktop receives field thousandths on both axes.
const snap_reach: i32 = 26

fn overlaps(a: i32, size: i32, b: i32, other: i32) -> bool
    let mut start = a
    if b > start then start = b end if
    let mut end_at = a + size
    if b + other < end_at then end_at = b + other end if
    let mut shorter = size
    if other < shorter then shorter = other end if
    return shorter > 0 and (end_at - start) * 100 >= shorter * 35
end fn

struct magnet
    distance: i32
    dx: i32
    dy: i32
end struct

fn consider_edge(best: magnet, horizontal: bool, at: i32, target: i32, first: i32, last: i32)
    if target < first or target > last then return end if
    let delta = target - at
    let mut distance = delta
    if distance < 0 then distance = 0 - distance end if
    if distance >= best.distance then return end if
    best.distance = distance
    best.dx = 0
    best.dy = 0
    if horizontal then best.dx = delta else best.dy = delta end if
end fn

# Use the same adjusted point for preview and release. Lambda still owns the
# move and its policy decision. No cards are merged or resized here.
pub fn snap_point(d: Desktop, x: i32, y: i32) -> (i32, i32)
    let page = d.page
    if d.drag != drag_move or d.selected < 0 or d.selected >= card_count(page)
        or freshness(page, d.held) != accepted or (x == d.anchor_x and y == d.anchor_y)
        or cell_count(page) != 1 or value_at(page.cell_kind, 0) != kind_field
        or vec_length(page.stage_cards) != 0 then return (x, y) end if

    let left = d.origin.x + x - d.anchor_x
    let top = d.origin.y + y - d.anchor_y
    let w = d.origin.width
    let h = d.origin.height
    let at = clamp_rect(Rect { x: left, y: top, width: w, height: h })
    if at.y < desk_dock_height then at.y = desk_dock_height end if
    let best = magnet { distance: snap_reach + 1, dx: 0, dy: 0 }
    let mut i: i32 = 0
    while i < card_count(page)
        if i != d.selected then
            let other_x = value_at(page.card_x, i)
            let other_y = value_at(page.card_y, i)
            let width = value_at(page.card_width, i)
            let height = value_at(page.card_height, i)
            if overlaps(at.y, h, other_y, height) then
                consider_edge(best, true, left, other_x + width, 0, 1000 - w)
                consider_edge(best, true, left, other_x - w, 0, 1000 - w)
            end if
            if overlaps(at.x, w, other_x, width) then
                consider_edge(best, false, top, other_y + height, desk_dock_height, 1000 - h)
                consider_edge(best, false, top, other_y - h, desk_dock_height, 1000 - h)
            end if
        end if
        i = i + 1
    end while
    return (x + best.dx, y + best.dy)
end fn
