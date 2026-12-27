module oculus.lambda.profile_smoke

import nil.std.core
import nil.std.io
import nil.std.system
import anomalous.desk
import vessels.cleanup
import vessels.cleanup_host
import lambda.host.metrics
import lambda.host.permission
import lambda.host.wiring
import lambda.lattice.document
import lambda.surface.desktop
import lambda.surface.monitor
import oculus.lambda.uniscreen
import oculus.lambda.profile
import oculus.lambda.canvas
import oculus.lambda.commands

fn require_profile(ok: bool, why: text)
    if not ok then panic(why) end if
end fn

fn saved(p: Profile, version: i64)
    let issue = save_profile(p)
    require_profile(issue == "", "Save failed " + issue)
    require_profile(p.version == version, "Unexpected layout version " + Convert.i64_to_text(p.version))
end fn

fn drag_preview(p: Profile)
    let s = p.screen
    let book = current_book(s)
    let page = book.desk.page
    let top = card_count(page) - 1
    let x = value_at(page.card_x, top) + 30
    let y = value_at(page.card_y, top) + 30
    screen_pointer(s, desk_press, x, y)
    screen_pointer(s, desk_move, x + 35, y + 25)
    require_profile(book.desk.drag == drag_move, "Did not start a drag")
    saved(p, 1)
    screen_cancel(s)
    saved(p, 1)
end fn

fn press_control(s: Uniscreen, id: text)
    for c in controls(s)
        if c.id == id and c.enabled then
            let x = c.x + c.w / 2
            let y = c.y + c.h / 2
            screen_pointer(s, desk_press, x, y)
            screen_pointer(s, desk_release, x, y)
            return
        end if
    end for
    panic("Missing profile control " + id)
end fn

fn edit(p: Profile)
    let s = p.screen
    screen_key(s, 110, false)
    screen_key(s, 101, false)
    screen_key(s, 97, false)
    screen_key(s, 13, false)
    saved(p, 2)
    screen_key(s, 116, false)
    saved(p, 3)
    screen_key(s, 115, false)
    press_control(s, "category.drawer")
    press_control(s, "left")
    saved(p, 4)
    press_control(s, "minus")
    saved(p, 5)
    press_control(s, "category.appearance")
    press_control(s, "motion")
    saved(p, 6)
    screen_key(s, 27, false)
    # A different desk's edit must count even when the active page is unchanged.
    let book = s.books[0]
    let (next, names) = desktop_input(book.desk, book.names, desk_add, 0, 0)
    book.desk = next
    book.names = names
    saved(p, 7)
end fn

fn verify(p: Profile)
    let s = p.screen
    require_profile(s.books.len() == 3 and s.strip.active == "workbench-3"
        and s.strip.tabs[2].title == "a" and s.strip.tabs[2].personal, "Lost personal desk")
    require_profile(s.drawer.edge == "left" and s.drawer.anchor == 500 and not s.dark
        and s.reduce_motion and s.panel == "", "Lost appearance or restored an inlay")
    require_profile(card_count(s.books[0].desk.page) == 3, "Lost background edit")
    saved(p, 7)
end fn

# Exercise the same autosave boundary as the Linux host. No sample ever
# comes from the machine running the proof.
fn save_connection(p: Profile)
    let s = p.screen
    install_packages(s, true, true, true)
    add_wiring_desk(s)
    let book = current_book(s)
    let revision = book.desk.page.revision
    require_profile(book.lens.visible and book.link_revision == 0, "Expected a new Wiring desk")
    saved(p, 2)
    # P, Tab, Enter grants access for this session. The next Enter selects CPU.
    screen_key(s, 112, false)
    screen_key(s, 9, false)
    screen_key(s, 13, false)
    screen_key(s, 13, false)
    require_profile(metrics_allowed(s.metrics) and book.lens.source == 0, "Could not select CPU")
    saved(p, 2)
    screen_key(s, 13, false)
    require_profile(wire_source(book.wires, book.desk, 2) == 0 and book.link_revision == 1
        and book.desk.page.revision == revision, "Expected a wire-only edit")
    monitor_update(s.feed, 1000, 218, 485)
    sync_readings(s, 1000)
    require_profile(wire_reading(book.wires, book.desk, 2).current == 218, "Missing CPU reading")
    saved(p, 3)
    monitor_update(s.feed, 2000, 620, 379)
    sync_readings(s, 2000)
    saved(p, 3)
    screen_key(s, 99, false)
    screen_key(s, 49, false)
    screen_key(s, 27, false)
    require_profile(s.canvas.mode == plain_canvas, "Canvas mode did not change")
    saved(p, 4)
    s.bindings = change_binding(s.bindings, "theme", 0, 0, false).unwrap()
    s.bindings = change_binding(s.bindings, "settings", 106, 4, false).unwrap()
    saved(p, 5)
    # The saved copy must not alias an edited row, even at the same length.
    for row in s.bindings
        if row.id == "settings" then row.mods = 2 end if
    end for
    saved(p, 6)
    require_profile(change_binding(s.bindings, "settings", 97, 0, false).is_error(), "Reassigned Activity's key")
    saved(p, 6)
end fn

fn reopened_connection(p: Profile, pending: i64)
    let s = p.screen
    let book = current_book(s)
    require_profile(s.strip.active == "workbench-3" and card_count(book.desk.page) == 3
        and instrument(book.desk, book.names, 0) == desk_cpu
        and instrument(book.desk, book.names, 2) == desk_peak, "Lost Wiring desk")
    require_profile(book.pending.len() == pending and book.link_revision == 0, "Unexpected saved connections")
    require_profile(s.canvas.mode == plain_canvas and s.panel == "", "Lost canvas or reopened a transient control")
    let map = bind_commands(default_commands(), s.bindings).unwrap()
    if pending == 1 then
        require_profile(s.bindings.len() == 2 and command_for(map, 106, 2) == "settings"
            and command_for(map, 116, 0) == "", "Lost shortcut overrides at restart")
    else
        require_profile(s.bindings.len() == 0 and command_for(map, 115, 0) == "settings"
            and command_for(map, 116, 0) == "theme", "Shortcut reset did not survive restart")
    end if
    require_profile(not s.access.granted and granted_count(s.metrics.policy) == 0 and s.feed.count == 0
        and wire_count(book.wires) == 0 and book.wires.window.count == 0
        and ledger_length(book.wires.policy) == 0, "Restored live access or readings")
    install_packages(s, true, true, true)
    require_profile(not metrics_allowed(s.metrics) and wire_count(book.wires) == 0
        and not wire_reading(book.wires, book.desk, 2).live, "Registration revived a connection")
end fn

fn forget_connection(p: Profile)
    reopened_connection(p, 1)
    let s = p.screen
    let book = current_book(s)
    let revision = book.desk.page.revision
    require_profile(book.pending[0].source == 0 and book.pending[0].target == 2, "Wrong saved endpoints")
    let dark = s.dark
    screen_key(s, 116, false)
    screen_key(s, 115, false)
    require_profile(s.dark == dark and s.panel == "", "A displaced shortcut still ran")
    screen_chord(s, 106, 2)
    require_profile(s.panel == "settings", "Restored Ctrl+J did not open Settings")
    press_control(s, "category.shortcuts")
    press_control(s, "reset.all")
    saved(p, 6)
    press_control(s, "reset.all")
    press_control(s, "close")
    saved(p, 7)
    press_control(s, "wiring")
    press_control(s, "review")
    require_profile(s.panel == "review" and not metrics_allowed(s.metrics), "Review requires no access")
    saved(p, 7)
    press_control(s, "forget")
    require_profile(book.pending.len() == 0 and book.link_revision == 1 and book.desk.page.revision == revision
        and ledger_length(s.metrics.policy) == 0 and wire_count(book.wires) == 0, "Forget changed access or cards")
    saved(p, 8)
end fn

fn storage_key(p: Profile, key: i64, shift: bool)
    screen_key(p.screen, key, shift)
    profile_cleanup_dispatch(p)
end fn

fn storage_press(p: Profile, id: text)
    press_control(p.screen, id)
    profile_cleanup_dispatch(p)
end fn

# Only the proof owner deposits known bytes in this disposable profile.
# Every preview and delete goes through a real Settings key or pointer event.
fn storage_review(p: Profile)
    let s = p.screen
    let cache: array<u8> = [11 as u8, 12 as u8]
    let temporary: array<u8> = [42 as u8]
    let trash: array<u8> = [17 as u8, 18 as u8, 19 as u8, 20 as u8]
    require_profile(exec_anomalous_vessel_cleanup_deposit(s.cleanup, cleanup_cache, cache)
        and exec_anomalous_vessel_cleanup_deposit(s.cleanup, cleanup_temporary, temporary)
        and exec_anomalous_vessel_cleanup_deposit(s.cleanup, cleanup_trash, trash), "Could not stage cleanup data")
    storage_key(p, 115, false)
    storage_press(p, "category.storage")
    storage_key(p, 127, true)
    storage_press(p, "cleanup.preview")
    require_profile(s.cleanup.ready and s.cleanup.message == "3 B selected", "Default preview included trash")
    storage_key(p, 116, false)
    require_profile(not s.cleanup.ready, "A scope change kept a review")
    storage_key(p, 112, false)
    require_profile(s.cleanup.ready and s.cleanup.message == "7 B selected (4 B trash)", "Wrong opt-in preview")
    storage_key(p, 27, false)
    require_profile(not s.cleanup.ready and not s.cleanup.include_trash, "Escape retained a review")
    perform_command(s, "category.storage")
    storage_key(p, 112, false)
    storage_key(p, 13, false)
    storage_key(p, 127, false)
    require_profile(s.cleanup.ready and s.cleanup.message == "3 B selected", "A plain key committed cleanup")
    storage_press(p, "cleanup.apply")
    require_profile(not s.cleanup.ready and s.cleanup.message == "Removed 3 B", "Manual cleanup failed")
    storage_press(p, "cleanup.trash")
    storage_press(p, "cleanup.preview")
    require_profile(s.cleanup.ready and s.cleanup.message == "4 B selected (4 B trash)", "Lost the excluded trash")
    storage_key(p, 127, true)
    require_profile(not s.cleanup.ready and not s.cleanup.include_trash and s.cleanup.message == "Removed 4 B",
        "The one-time trash approval survived deletion")
    saved(p, 1)
end fn

fn storage_preferences(p: Profile, restored: bool)
    let s = p.screen
    require_profile(s.cleanup.available and not s.cleanup.ready and not s.cleanup.include_trash,
        "Storage reopens without a review or trash approval")
    perform_command(s, "category.storage")
    if restored then
        require_profile(s.cleanup.cadence == 7 and s.cleanup.due > 0, "Lost the weekly cleanup schedule")
        let due = s.cleanup.due
        let payload: array<u8> = [23 as u8]
        require_profile(exec_anomalous_vessel_cleanup_deposit(s.cleanup, cleanup_cache, payload)
            and exec_anomalous_vessel_cleanup_deposit(s.cleanup, cleanup_trash, payload), "Stage scheduled data")
        profile_cleanup_tick(p, due - 1)
        storage_press(p, "cleanup.preview")
        require_profile(s.cleanup.ready and s.cleanup.message == "1 B selected", "Early cleanup")
        profile_cleanup_tick(p, due)
        require_profile(s.cleanup.ready and s.cleanup.due == due, "Schedule interrupted a review")
        storage_key(p, 27, false)
        profile_cleanup_tick(p, due)
        require_profile(s.cleanup.due > due, "Due cleanup did not advance")
        perform_command(s, "category.storage")
        storage_press(p, "cleanup.trash")
        storage_press(p, "cleanup.preview")
        require_profile(s.cleanup.ready and s.cleanup.message == "1 B selected (1 B trash)",
            "Scheduled cleanup did not preserve exactly the discarded user item")
        storage_key(p, 27, false)
        perform_command(s, "category.storage")
        storage_press(p, "cleanup.schedule")
        require_profile(s.cleanup.cadence == 0, "Could not turn the schedule off")
        return
    end if
    require_profile(s.cleanup.cadence == 0, "A new profile scheduled cleanup")
    storage_key(p, 127, true)
    require_profile(not s.cleanup.ready, "Deletion without a review")
    storage_key(p, 115, false)
    require_profile(s.cleanup.cadence == 1, "Daily schedule")
    storage_press(p, "cleanup.schedule")
    require_profile(s.cleanup.cadence == 7, "Weekly schedule")
    storage_press(p, "cleanup.trash")
    require_profile(s.cleanup.include_trash, "Trash opt-in")
    storage_press(p, "find")
    require_profile(not s.cleanup.include_trash and not s.cleanup.ready, "Search kept a review")
    storage_key(p, 27, false)
    storage_key(p, 116, false)
    require_profile(s.cleanup.include_trash, "Keyboard opt-in")
    storage_press(p, "category.display")
    require_profile(not s.cleanup.include_trash and not s.cleanup.ready, "Leaving Storage kept a review")
    storage_press(p, "category.storage")
    storage_press(p, "cleanup.trash")
    saved(p, 1)
end fn

fn refuse_save(p: Profile)
    p.screen.dark = not p.screen.dark
    let issue = save_profile(p)
    require_profile(issue != "", "Wrote to unexpected storage")
    p.screen.dark = not p.screen.dark
    require_profile(save_profile(p) == issue, "Failed save did not stop further writes")
end fn

fn main() -> i32
    let action = arg(0)
    let directory = arg(1)
    let opened = open_profile(directory)
    let p = opened.profile
    if action == "reject" then
        require_profile(opened.issue != "" and save_profile(p) != "", "Accepted or reset a damaged profile")
        return 0
    end if
    require_profile(opened.issue == "", "Could not open " + opened.issue)
    if action == "create" then
        require_profile(p.screen.strip.active == "time" and p.version == 1, "Expected a fresh profile")
        require_profile(open_profile(directory).issue != "", "Shared the exclusive lock")
    else if action == "storage" then storage_review(p)
    else if action == "schedule" then storage_preferences(p, false)
    else if action == "reopen-schedule" then storage_preferences(p, true)
    else if action == "disabled" then
        require_profile(p.screen.cleanup.cadence == 0 and not p.screen.cleanup.ready
            and not p.screen.cleanup.include_trash, "A disabled schedule came back")
    else if action == "ephemeral" then
        require_profile(not p.screen.cleanup.available, "An ephemeral profile opened storage")
        screen_key(p.screen, 116, false)
        saved(p, 0)
    else if action == "drag" then drag_preview(p)
    else if action == "edit" then edit(p)
    else if action == "verify" then verify(p)
    else if action == "connect" then save_connection(p)
    else if action == "forget" then forget_connection(p)
    else if action == "forgotten" then
        reopened_connection(p, 0)
        saved(p, 8)
    else if action == "resave" then
        verify(p)
        screen_key(p.screen, 116, false)
        saved(p, 8)
    else if action == "rotated" then
        require_profile(p.screen.dark and p.screen.strip.active == "workbench-3", "Lost next commit")
        saved(p, 8)
    else if action == "refuse" then refuse_save(p)
    else if action == "damaged" then
        # Simulate a file replaced after open. Check before writing the spare.
        let damaged: array<u8> = [42 as u8]
        let file = arg(2)
        require_profile(file == "settings.bin" or file == "layout-1", "Unexpected damage fixture")
        require_profile(write_bytes_durable(directory + "/" + file, damaged, true).unwrap(), "Damage fixture failed")
        refuse_save(p)
    else panic("Unknown profile proof") end if
    require_profile(close_profile(p) == "", "Could not close profile")
    require_profile(not p.screen.cleanup.available and not p.screen.cleanup.ready and not p.screen.cleanup.include_trash,
        "Closed profile retained cleanup access")
    require_profile(save_profile(p) != "", "Closed profile accepted a write")
    return 0
end fn
