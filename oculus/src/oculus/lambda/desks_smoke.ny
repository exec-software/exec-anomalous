module oculus.lambda.desks_smoke

import nil.std.core
import nil.std.text
import nil.std.collections
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.surface.scene
import oculus.lambda.scene_cells
import oculus.lambda.uniscreen
import oculus.lambda.inspection
import oculus.lambda.unibar
import oculus.lambda.stage
import oculus.lambda.history
import lambda.lattice.document

fn expect(label: text, ok: bool) -> i32
    if ok then return 0 end if
    println("FAILED " + label)
    return 1
end fn

# The host receives pointer positions in thousandths and printable ASCII keys.
fn click(s: Uniscreen, x: i32, y: i32)
    screen_pointer(s, desk_press, x, y)
    screen_pointer(s, desk_release, x, y)
end fn

fn key_rect(s: Uniscreen, id: text) -> Control
    for c in controls(s)
        if c.id == id then return c end if
    end for
    panic("Missing key " + id)
    return button("", "", 0, 0, 0, false)
end fn

fn hit(s: Uniscreen, command: i32, id: text)
    let c = key_rect(s, id)
    screen_pointer(s, command, c.x + c.w / 2, c.y + c.h / 2)
end fn

fn press(s: Uniscreen, id: text)
    hit(s, desk_press, id)
    hit(s, desk_release, id)
end fn

fn type_keys(s: Uniscreen, keys: text)
    let mut i: i64 = 0
    while i < keys.len()
        screen_key(s, byte_at(keys, i), false)
        i = i + 1
    end while
end fn

# Count visible labels. The standalone Core bar is covered by the full
# Uniscreen's field before its own tab labels are painted.
fn labels(s: Uniscreen, title: text) -> i32
    let (scene, words) = screen_scene(s, Viewport {
        width: 1280, height: 800, utc_day: 0, utc_seconds: 0,
        pointer_x: -1, pointer_y: -1, dark: s.dark
    })
    let mut count: i32 = 0
    let mut covered: i32 = 0
    let mut i: i32 = 0
    while i < primitive_count(scene)
        if scene_cell(scene.kind, i) == draw_fill and scene_cell(scene.role, i) == role_field
            and scene_cell(scene.x, i) == 0 and scene_cell(scene.y, i) == 0
            and scene_cell(scene.w, i) == 1000 and scene_cell(scene.h, i) == desk_dock_height + 2 then
            count = count - covered
            covered = 0
        else if scene_cell(scene.kind, i) == draw_text then
            let word = scene_cell(scene.text, i)
            if vec_get(words, word).unwrap() == title then
                count = count + 1
                if scene_cell(scene.y, i) < desk_dock_height + 2 then covered = covered + 1 end if
            end if
        end if
        i = i + 1
    end while
    return count
end fn

fn card_title(book: Workbench, index: i32) -> text
    let word = vec_get(book.desk.page.card_title, index).unwrap_or(-1)
    if word < 0 then return "" end if
    return vec_get(book.names, word).unwrap_or("")
end fn

# A successful placement records two decisions, one for the molecule and
# one for its atom. All edits in these scenarios are placements.
fn placements(book: Workbench, count: i32) -> bool
    return vec_length(book.desk.page.card_cell) == count and book.desk.page.revision == count * 2
        and vec_length(book.desk.policy.seen_link) == count * 2
end fn

fn check_tabs() -> i32
    let s = new_screen()
    let mut errors = expect("two preset desks", s.books.len() == 2 and s.strip.tabs.len() == 2
        and s.strip.active == "time")
    if errors != 0 then return errors end if
    let time = s.books[1]
    let work = s.books[0]
    errors = errors + expect("independent presets at the same revision",
        placements(time, 2) and placements(work, 2)
        and card_title(time, 0) == "Clock" and card_title(time, 1) == "Calendar"
        and card_title(work, 0) == "Geometry" and card_title(work, 1) == "Session"
        and key_rect(s, "context").title == "+ Clock" and labels(s, "+ Clock") == 0)

    hit(s, desk_press, "tab.workspace")
    errors = errors + expect("press alone keeps Time active", s.strip.active == "time")
    hit(s, desk_release, "tab.time")
    errors = errors + expect("release on a different tab cancels", s.strip.active == "time")
    press(s, "tab.workspace")
    errors = errors + expect("matching release selects Workspace",
        s.strip.active == "workspace" and key_rect(s, "context").title == "+ Geometry" and labels(s, "+ Geometry") == 0)

    let generation = s.strip.generation
    hit(s, desk_press, "context")
    let held = s.armed
    errors = errors + expect("the contextual action waits for release",
        s.armed.action != "" and placements(work, 2))
    switch_to(s, "time")
    switch_to(s, "workspace")
    errors = errors + expect("switching clears the press", s.armed.action == "")
    # Replay the captured press independently of the normal cancellation.
    # Only the strip generation distinguishes it from a fresh Workspace press.
    s.armed = held
    hit(s, desk_release, "context")
    errors = errors + expect("a round trip invalidates a held action even at the same revision",
        s.strip.active == "workspace" and s.strip.generation > generation
        and placements(work, 2) and placements(time, 2))
    press(s, "context")
    errors = errors + expect("only Workspace receives Geometry",
        placements(work, 3) and card_title(work, 2) == "Geometry" and placements(time, 2))
    press(s, "tab.time")
    press(s, "context")
    errors = errors + expect("Time adds a Clock and preserves Workspace",
        s.strip.active == "time" and placements(time, 3) and card_title(time, 2) == "Clock"
        and placements(work, 3) and card_title(work, 2) == "Geometry")
    return errors
end fn

fn check_reactor() -> i32
    let s = new_screen()
    let time = current_book(s)
    type_keys(s, "r")
    screen_pointer(s, desk_press, 350, 375)
    screen_pointer(s, desk_move, 600, 680)
    let mut errors = expect("Reactor previews a package without placing it",
        time.ui.menu.visible and time.ui.dragging and placements(time, 2))
    switch_to(s, "workspace")
    screen_pointer(s, desk_release, 600, 680)
    errors = errors + expect("switching desks cancels a pending package drop",
        not time.ui.dragging and not time.ui.menu.visible and time.ui.pressed == -1
        and placements(time, 2) and placements(current_book(s), 2))

    type_keys(s, "n")
    errors = errors + expect("a personal desk starts empty",
        s.books.len() == 3 and s.strip.tabs.len() == 3 and placements(current_book(s), 0))
    if errors != 0 then return errors end if
    let personal = current_book(s)
    let id = s.strip.active
    errors = errors + expect("personal desk offers its own action",
        s.strip.tabs[2].personal and s.strip.tabs[2].id == id
        and key_rect(s, "context").title == "+ Atom" and labels(s, "+ Atom") == 0)
    type_keys(s, "e")
    errors = errors + expect("rename opens an empty entry", s.panel == "rename" and s.entry == "")
    type_keys(s, "study")
    screen_key(s, 13, false)
    errors = errors + expect("Enter updates the tab title without replacing the desk",
        s.panel == "" and s.strip.active == id and s.strip.tabs[2].title == "study"
        and labels(s, "study") == 1)
    screen_key(s, 9, false)
    errors = errors + expect("Tab wraps to the first desk", s.strip.active == "workspace")
    screen_key(s, 9, true)
    errors = errors + expect("Shift Tab returns to the renamed desk", s.strip.active == id)
    press(s, "reactor")
    click(s, 350, 375)
    errors = errors + expect("opening Time lists its pieces without editing",
        s.strip.active == id and personal.ui.menu.visible and placements(personal, 0)
        and labels(s, "Clock") > 0 and labels(s, "Calendar") > 0)
    click(s, 350, 495)
    errors = errors + expect("choosing Calendar places exactly one piece",
        not personal.ui.menu.visible and placements(personal, 1) and card_title(personal, 0) == "Calendar")
    type_keys(s, "r")
    screen_pointer(s, desk_press, 350, 495)
    screen_pointer(s, desk_move, 550, 700)
    screen_pointer(s, desk_release, 550, 700)
    errors = errors + expect("dropping Workspace adds the pair to the same personal desk",
        placements(personal, 3) and card_title(personal, 1) == "Geometry"
        and card_title(personal, 2) == "Session" and placements(time, 2) and placements(s.books[0], 2))
    return errors
end fn

fn check_inlays() -> i32
    let s = new_screen()
    let book = current_book(s)
    let selected = book.desk.selected
    press(s, "activity")
    let mut errors = expect("Activity opens over the active desk",
        s.panel == "activity" and labels(s, "4 permitted of 4 recorded decisions") == 1)
    # Both the panel interior and the dismissal click cover a live Clock.
    screen_pointer(s, desk_press, 300, 410)
    screen_pointer(s, desk_move, 380, 520)
    screen_pointer(s, desk_release, 380, 520)
    errors = errors + expect("inlay content blocks the underlying drag",
        s.panel == "activity" and book.desk.drag == 0 and book.desk.selected == selected)
    click(s, 170, 350)
    errors = errors + expect("outside click dismisses without selecting a card",
        s.panel == "" and book.desk.selected == selected and placements(book, 2))
    press(s, "terminal")
    type_keys(s, "cards")
    errors = errors + expect("Terminal owns its input", s.panel == "terminal" and s.entry == "cards")
    screen_key(s, 13, false)
    errors = errors + expect("Terminal reports the live card count",
        s.reply == "2 cards" and labels(s, s.reply) == 1 and placements(book, 2))
    screen_key(s, 27, false)
    errors = errors + expect("Escape dismisses Terminal", s.panel == "" and not s.quit)
    hit(s, desk_press, "context")
    screen_cancel(s)
    hit(s, desk_release, "context")
    errors = errors + expect("host cancellation disarms the press", s.armed.action == "" and placements(book, 2))
    return errors
end fn

fn check_drawer() -> i32
    let s = new_screen()
    let mut errors = expect("one lower right drawer", s.drawer.edge == "right"
        and s.drawer.anchor == 750 and key_rect(s, "drawer").style == "handle")
    click(s, 991, 750)
    errors = errors + expect("edge drawer opens", s.panel == "drawer" and labels(s, "Browse Reactor") == 1)
    type_keys(s, "d")
    errors = errors + expect("drawer shortcut toggles closed", s.panel == "")
    press(s, "settings")
    press(s, "category.drawer")
    press(s, "minus")
    errors = errors + expect("Settings moves the anchor to the midpoint",
        s.panel == "settings" and s.drawer.anchor == 500)
    screen_key(s, 27, false)
    click(s, 991, 500)
    errors = errors + expect("the midpoint is still on the edge", s.panel == "drawer")
    screen_cancel(s)
    press(s, "settings")
    press(s, "category.drawer")
    press(s, "minus")
    press(s, "left")
    screen_key(s, 27, false)
    errors = errors + expect("upper left folds into a single UNIBAR control",
        s.drawer.edge == "left" and s.drawer.anchor == 250 and key_rect(s, "drawer").y == 0)
    click(s, 30, 250)
    errors = errors + expect("no duplicate drawer on the left edge", s.panel == "")
    press(s, "drawer")
    errors = errors + expect("the folded drawer opens in the UNIBAR", s.panel == "drawer")
    screen_cancel(s)
    press(s, "settings")
    press(s, "category.drawer")
    press(s, "plus")
    press(s, "bottom")
    screen_key(s, 27, false)
    click(s, 500, 980)
    errors = errors + expect("bottom follows its horizontal anchor",
        s.drawer.edge == "bottom" and s.drawer.anchor == 500 and s.panel == "drawer")
    screen_cancel(s)
    press(s, "settings")
    press(s, "category.drawer")
    press(s, "top")
    errors = errors + expect("top edge folds even at the midpoint",
        s.drawer.edge == "top" and labels(s, "In the UNIBAR menu") == 1 and key_rect(s, "drawer").y == 0)
    screen_cancel(s)
    type_keys(s, "d")
    errors = errors + expect("drawer shortcut opens from the desk", s.panel == "drawer")
    return errors
end fn

fn check_personal_profiles() -> i32
    let s = new_screen()
    type_keys(s, "r")
    click(s, 350, 495)
    let mut errors = expect("Workspace offers a personal profile inside the Reactor",
        labels(s, "PERSONAL PROFILES") == 1 and labels(s, "+ New profile") == 1)
    click(s, 860, 345)
    errors = errors + expect("a new profile belongs to the browsed package, even from Time",
        s.panel == "rename" and s.strip.tabs.len() == 3 and s.strip.tabs[2].package_id == "lambda.workspace"
        and s.strip.tabs[2].personal and placements(current_book(s), 0))
    if errors != 0 then return errors end if
    let saved = s.strip.active
    type_keys(s, "3D image generation: Genhenna")
    screen_key(s, 13, false)
    errors = errors + expect("a long name is retained independently of its visible tab caption",
        s.strip.tabs[2].title == "3D image generation: Genhenna")
    type_keys(s, "r")
    click(s, 350, 375)
    click(s, 350, 495)
    let personal = current_book(s)
    errors = errors + expect("the Workspace profile accepts Calendar from Time",
        placements(personal, 1) and card_title(personal, 0) == "Calendar")
    switch_to(s, "time")
    type_keys(s, "r")
    click(s, 350, 375)
    errors = errors + expect("Time does not list the Workspace profile",
        labels(s, "3D image generation: Genhenna") == 1)
    screen_key(s, 27, false)
    click(s, 350, 495)
    errors = errors + expect("the owner also lists the full name in its Reactor section",
        labels(s, "3D image generation: Genhenna") == 2)
    click(s, 850, 345)
    errors = errors + expect("selecting the profile restores the same live desk and closes Reactor",
        s.strip.active == saved and placements(current_book(s), 1) and not current_book(s).ui.menu.visible
        and s.books.len() == 3)
    return errors
end fn

fn check_motion() -> i32
    let s = new_screen()
    type_keys(s, "d")
    let mut errors = expect("edge drawer slides from its edge to its settled bounds",
        drawer_tick(s, 0) and s.reveal == 0 and drawer_tick(s, 90) and s.reveal == 750
        and not drawer_tick(s, 180) and s.reveal == 1000)
    screen_cancel(s)
    press(s, "settings")
    press(s, "motion")
    screen_key(s, 27, false)
    type_keys(s, "d")
    errors = errors + expect("reduced motion puts the controls at their usable positions immediately",
        s.reduce_motion and not drawer_tick(s, 0) and s.reveal == 1000)
    screen_cancel(s)
    press(s, "settings")
    press(s, "motion")
    press(s, "category.drawer")
    press(s, "top")
    screen_key(s, 27, false)
    type_keys(s, "d")
    errors = errors + expect("UNIBAR menu does not animate from the old edge",
        not s.reduce_motion and s.drawer.edge == "top" and not drawer_tick(s, 0) and s.reveal == 1000)
    return errors
end fn

fn check_relayout() -> i32
    let s = new_screen()
    let book = current_book(s)
    type_keys(s, "kreactor")
    screen_key(s, 13, false)
    let mut errors = expect("The palette opens the matching Reactor action", book.ui.menu.visible)
    screen_pointer(s, desk_press, 350, 375)
    screen_pointer(s, desk_move, 500, 610)
    resize_screen(s, 900, 700)
    screen_pointer(s, desk_release, 540, 700)
    errors = errors + expect("resizing cancels the package drop and keeps the menu",
        placements(book, 2) and book.ui.menu.visible and not book.ui.dragging and book.ui.pressed == none_index)
    screen_key(s, 27, false)
    screen_pointer(s, desk_press, 290, 430)
    screen_pointer(s, desk_move, 350, 500)
    errors = errors + expect("drag before output change", book.desk.drag == drag_move)
    resize_screen(s, 1280, 800)
    screen_pointer(s, desk_release, 400, 520)
    errors = errors + expect("resizing cancels the card drag", book.desk.drag == 0 and placements(book, 2))
    press(s, "arrangements")
    type_keys(s, "n")
    errors = errors + expect("Arrangements routes New", s.books.len() == 3 and s.panel == "")
    press(s, "arrangements")
    type_keys(s, "e")
    errors = errors + expect("Arrangements routes Rename", s.panel == "rename")
    screen_key(s, 27, false)
    press(s, "wiring")
    screen_key(s, 13, false)
    errors = errors + expect("Enter in Wiring cannot place samples", placements(current_book(s), 0))
    return errors
end fn

fn check_unibar() -> i32
    let s = new_screen()
    let book = current_book(s)
    let mut errors = expect("Home and undo start quiet",
        not key_rect(s, "home").enabled and not key_rect(s, "undo").enabled)
    press(s, "across")
    errors = errors + expect("split uses the existing desk",
        on_stage(book.stage) and book.stage.mode == "across" and placements(book, 2))
    press(s, "home")
    errors = errors + expect("Home sets the stage aside and lights the return key",
        book.stage.held and key_rect(s, "home").selected and not on_stage(book.stage))
    press(s, "home")
    press(s, "down")
    errors = errors + expect("change direction without editing", on_stage(book.stage)
        and book.stage.mode == "down" and not can_replay(book.history, true))
    press(s, "collapse")
    press(s, "snap")
    press(s, "context")
    errors = errors + expect("context edits enter history", book.stage.mode == "" and book.snap
        and placements(book, 3) and key_rect(s, "undo").enabled)
    press(s, "undo")
    errors = errors + expect("undo preserves the current ledger", card_count(book.desk.page) == 2
        and book.desk.page.revision == 7 and vec_length(book.desk.policy.seen_link) == 7
        and key_rect(s, "redo").enabled)
    press(s, "tab.workspace")
    errors = errors + expect("independent history and snap per desk",
        not key_rect(s, "redo").enabled and not key_rect(s, "snap").selected)
    press(s, "tab.time")
    press(s, "redo")
    errors = errors + expect("redo restores the edit with a fresh revision", card_count(book.desk.page) == 3
        and book.desk.page.revision == 8 and card_title(book, 2) == "Clock")
    press(s, "wiring")
    click(s, 300, 400)
    errors = errors + expect("wiring inspects live atoms and cannot move cards",
        labels(s, "lambda.clock") == 2 and labels(s, "lambda.calendar") == 1
        and book.desk.drag == 0 and book.desk.page.revision == 8)
    press(s, "desktop")
    press(s, "arrangements")
    errors = errors + expect("switcher exposes names", s.panel == "arrangements" and labels(s, "Workspace") == 2)
    click(s, 410, 365)
    errors = errors + expect("switcher selects a desk", s.strip.active == "workspace" and s.panel == "")
    press(s, "commands")
    hit(s, desk_press, "across")
    hit(s, desk_release, "run.across")
    errors = errors + expect("a menu twin cannot release a bar press", s.panel == "commands")
    press(s, "run.across")
    errors = errors + expect("Commands uses the same split action", current_book(s).stage.mode == "across" and s.panel == "")
    screen_cancel(s)
    type_keys(s, "nn")
    type_keys(s, "s")
    press(s, "category.drawer")
    screen_key(s, 1001, false)
    screen_key(s, 1001, false)
    screen_key(s, 27, false)
    errors = errors + expect("resize the full desk strip and folded drawer",
        s.strip.tabs.len() == 4 and key_rect(s, "drawer").y == 0)
    hit(s, desk_press, "settings")
    for width in [320, 480, 630, 810, 1040, 1280, 1920]
        let (scene, words) = screen_scene(s, Viewport { width: width, height: 800, pointer_x: -1,
            pointer_y: -1, utc_day: 0, utc_seconds: 0, dark: false })
        let mut right: i32 = 0
        for c in controls(s)
            if c.y == 0 then
                errors = errors + expect("one ordered row at " + Convert.i32_to_text(width),
                    c.x >= right and c.w > 0 and c.x + c.w <= 1000 and c.h == band(800))
                right = c.x + c.w
            end if
        end for
        errors = errors + expect("resize disarms the old press", s.armed.action == ""
            and primitive_count(scene) > 30 and vec_length(words) > 0)
    end for
    hit(s, desk_release, "settings")
    errors = errors + expect("no stale resize release", s.panel == "")
    resize_screen(s, 1920, 1080)
    errors = errors + expect("scaled layer names fit the bar", key_rect(s, "desktop").w * s.width / 1000 >= 90
        and key_rect(s, "wiring").w * s.width / 1000 >= 82)
    return errors
end fn

fn exec_anomalous_oculus_test_resize() -> i32
    let s = new_screen()
    let book = current_book(s)
    let page = book.desk.page
    let at = desktop_rect(book.desk, desktop_layout(book.desk), 1)
    let x = at.x + at.width - 8
    let y = at.y + at.height - 8
    press(s, "snap")
    screen_pointer(s, desk_press, x, y)
    screen_pointer(s, desk_move, 0, 0)
    let mut errors = expect("resize keeps the opposite corner and minimum size",
        book.desk.drag == drag_resize and book.desk.preview.x == at.x and book.desk.preview.y == at.y
        and book.desk.preview.width == desk_min_width and book.desk.preview.height == desk_min_height)
    screen_pointer(s, desk_move, 1000, 1000)
    screen_key(s, 1001, true)
    errors = errors + expect("resize preview clips to the field and owns input",
        book.desk.drag == drag_resize and book.desk.preview.width == 1000 - at.x
        and book.desk.preview.height == 1000 - at.y and placements(book, 2))
    screen_key(s, 27, false)
    screen_pointer(s, desk_release, 1000, 1000)
    errors = errors + expect("Escape cancels a resize without history",
        book.desk.drag == 0 and placements(book, 2) and not can_replay(book.history, true))
    screen_pointer(s, desk_press, x, y)
    screen_pointer(s, desk_move, x - 35, y - 45)
    resize_screen(s, 1024, 768)
    screen_pointer(s, desk_release, x - 35, y - 45)
    screen_pointer(s, desk_press, x, y)
    switch_to(s, "workspace")
    screen_pointer(s, desk_release, x - 25, y - 35)
    switch_to(s, "time")
    errors = errors + expect("output and tab switches cancel a captured corner",
        placements(book, 2) and placements(s.books[0], 2) and book.desk.drag == 0)
    press(s, "across")
    click(s, x, y)
    screen_key(s, 1002, true)
    errors = errors + expect("split view owns its bounds", on_stage(book.stage) and placements(book, 2))
    press(s, "home")
    screen_pointer(s, desk_press, x, y)
    screen_pointer(s, desk_move, x - 64, y - 52)
    errors = errors + expect("Home permits a live resize without committing",
        book.stage.held and book.desk.drag == drag_resize and placements(book, 2)
        and book.desk.preview.width == at.width - 64 and book.desk.preview.height == at.height - 52)
    screen_pointer(s, desk_release, x - 46, y - 29)
    let changed = desktop_rect(book.desk, desktop_layout(book.desk), 1)
    errors = errors + expect("release uses the final size under Snap and records one edit",
        book.snap and book.desk.drag == 0 and changed.x == at.x and changed.y == at.y
        and changed.width == at.width - 46 and changed.height == at.height - 29
        and book.desk.page.revision == page.revision + 1 and vec_length(book.desk.policy.seen_link) == 5
        and book.history.past.len() == 1)
    screen_key(s, 1002, true)
    screen_key(s, 1003, true)
    errors = errors + expect("Shift+Arrow changes one axis at a time",
        value_at(book.desk.page.card_width, 1) == changed.width + 10
        and value_at(book.desk.page.card_height, 1) == changed.height - 10)
    press(s, "wiring")
    screen_key(s, 1001, true)
    press(s, "desktop")
    press(s, "settings")
    screen_key(s, 1004, true)
    screen_key(s, 27, false)
    errors = errors + expect("Wiring and Settings cannot resize the underlying desk",
        book.history.past.len() == 3 and book.desk.page.revision == page.revision + 3)
    press(s, "undo")
    press(s, "undo")
    press(s, "undo")
    errors = errors + expect("undo restores the original free card",
        not can_replay(book.history, true) and value_at(book.desk.page.card_width, 1) == at.width
        and value_at(book.desk.page.card_height, 1) == at.height)
    press(s, "redo")
    errors = errors + expect("redo restores both dimensions without changing the other desk",
        value_at(book.desk.page.card_width, 1) == changed.width
        and value_at(book.desk.page.card_height, 1) == changed.height and placements(s.books[0], 2))
    return errors
end fn

fn main() -> i32
    let errors = check_tabs() + check_reactor() + check_inlays() + check_drawer() + check_personal_profiles() + check_motion() + check_unibar() + check_relayout()
    if errors + exec_anomalous_oculus_test_resize() != 0 then return 1 end if
    println("oculus desks smoke passed")
    return 0
end fn
