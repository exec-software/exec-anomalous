# Linux host adapter. Only this module handles the display session or clock.
module oculus.lambda.screen_linux

import nil.std.core
import nil.std.system
import nil.std.datetime
import lambda.surface.scene
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.linux.display
import oculus.lambda.uniscreen
import oculus.lambda.profile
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
    if event.kind == ND_KEY_PRESSED then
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

fn run_screen(session: i64, output: i64, once: bool, profile: Profile) -> text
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
    let mut started: i64 = 0
    while not screen.quit
        let ms = now()
        let second = ms / 1000
        if not suspended and pending == 0 and (dirty or drawing or second != previous) then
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
            issue = present(output, scene, words)
            if issue != "" then return issue end if
            if once then
                println("Oculus presented " + Convert.i32_to_text(primitive_count(scene)) + " primitives")
                return ""
            end if
            previous = second
            dirty = false
        end if

        # Drain short input bursts without losing presses or starving paint.
        let mut delay: i64 = 1000 - ms % 1000
        if drawing then delay = 16 end if
        if suspended then delay = 60000 end if
        if pending > 0 then delay = 0 end if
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
                screen_cancel(screen)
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
                screen_pointer(screen, event.pointer, event.x, event.y)
                dirty = true
            else if event.key != 0 then
                screen_key(screen, event.key, event.shifted)
                dirty = true
            end if
            if event.key != 0 or event.pointer == desk_release or event.pointer == desk_press then
                issue = save_profile(profile)
                if issue != "" then return issue end if
            end if
            if before != "drawer" and screen.panel == "drawer" then started = now() end if
        end if
    end while
    return ""
end fn

fn main() -> i32
    if arg_count() < 1 or arg_count() > 3 then return 2 end if
    let once = arg_count() == 2
    if once and arg(1) != "--once" then return 2 end if
    let mut directory = ""
    if arg_count() == 3 then
        if arg(1) != "--state" or arg(2) == "" then return 2 end if
        directory = arg(2)
    end if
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
                issue = run_screen(session, output, once, loaded.profile)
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
