module oculus.lambda.inspection_smoke

import nil.std.core
import nil.std.text
import nil.std.collections
import anomalous.desk
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.permission
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.surface.monitor
import lambda.surface.scene
import oculus.lambda.scene_cells
import oculus.lambda.inspection
import oculus.lambda.uniscreen

fn require(ok: bool, why: text)
    if not ok then panic(why) end if
end fn

fn press(s: Uniscreen, id: text)
    for c in controls(s)
        if c.id == id and c.enabled then
            screen_pointer(s, desk_press, c.x + c.w / 2, c.y + c.h / 2)
            screen_pointer(s, desk_release, c.x + c.w / 2, c.y + c.h / 2)
            return
        end if
    end for
    panic("Missing control " + id)
end fn

fn terminal(s: Uniscreen, command: text)
    screen_key(s, 96, false)
    let mut i: i64 = 0
    while i < command.len()
        screen_key(s, byte_at(command, i), false)
        i = i + 1
    end while
    screen_key(s, 13, false)
end fn

# Compare actual inlay text primitives with the same read available to a
# client. A name elsewhere in the scene or in the string table cannot pass.
fn displayed(s: Uniscreen, atom: text, state: text, route: text)
    let shot = inspect_screen(s).unwrap()
    let item = inspect_shape(shot, atom).unwrap()
    require(s.panel == "shapes" and item.state == state and shape_route(shot, item) == route, "inspector metadata")
    let mut status = to_upper(state)
    if item.staged then status = status + "    /    STAGED" end if
    let identity = item.card_id + "     /     " + shot.tab.id + "     /     rev " + Convert.i64_to_text(shot.revision)
    let (scene, words) = screen_scene(s, Viewport { width: s.width, height: s.height, dark: s.dark,
        utc_day: 0, utc_seconds: 0, pointer_x: -1, pointer_y: -1 })
    let mut labels: i32 = 0
    let mut i: i32 = 0
    while i < primitive_count(scene)
        if scene_cell(scene.kind, i) == draw_text then
            let y = scene_cell(scene.y, i)
            let label = text_of(words, scene_cell(scene.text, i))
            if (y == 412 and label == item.title) or (y == 425 and label == status)
                or (y == 486 and label == item.module_id + "     /     " + atom)
                or (y == 586 and label == route) or (y == 661 and label == identity) then
                labels = labels + 1
            end if
        end if
        i = i + 1
    end while
    require(labels == 5, "Displayed shape disagrees with " + atom + " on " + shot.tab.id)
end fn

fn local_shapes()
    let s = new_screen()
    let before = inspect_screen(s).unwrap()
    require(before.tab.id == "time" and before.shapes.len() == 2 and before.ports.len() == 0
        and before.shapes[0].card_id == "card-0" and before.shapes[0].module_id == "lambda.clock"
        and before.shapes[1].module_id == "lambda.calendar" and before.shapes[1].selected, "Time identities")
    press(s, "stage")
    let staged = inspect_screen(s).unwrap()
    require(not staged.shapes[0].staged and staged.shapes[1].staged and not before.shapes[1].staged,
        "the original Calendar is staged, not the replica's first row")
    press(s, "activity")
    press(s, "shapes")
    displayed(s, "atom-2", "ready", "lambda.time")
    screen_key(s, 1001, false)
    displayed(s, "atom-0", "ready", "lambda.time")
    screen_key(s, 1002, false)
    require(s.inspecting == "atom-2" and current_book(s).desk.selected == 1, "browsing preserves selection")
    screen_key(s, 27, false)
    press(s, "home")
    require(not inspect_screen(s).unwrap().shapes[1].staged, "held stage is inactive")
    screen_key(s, 105, false)
    press(s, "tab.workspace")
    let workspace = inspect_screen(s).unwrap()
    require(workspace.generation > before.generation and workspace.tab.id == "workspace" and s.inspecting == ""
        and workspace.shapes[0].module_id == "lambda.geometry" and workspace.shapes[1].module_id == "lambda.session",
        "the same local IDs resolve in the current desk")
    terminal(s, "inspect atom-0")
    displayed(s, "atom-0", "ready", "lambda.workspace")
    screen_key(s, 27, false)
    terminal(s, "inspect atom-99")
    require(s.panel == "terminal" and s.reply == "Unknown atom on this desk"
        and current_book(s).desk.page.revision == workspace.revision, "unknown atom stays in Terminal")
end fn

fn change_access(s: Uniscreen)
    screen_key(s, 112, false)
    screen_key(s, 9, false)
    screen_key(s, 13, false)
end fn

fn usage_shapes()
    let s = new_screen()
    install_packages(s, true, true, true)
    add_wiring_desk(s)
    let book = current_book(s)
    let initial = inspect_screen(s).unwrap()
    require(initial.shapes[0].package_id == "org.anomalous.monitor" and initial.shapes[0].state == "locked"
        and initial.shapes[1].module_id == "org.anomalous.monitor.memory"
        and initial.shapes[2].package_id == "org.anomalous.signal" and initial.shapes[2].state == "unconnected"
        and initial.ports.len() == 3 and initial.ports[1].direction == "out" and initial.ports[2].direction == "in"
        and initial.ports[1].content_type == "application/vnd.anomalous.usage-permille.v1"
        and initial.wires.len() == 0, "declarations grant no access")
    change_access(s)
    monitor_update(s.feed, 1000, 167, 791)
    sync_readings(s, 1000)
    screen_key(s, 9, false)
    screen_key(s, 13, false)
    screen_key(s, 13, false)
    let link = inspect_screen(s).unwrap()
    require(link.link_revision > initial.link_revision and link.wires.len() == 1 and link.wires[0].connected
        and link.wires[0].source_atom == "atom-2" and link.wires[0].target_atom == "atom-4"
        and link.wires[0].source_port == "usage" and link.wires[0].target_port == "usage"
        and link.shapes[1].state == "live" and link.shapes[2].state == "waiting", "no preconnection sample")
    monitor_update(s.feed, 1200, 472, 218)
    sync_readings(s, 1200)
    press(s, "activity")
    screen_key(s, 105, false)
    displayed(s, "atom-4", "live", "Memory  →  Peak")
    monitor_status(s.feed, monitor_stale)
    sync_readings(s, 1300)
    displayed(s, "atom-4", "stale", "Memory  →  Peak")
    require(link.shapes[2].state == "waiting" and ledger_length(book.wires.policy) == 5
        and book.desk.page.revision == initial.revision, "inspection is a detached read")
    screen_key(s, 27, false)
    change_access(s)
    let revoked = inspect_screen(s).unwrap()
    require(revoked.shapes[1].state == "locked" and not revoked.wires[0].connected, "revoke parks the link")
    screen_key(s, 105, false)
    displayed(s, "atom-4", "saved", "Memory  →  Peak    /    saved")
    screen_key(s, 27, false)
    press(s, "desktop")
    screen_pointer(s, desk_press, 404, 156)
    screen_pointer(s, desk_release, 404, 156)
    install_packages(s, false, false, false)
    let missing = inspect_screen(s).unwrap()
    require(missing.shapes.len() == 2 and missing.shapes[0].state == "unavailable"
        and missing.shapes[1].state == "unavailable" and missing.wires[0].source_atom == "atom-2"
        and missing.wires[0].target_atom == "atom-4" and not missing.wires[0].connected,
        "compaction preserves only the saved endpoint identities")
end fn

fn main() -> i32
    local_shapes()
    usage_shapes()
    println("oculus inspection smoke passed")
    return 0
end fn
