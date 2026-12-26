module oculus.lambda.profile_smoke

import nil.std.core
import nil.std.io
import nil.std.system
import lambda.lattice.document
import lambda.surface.desktop
import oculus.lambda.uniscreen
import oculus.lambda.profile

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

fn click_setting(s: Uniscreen, x: i32, y: i32)
    screen_pointer(s, desk_press, x, y)
    screen_pointer(s, desk_release, x, y)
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
    click_setting(s, 300, 400)
    saved(p, 4)
    screen_key(s, 1001, false)
    saved(p, 5)
    click_setting(s, 550, 610)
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
    else if action == "ephemeral" then
        screen_key(p.screen, 116, false)
        saved(p, 0)
    else if action == "drag" then drag_preview(p)
    else if action == "edit" then edit(p)
    else if action == "verify" then verify(p)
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
    require_profile(save_profile(p) != "", "Closed profile accepted a write")
    return 0
end fn
