module lambda.hive_comparison
import nil.std.core
import nil.std.collections
import nil.std.text
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.permission
import lambda.surface.layout
import lambda.surface.desktop
import oculus.window.geometry
import oculus.compositor.clipping
import oculus.lambda.core
import gesture

# Each route owns an independent document, string table and decision history.
fn same(a: Desktop, at: vec<text>, b: Desktop, bt: vec<text>) -> bool
    if a.reason != b.reason or a.drag != b.drag or a.selected != b.selected then return false end if
    if a.page.revision != b.page.revision or card_count(a.page) != card_count(b.page) then return false end if
    if ledger_length(a.policy) != ledger_length(b.policy) then return false end if
    let va = desktop_layout(a)
    let vb = desktop_layout(b)
    let mut index: i32 = 0
    while index < card_count(a.page)
        let ra = desktop_rect(a, va, index)
        let rb = desktop_rect(b, vb, index)
        if gesture::compare_rect(ra.x, ra.y, ra.width, ra.height, rb.x, rb.y, rb.width, rb.height) != 0 then
            return false
        end if
        if value_at(va.order, index) != value_at(vb.order, index) then return false end if
        if instrument(a, at, index) != instrument(b, bt, index) then return false end if
        index = index + 1
    end while
    return true
end fn

fn describe(desk: Desktop, names: vec<text>) -> text
    let mut summary = Convert.i32_to_text(desk.page.revision) + "," + Convert.i32_to_text(card_count(desk.page))
                   + "," + Convert.i32_to_text(desk.selected) + "," + Convert.i32_to_text(desk.drag)
                   + "," + Convert.i32_to_text(ledger_length(desk.policy))
    if card_count(desk.page) > 0 then
        let at = desktop_rect(desk, desktop_layout(desk), 0)
        summary = summary + "," + Convert.i32_to_text(instrument(desk, names, 0))
                + "," + Convert.i32_to_text(at.x) + "," + Convert.i32_to_text(at.y)
                + "," + Convert.i32_to_text(at.width) + "," + Convert.i32_to_text(at.height)
    end if
    return summary
end fn

fn replay(start: i32) -> i32
    let (local, ns) = new_desktop()
    let (screen, ids) = new_desktop()
    let (trial, ts) = new_desktop()
    let mut linux_desk = local
    let mut linux_names = ns
    let mut core_desk = screen
    let mut core_names = ids
    let mut adjusted = trial
    let mut adjusted_names = ts
    let group = gesture::scenario(start)
    let w = gesture::width_px(start)
    let h = gesture::height_px(start)
    let bounds = rectangle_at(17, 9, w, h)
    let mut i = start
    while i < gesture::event_count() and gesture::scenario(i) == group
        let op = gesture::action_at(i)
        let x = gesture::raw_x(i)
        let y = gesture::raw_y(i)
        let frame = project_core(core_desk, bounds)
        if frame.refusal != "" then return -1 end if
        let (a, sa) = desktop_input(linux_desk, linux_names, op, gesture::linux_x(i), gesture::linux_y(i))
        let (b, sb) = core_pointer(core_desk, core_names, frame, op, x + 17, y + 9)
        if op != desk_cancel then
            if gesture::trial_x(i) != gesture::paint_inverse(x, w) then return -4 end if
            if gesture::trial_y(i) != gesture::paint_inverse(y, h) then return -5 end if
        end if
        let (c, sc) = desktop_input(adjusted, adjusted_names, op, gesture::trial_x(i), gesture::trial_y(i))
        if check(a.page) == false or check(b.page) == false or check(c.page) == false then return -2 end if
        if a.reason != "" or b.reason != "" or c.reason != "" then return -3 end if
        let mut result = "match"
        if same(a, sa, b, sb) == false then result = "drift" end if
        let mut candidate = "match"
        if same(c, sc, b, sb) == false then candidate = "drift" end if
        println(Convert.i32_to_text(i) + " " + result + " " + candidate + " "
              + describe(a, sa) + " " + describe(b, sb) + " " + describe(c, sc))
        linux_desk = a
        linux_names = sa
        core_desk = b
        core_names = sb
        adjusted = c
        adjusted_names = sc
        i = i + 1
    end while
    return i
end fn

fn main() -> i32
    let mut index: i32 = 0
    while index < gesture::event_count()
        let next = replay(index)
        if next <= index then
            println("Invalid gesture at " + Convert.i32_to_text(index))
            return 1
        end if
        index = next
    end while
    return 0
end fn
