# Linux host only. The caller supplies a dedicated leaf below a trusted,
# stable parent. Cooperating writers hold Dimension's lock for the session.
module oculus.lambda.profile

import nil.std.core
import nil.std.io
import anomalous.desk
import anomalous.settings
import vessels.cleanup_host
import oculus.lambda.uniscreen
import oculus.lambda.layout_record

# Copy scalars. Ny records themselves can still change during a drag.
struct SavedView
    generation: i64
    revisions: array<i32>
    links: array<i64>
    edge: text
    anchor: i64
    dark: bool
    reduce_motion: bool
    canvas_mode: i32
    bindings: array<desk_binding>
end struct

pub struct Profile
    screen: Uniscreen
    session: settings_session
    version: i64
    digest: text
    saved: SavedView
    failure: text
    closed: bool
end struct

fn remember(s: Uniscreen) -> SavedView
    let revisions: array<i32> = []
    let links: array<i64> = []
    for book in s.books
        revisions.push(book.desk.page.revision)
        links.push(book.link_revision)
    end for
    let bindings: array<desk_binding> = []
    for row in s.bindings
        bindings.push(desk_binding { id: row.id, key: row.key, mods: row.mods })
    end for
    return SavedView { generation: s.strip.generation, revisions: revisions, links: links,
        edge: s.drawer.edge, anchor: s.drawer.anchor, dark: s.dark, reduce_motion: s.reduce_motion,
        canvas_mode: s.canvas.mode, bindings: bindings }
end fn

fn unchanged(s: Uniscreen, saved: SavedView) -> bool
    if s.strip.generation != saved.generation or s.books.len() != saved.revisions.len()
        or s.drawer.edge != saved.edge or s.drawer.anchor != saved.anchor
        or s.dark != saved.dark or s.reduce_motion != saved.reduce_motion
        or s.canvas.mode != saved.canvas_mode or s.bindings.len() != saved.bindings.len() then return false end if
    let mut i: i64 = 0
    while i < s.bindings.len()
        let row = s.bindings[i]
        let old = saved.bindings[i]
        if row.id != old.id or row.key != old.key or row.mods != old.mods then return false end if
        i = i + 1
    end while
    i = 0
    while i < s.books.len()
        if s.books[i].desk.page.revision != saved.revisions[i] or s.books[i].link_revision != saved.links[i] then return false end if
        i = i + 1
    end while
    return true
end fn

fn slot_path(directory: text, version: i64) -> text
    if version mod 2 == 1 then return directory + "/layout-1" end if
    return directory + "/layout-0"
end fn

# Only the committed version selects a slot. An interrupted save can leave
# newer, unrelated bytes in the other slot. Never guess from its contents.
fn committed(directory: text, pointer: setting_result) -> Result<array<u8>, text>
    if pointer.status != "ok" or pointer.version < 1 or pointer.setting.kind != "text"
        or pointer.setting.content.len() != 64 then return Result.Error("Invalid layout setting") end if
    let file = slot_path(directory, pointer.version)
    if not is_private_regular_file(file).unwrap_or(false) then return Result.Error("Invalid layout file") end if
    let data = read_regular_bytes(file, layout_limit)
    if data.is_error() then return Result.Error("Could not read layout") end if
    if sha256_hex(data.unwrap()).unwrap_or("") != pointer.setting.content then
        return Result.Error("Layout digest mismatch")
    end if
    return data
end fn

# Verify the retained Dimension snapshot before touching even the spare file.
# write_setting performs its own check again at publication.
fn still_current(p: Profile) -> bool
    let store = p.session.owner
    let file = store.directory + "/settings.bin"
    if not is_private_directory(store.directory).unwrap_or(false)
        or not is_private_regular_file(store.directory + "/settings.lock").unwrap_or(false)
        or not is_private_regular_file(file).unwrap_or(false) then return false end if
    let snapshot = read_regular_bytes(file, 262144)
    if snapshot.is_error() or sha256_hex(snapshot.unwrap()).unwrap_or("") != store.digest then return false end if
    let pointer = read_setting(p.session, "layout")
    if p.version == 0 then return pointer.status == "missing" end if
    return pointer.version == p.version and pointer.setting.content == p.digest
        and committed(store.directory, pointer).is_ok()
end fn

fn publish(p: Profile) -> text
    if p.version == 9223372036854775807 then return "Layout version exhausted" end if
    let encoded = encode_layout(p.screen)
    if encoded.is_error() then return encoded.unwrap_error() end if
    let data = encoded.unwrap()
    if data.len() > layout_limit then return "Layout exceeds size limit" end if
    let digest = sha256_hex(data)
    if digest.is_error() then return "Could not checksum layout" end if
    if not still_current(p) then return "Profile storage changed" end if

    let file = slot_path(p.session.owner.directory, p.version + 1)
    let spare = is_private_regular_file(file)
    if spare.is_ok() and not spare.unwrap() then return "Unsafe spare layout file" end if
    # A missing or uninspectable entry permits only exclusive creation.
    let replace = p.version > 0 and spare.unwrap_or(false)
    if not write_bytes_durable(file, data, replace).unwrap_or(false) then return "Layout write failed" end if
    let written = write_setting(p.session, "layout", text_setting(digest.unwrap()), p.version)
    if written.status != "ok" then return "Layout commit failed (" + written.status + ")" end if
    p.version = written.version
    p.digest = digest.unwrap()
    p.saved = remember(p.screen)
    return ""
end fn

pub fn save_profile(profile: Profile) -> text
    if profile.closed then return "Profile is closed" end if
    if profile.failure != "" then return profile.failure end if
    if profile.session.owner.directory == "" then return "" end if
    if profile.version > 0 and unchanged(profile.screen, profile.saved) then return "" end if
    # A failed durable write may already have published. Stop until reopened.
    profile.failure = publish(profile)
    return profile.failure
end fn

# The desktop model can request one action. Only the locked Linux host
# performs I/O. Consume it in the input turn, before another input or tick.
pub fn profile_cleanup_dispatch(profile: Profile)
    let s = profile.screen
    let action = s.cleanup_intent
    s.cleanup_intent = ""
    if action == "" or profile.closed or profile.failure != "" or not s.cleanup.available then return end if
    if action == "cancel" or s.panel != "settings" or s.tools.category != "storage" then
        cleanup_action(s.cleanup, "cancel")
    else
        cleanup_action(s.cleanup, action)
    end if
end fn

# The hosted desktop supplies wall time on its existing one-second wake.
# Keep a manual review and its optional scope stable until the person leaves.
pub fn profile_cleanup_tick(profile: Profile, now_ms: i64)
    let panel = profile.screen.cleanup
    if profile.closed or profile.failure != "" or not panel.available or panel.cadence == 0
        or panel.ready or panel.include_trash then return end if
    cleanup_tick(panel, now_ms)
end fn

pub fn close_profile(profile: Profile) -> text
    profile.screen.cleanup_intent = ""
    if profile.screen.cleanup.available then
        cleanup_action(profile.screen.cleanup, "cancel")
        profile.screen.cleanup.available = false
    end if
    close_settings(profile.session)
    profile.closed = true
    if close_settings_store(profile.session.owner).is_error() then return "Profile lock release failed" end if
    return ""
end fn

# The checked VM requires a typed record for a retained class handle.
# The failed result carries a closed profile which cannot write anything.
pub struct ProfileOpen
    profile: Profile
    issue: text
end struct

fn host_binding(store: settings_store) -> settings_session
    let scope = settings_scope { package_id: "oculus.lambda", module_id: "uniscreen", context_id: "desktop" }
    return bind_settings(store, scope, "private", "read_write")
end fn

fn load_profile(p: Profile, directory: text) -> text
    if directory == "" then return "" end if
    if not is_absolute(directory) or ends_with(directory, "/") then return "Invalid profile path" end if
    let private = is_private_directory(directory)
    if private.is_ok() and not private.unwrap() then return "Profile directory must be private" end if
    let create = private.is_error()
    if create then
        if not create_private_directory(directory).unwrap_or(false) then return "Could not create profile directory" end if
        if not sync_directory(dirname(directory)).unwrap_or(false) then return "Could not sync profile parent" end if
    end if
    let opened = open_persistent_settings(directory, create)
    if opened.status != "ok" then return "Could not open profile (" + opened.status + ")" end if
    p.session = host_binding(opened.store)
    if create then return save_profile(p) end if
    let pointer = read_setting(p.session, "layout")
    let data = committed(directory, pointer)
    if data.is_error() then return data.unwrap_error() end if
    let loaded = decode_layout(data.unwrap())
    if loaded.is_error() then return loaded.unwrap_error() end if
    p.screen = loaded.unwrap()
    p.version = pointer.version
    p.digest = pointer.setting.content
    p.saved = remember(p.screen)
    return ""
end fn

pub fn open_profile(directory: text) -> ProfileOpen
    let screen = new_screen()
    let p = Profile { screen: screen, session: host_binding(new_settings_store()), version: 0, digest: "",
        saved: remember(screen), failure: "", closed: false }
    let issue = load_profile(p, directory)
    if issue != "" then
        let release = close_profile(p)
        if release != "" then return ProfileOpen { profile: p, issue: release } end if
    else
        # Decoding the layout can replace p.screen. Attach only the final
        # screen, after opening and validating the profile under its lock.
        cleanup_attach(p.screen.cleanup, directory, p.session.owner.lock_id)
    end if
    return ProfileOpen { profile: p, issue: issue }
end fn
