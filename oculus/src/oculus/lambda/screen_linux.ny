# Linux host adapter. Only this module handles the display session or clock.
module oculus.lambda.screen_linux

import nil.std.core
import nil.std.system
import nil.std.datetime
import lambda.surface.scene
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.linux.display
import lambda.linux.monitor
import lambda.linux.registration
import lambda.host.metrics
import lambda.host.wiring
import lambda.lattice.document
import lambda.surface.wiring_view
import oculus.lambda.uniscreen
import oculus.lambda.inspection
import oculus.lambda.profile
import oculus.lambda.presentation
import oculus.lambda.canvas
import oculus.lambda.tooltip
import nildisplay

struct screen_event
    kind: i64
    pointer: i32
    x: i32
    y: i32
    key: i64
    shifted: bool
end struct

fn screen_code(key: i64) -> i64
    if key == ND_KEY_LEFT then return 1001 end if
    if key == ND_KEY_RIGHT then return 1002 end if
    if key == ND_KEY_UP then return 1003 end if
    if key == ND_KEY_DOWN then return 1004 end if
    if key > 0 and key <= 127 then return key end if
    return 0
end fn

# Copy input before releasing the provider snapshot. Suspended sessions
# consume lifecycle notifications only.
fn read_input(handle: i64, event: screen_event, suspended: bool) -> text
    let kind = dp_event_field(handle, "kind")
    if kind.is_error() then return kind.unwrap_error() end if
    event.kind = kind.unwrap()
    if suspended then return "" end if
    if event.kind == ND_KEY_PRESSED or event.kind == ND_KEY_RELEASED then
        let key = dp_event_field(handle, "keycode")
        if key.is_error() then return key.unwrap_error() end if
        let modifiers = dp_event_field(handle, "modifiers")
        if modifiers.is_error() then return modifiers.unwrap_error() end if
        event.key = screen_code(key.unwrap())
        event.shifted = modifiers.unwrap() % 4 != 0
        return ""
    end if
    if event.kind == ND_POINTER_MOVED then
        event.pointer = desk_move
    else if event.kind == ND_POINTER_PRESSED or event.kind == ND_POINTER_RELEASED then
        let button = dp_event_field(handle, "button")
        if button.is_error() then return button.unwrap_error() end if
        if button.unwrap() != ND_BUTTON_LEFT then return "" end if
        event.pointer = desk_press
        if event.kind == ND_POINTER_RELEASED then event.pointer = desk_release end if
    else
        return ""
    end if
    let x = dp_event_field(handle, "x_thousandths")
    if x.is_error() then return x.unwrap_error() end if
    let y = dp_event_field(handle, "y_thousandths")
    if y.is_error() then return y.unwrap_error() end if
    event.x = x.unwrap() as i32
    event.y = y.unwrap() as i32
    return ""
end fn

# The launcher verifies package bytes and supplies only its installed
# declarations. Dimension checks the schema, module plans and port types.
fn discover_packages(s: Uniscreen)
    let source = get_environment_variable("LAMBDA_MONITOR_DECLARATION").unwrap_or("")
    let sink = get_environment_variable("LAMBDA_SIGNAL_DECLARATION").unwrap_or("")
    let mut monitor = false
    let mut signal = false
    if source != "" then
        let found = discover_monitor(source)
        monitor = found.unwrap_or(false)
        if found.is_error() then println(found.unwrap_error()) end if
    end if
    if sink != "" then
        let found = discover_signal(sink)
        signal = found.unwrap_or(false)
        if found.is_error() then println(found.unwrap_error()) end if
    end if
    install_packages(s, monitor, signal, monitor and signal and compatible_signal(source, sink))
end fn

fn usage_preset(s: Uniscreen)
    if not s.compatible then
        println("Usage desk unavailable. Install compatible Monitor and Signal packages.")
        return
    end if
    # Reuse an existing personal composition with both endpoints. Never
    # overwrite a named desk or consume another tab on each launch.
    let mut selected = ""
    let mut index: i64 = 0
    for book in s.books
        let tab = s.strip.tabs[index]
        if tab.personal and (selected == "" or tab.id == s.strip.active) and needs_monitor(book.desk, book.names) then
            let mut card: i32 = 0
            while card < card_count(book.desk.page)
                if instrument(book.desk, book.names, card) == desk_peak then
                    selected = tab.id
                    break
                end if
                card = card + 1
            end while
        end if
        index = index + 1
    end for
    if selected != "" then
        if selected != s.strip.active then switch_to(s, selected) end if
        let book = current_book(s)
        if not book.lens.visible then toggle_wires(book.lens) end if
        return
    end if
    if s.books.len() >= 4 then
        println("Usage desk unavailable. All four desk slots are in use.")
        return
    end if
    add_wiring_desk(s)
end fn

fn wanted(s: Uniscreen) -> bool
    if not metrics_allowed(s.metrics) then return false end if
    for book in s.books
        if needs_monitor(book.desk, book.names) then return true end if
    end for
    return false
end fn

# A held key can cross from a menu to a permission sheet or from port
# selection to execution. Each of these steps requires its own press.
struct key_latch
    enter: bool
    access: bool
    layer: bool
    navigation: bool
    remove: bool
end struct

fn released_keys() -> key_latch
    return key_latch { enter: false, access: false, layer: false, navigation: false, remove: false }
end fn

fn fresh_key(held: key_latch, e: screen_event, modal: bool) -> bool
    let down = e.kind == ND_KEY_PRESSED
    let mut repeat = false
    if e.key == 13 then
        repeat = held.enter
        held.enter = down
    else if e.key == 112 then
        repeat = held.access
        held.access = down
    else if e.key == 119 then
        repeat = held.layer
        held.layer = down
    else if e.key == 127 then
        repeat = held.remove
        held.remove = down
    else if e.key == 9 or (e.key >= 1001 and e.key <= 1004) then
        repeat = held.navigation and modal
        held.navigation = down
    end if
    return down and not repeat
end fn

fn wire_deadline(screen: Uniscreen, book: Workbench) -> i64
    if not book.lens.visible or screen.reduce_motion or screen.access.visible
        or screen.panel != "" or not wire_live(book.wires) then return -1 end if
    return book.lens.redraw_at
end fn

fn optional_field(output: i64, field: text) -> i32
    let n = dp_output_field(output, field).unwrap_or(0)
    if n <= 0 or n > 2147483647 then return 0 end if
    return n as i32
end fn

fn discover_canvas(output: i64, c: Canvas)
    c.field = optional_field(output, "canvas_field")
    c.still = optional_field(output, "canvas_field_still")
    c.image = optional_field(output, "canvas_image")
    c.movie = optional_field(output, "canvas_movie")
    c.paused = optional_field(output, "canvas_movie_still")
end fn

fn run_screen(session: i64, output: i64, once: bool, profile: Profile, link: MonitorLink) -> text
    let screen = profile.screen
    let v = Viewport {
        width: 0, height: 0, utc_day: 0, utc_seconds: 0,
        pointer_x: -1, pointer_y: -1, dark: screen.dark
    }
    let mut issue = measure(output, v)
    if issue != "" then return issue end if
    let mut applied = not screen.dark
    let mut suspended = false
    let mut dirty = true
    let mut previous: i64 = -1
    let mut pending: i32 = 0
    let mut drawing = false
    let mut held = released_keys()
    let mut started: i64 = 0
    let mut painted: i64 = -1
    let mut loading = false
    let mut tip_draw: i64 = -1
    discover_canvas(output, screen.canvas)
    while not screen.quit
        let ms = now()
        let second = ms / 1000
        let book = current_book(screen)
        let deadline = wire_deadline(screen, book)
        let due = deadline >= 0 and ms >= deadline
        let mut rate = canvas_rate(screen.canvas, screen.reduce_motion)
        if loading then rate = 50 end if
        let moving = rate > 0 and (ms < painted or ms >= painted + rate)
        let revealing = tip_draw >= 0 and ms >= tip_draw
        if not suspended and pending == 0 and (dirty or drawing or second != previous or due or moving or revealing) then
            poll_monitor(link, wanted(screen), ms)
            screen.feed = link.feed
            sync_readings(screen, ms)
            drawing = drawer_tick(screen, ms - started)
            if screen.dark != applied then
                issue = set_theme(output, screen.dark)
                if issue != "" then return issue end if
                applied = screen.dark
            end if
            v.dark = screen.dark
            v.utc_day = (second / 86400) as i32
            v.utc_seconds = (second % 86400) as i32
            let (scene, words) = screen_scene(screen, v)
            if primitive_count(scene) == 0 then return "The desktop scene was empty" end if
            issue = present_desktop(output, scene, words)
            if issue != "" then return issue end if
            painted = ms
            tip_draw = tip_deadline(screen.tip, ms, screen.reduce_motion)
            loading = false
            dirty = false
            let submitted = canvas_handle(screen.canvas, screen.canvas.mode, screen.reduce_motion)
            if submitted > 0 and submitted != screen.canvas.failed then
                # Drop a rejected handle from future frames. Repaint the
                # dock immediately and wait for explicit reselection to retry.
                if optional_field(output, "canvas_error") == submitted then
                    screen.canvas.failed = submitted
                    dirty = true
                else if screen.canvas.mode == movie_canvas then
                    loading = optional_field(output, "canvas_pending") != 0
                end if
            end if
            if once then
                println("Oculus presented " + Convert.i32_to_text(primitive_count(scene)) + " primitives")
                return ""
            end if
            previous = second
        end if

        # Drain short input bursts without losing presses or starving paint.
        # The renderer schedules one short pulse per delivery. A newly
        # painted reading may have set the first deadline during this frame.
        let after = now()
        let mut delay: i64 = (second + 1) * 1000 - after
        let next = wire_deadline(screen, book)
        if next >= 0 and next - after < delay then delay = next - after end if
        if rate > 0 and painted + rate - after < delay then delay = painted + rate - after end if
        if loading and delay > 50 then delay = 50 end if
        if tip_draw >= 0 and tip_draw - after < delay then delay = tip_draw - after end if
        if drawing and delay > 16 then delay = 16 end if
        if delay < 0 or delay > 1000 then delay = 0 end if
        if suspended then delay = 60000 end if
        if pending > 0 or (dirty and not suspended) then delay = 0 end if
        let waited = dp_wait(session, delay)
        if waited.is_error() then return waited.unwrap_error() end if
        let handle = waited.unwrap()
        if handle == 0 then
            pending = 0
        else
            pending = (pending + 1) % 32
            let event = screen_event { kind: 0, pointer: desk_none, x: 0, y: 0, key: 0, shifted: false }
            issue = read_input(handle, event, suspended)
            let released = dp_release_event(handle)
            if issue != "" then return issue end if
            if released.is_error() then return released.unwrap_error() end if
            if event.kind == ND_CLOSE_REQUESTED then return save_profile(profile) end if
            let before = screen.panel
            if event.kind == ND_SESSION_SUSPENDED then
                suspended = true
                held = released_keys()
                screen_cancel(screen)
                unbind_monitor(link)
                screen.feed = link.feed
                sync_readings(screen, ms)
                v.pointer_x = -1
                v.pointer_y = -1
            else if event.kind == ND_SESSION_RESUMED or (not suspended and event.kind == ND_OUTPUT_CHANGED) then
                suspended = false
                issue = measure(output, v)
                if issue != "" then return issue end if
                resize_screen(screen, v.width, v.height)
                dirty = true
            else if event.pointer != desk_none then
                v.pointer_x = event.x
                v.pointer_y = event.y
                screen.ms = now()
                screen_pointer(screen, event.pointer, event.x, event.y)
                dirty = true
            else if event.key != 0 and fresh_key(held, event, screen.access.visible or screen.panel == "review") then
                screen_key(screen, event.key, event.shifted)
                dirty = true
            end if
            if event.kind == ND_KEY_PRESSED or event.pointer == desk_release or event.pointer == desk_press then
                # Release immediately on revocation or removal of the last
                # source, even if the next display frame is delayed.
                if link.token != 0 and not wanted(screen) then
                    unbind_monitor(link)
                    screen.feed = link.feed
                    sync_readings(screen, ms)
                end if
                issue = save_profile(profile)
                if issue != "" then return issue end if
            end if
            if before != "drawer" and screen.panel == "drawer" then started = now() end if
        end if
    end while
    return ""
end fn

fn main() -> i32
    if arg_count() < 1 or arg_count() > 4 then return 2 end if
    let mut once = false
    let mut wiring = false
    let mut preview = false
    let mut directory = ""
    let mut i: i64 = 1
    while i < arg_count()
        let flag = arg(i)
        if flag == "--once" and not once and directory == "" then once = true
        else if flag == "--state" and not once and directory == "" and i + 1 < arg_count() then
            i = i + 1
            directory = arg(i)
            if directory == "" then return 2 end if
        else if flag == "--wiring" and not wiring and not preview then wiring = true
        else if flag == "--canvas" and not wiring and not preview then preview = true
        else return 2 end if
        i = i + 1
    end while
    let opened = dp_open_session(arg(0))
    if opened.is_error() then
        println(opened.unwrap_error())
        return 1
    end if
    let session = opened.unwrap()
    let mut issue = ""
    match dp_output_at(session, 0)
        Result.Error(why) -> issue = why
        Result.Ok(output) ->
            let loaded = open_profile(directory)
            issue = loaded.issue
            if issue == "" then
                let screen = loaded.profile.screen
                discover_packages(screen)
                if preview then screen_key(screen, 99, false) end if
                if wiring then
                    usage_preset(screen)
                    issue = save_profile(loaded.profile)
                end if
                let link = monitor_link(get_environment_variable("LAMBDA_MONITOR_REQUEST").unwrap_or(""),
                    get_environment_variable("LAMBDA_MONITOR_OUTPUT").unwrap_or(""))
                if issue == "" then issue = run_screen(session, output, once, loaded.profile, link) end if
                unbind_monitor(link)
                let release = close_profile(loaded.profile)
                if issue == "" then issue = release end if
            end if
    end match
    let closed = dp_close_session(session)
    if issue != "" then println(issue) end if
    if closed.is_error() then println(closed.unwrap_error()) end if
    if issue != "" or closed.is_error() then return 1 end if
    return 0
end fn
