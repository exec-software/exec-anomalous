# One bounded Uniscreen layout. The caller owns file selection and publication.
# OCUL | version | tabs | active index | dark | reduce motion | edge | anchor u16
# Each tab holds package code, title length, card count, title, then card rows.
# A row is a registered instrument and four little-endian u16 coordinates.
# Version 2 appends a u8 wire count and u8 (source, target) row pairs to each
# desk. Rows are local to that desk and numbered from zero in paint order.
# Version 3 adds one canvas mode byte after the last desk. A provider handle,
# media path or executable shader cannot be supplied by a saved layout.
# Version 4 appends a u8 override count, then a u8 length, ASCII command ID,
# u8 key and u8 modifiers per override. An absent ID follows the host default.
# CRC-32 covers everything before the final four bytes.
module oculus.lambda.layout_record

import nil.std.core
import nil.std.collections
import nil.std.io
import nil.std.text
import anomalous.desk
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.wiring
import lambda.surface.layout
import lambda.surface.desktop
import lambda.surface.reactor
import oculus.lattice.cell
import oculus.lambda.uniscreen
import oculus.lambda.inspection
import oculus.lambda.canvas
import oculus.lambda.commands

pub const layout_limit: i64 = 4096
const header_size: i64 = 12
const row_size: i64 = 9
const title_limit: i64 = 44

fn edge_code(side: text) -> i32
    if side == "left" then return 0 end if
    if side == "top" then return 1 end if
    if side == "right" then return 2 end if
    if side == "bottom" then return 3 end if
    return -1
end fn

# A host may temporarily hide an unavailable package in its live catalogue.
# Restoring the arrangement cannot register or enable a producer.
fn package_code(id: text) -> i32
    for code in [reactor_time, reactor_workspace, reactor_monitor, reactor_signal]
        if package_for(code) == id then return code end if
    end for
    return desk_none
end fn

# The first two slots are the shipped desks. Profiles inherit their owner's
# application label and local action. No saved string can introduce a command.
fn local_tab(defaults: desk_strip, index: i64, owner: i32, title: text) -> Result<desk_tab, text>
    let id = package_for(owner)
    if id == "" then return Result.Error("Unknown Reactor package") end if
    if title == "" or title.len() > title_limit or trim(title) != title then
        return Result.Error("Invalid desk title")
    end if
    if index < 2 then
        let tab = defaults.tabs[index]
        if tab.package_id != id then return Result.Error("Unexpected preset owner") end if
        tab.title = title
        return Result.Ok(tab)
    end if
    return Result.Ok(personal_tab(index + 1, id, reactor_title(owner), title))
end fn

fn same_binding(tab: desk_tab, expected: desk_tab) -> bool
    return tab.id == expected.id and tab.application == expected.application
        and tab.package_id == expected.package_id and tab.view_id == expected.view_id
        and tab.personal == expected.personal and tab.action_id == expected.action_id
        and tab.action_title == expected.action_title
end fn

fn valid_rect(at: Rect) -> bool
    return at.x >= 0 and at.y >= desk_dock_height
        and at.width >= desk_min_width and at.height >= desk_min_height
        and at.x <= 1000 - at.width and at.y <= 1000 - at.height
end fn

fn valid_wire(book: Workbench, source: i32, target: i32) -> bool
    let count = card_count(book.desk.page)
    if source < 0 or source >= count or target < 0 or target >= count then return false end if
    let kind = instrument(book.desk, book.names, source)
    return (kind == desk_cpu or kind == desk_memory) and instrument(book.desk, book.names, target) == desk_peak
end fn

# Resolve each connected input through Lambda's card and atom identities.
# Save one intent per input, with a live choice taking precedence over an
# earlier pending choice. Several inputs may listen to the same source.
fn write_wires(data: array<u8>, book: Workbench, order: vec<i32>) -> text
    let count = vec_length(order)
    let rank: array<i32> = []
    let pending: array<i32> = []
    let mut i: i32 = 0
    while i < count
        rank.push(none_index)
        pending.push(none_index)
        i = i + 1
    end while
    i = 0
    while i < count
        rank[value_at(order, i)] = i
        i = i + 1
    end while
    for pair in book.pending
        if not valid_wire(book, pair.source, pair.target) then return "Invalid pending wire" end if
        let previous = pending[pair.target]
        if previous != none_index and previous != pair.source then return "Conflicting pending wires" end if
        pending[pair.target] = pair.source
    end for
    let start = data.len()
    data.push(0 as u8)
    i = 0
    while i < count
        let target = value_at(order, i)
        let mut source = wire_source(book.wires, book.desk, target)
        if source == none_index then source = pending[target] end if
        if source != none_index then
            if not valid_wire(book, source, target) then return "Invalid wire endpoints" end if
            data.push(rank[source] as u8)
            data.push(i as u8)
        end if
        i = i + 1
    end while
    data[start] = ((data.len() - start - 1) / 2) as u8
    return ""
end fn

fn write_cards(data: array<u8>, book: Workbench) -> text
    let page = book.desk.page
    let count = card_count(page)
    if cell_count(page) != 1 or not check(page) or value_at(page.cell_kind, 0) != kind_field
        or vec_length(page.stage_cards) != 0 or atom_count(page) != count or prop_count(page) != 0 then
        return "Unsupported instrument page"
    end if
    # desktop_layout includes a held card's transient raise. Only the lattice
    # itself describes the committed order and rectangles.
    let view = lay_out(page, 1000, 1000)
    if vec_length(view.order) != count then return "Incomplete instrument order" end if
    let mut i: i32 = 0
    while i < count
        let card = value_at(view.order, i)
        let kind = instrument(book.desk, book.names, card)
        let atom = edge(page.card_first_atom, card)
        if not known_instrument(kind) or atom == none_index or edge(page.atom_next, atom) != none_index then
            return "Unsupported instrument"
        end if
        let at = Rect { x: value_at(page.card_x, card), y: value_at(page.card_y, card),
            width: value_at(page.card_width, card), height: value_at(page.card_height, card) }
        if not valid_rect(at) then return "Invalid instrument placement" end if
        let start = data.len()
        let limit = start + row_size
        data.push(kind as u8)
        while data.len() < limit
            data.push(0 as u8)
        end while
        let a = write_u16_le(data, start + 1, limit, at.x).unwrap()
        let b = write_u16_le(data, a, limit, at.y).unwrap()
        let c = write_u16_le(data, b, limit, at.width).unwrap()
        let _ = write_u16_le(data, c, limit, at.height).unwrap()
        i = i + 1
    end while
    return write_wires(data, book, view.order)
end fn

fn write_bindings(data: array<u8>, overrides: array<desk_binding>) -> text
    let commands = default_commands()
    if overrides.len() > commands.len() or overrides.len() > 255
        or bind_commands(commands, overrides).is_error() then return "Invalid shortcut overrides" end if
    data.push(overrides.len() as u8)
    for row in overrides
        let length = row.id.len()
        if length < 1 or length > 255 or row.key < 0 or row.key > 255 or row.mods < 0 or row.mods > 255 then
            return "Invalid shortcut encoding"
        end if
        data.push(length as u8)
        let mut j: i64 = 0
        while j < length
            let ch = byte_at(row.id, j)
            if ch < 33 or ch > 126 then return "Invalid command ID" end if
            data.push(ch as u8)
            j = j + 1
        end while
        data.push(row.key as u8)
        data.push(row.mods as u8)
    end for
    return ""
end fn

pub fn encode_layout(s: Uniscreen) -> Result<array<u8>, text>
    let tabs = s.books.len()
    if tabs < 2 or tabs > 4 or tabs != s.strip.tabs.len() then return Result.Error("Invalid desk count") end if
    let side = edge_code(s.drawer.edge)
    if side < 0 or drawer_in_unibar(s.drawer).is_error() then return Result.Error("Invalid drawer setting") end if
    if s.canvas.mode < plain_canvas or s.canvas.mode > movie_canvas then return Result.Error("Invalid canvas") end if
    let data: array<u8> = [79 as u8, 67 as u8, 85 as u8, 76 as u8, 4 as u8,
        tabs as u8, 255 as u8, 0 as u8, 0 as u8, side as u8, 0 as u8, 0 as u8]
    if s.dark then data[7] = 1 as u8 end if
    if s.reduce_motion then data[8] = 1 as u8 end if
    let header_end = write_u16_le(data, 10, header_size, s.drawer.anchor).unwrap()
    let defaults = new_screen().strip
    let mut i: i64 = 0
    while i < tabs
        let tab = s.strip.tabs[i]
        let owner = package_code(tab.package_id)
        let expected = local_tab(defaults, i, owner, tab.title)
        if expected.is_error() then return Result.Error(expected.unwrap_error()) end if
        if not same_binding(tab, expected.unwrap()) then return Result.Error("Invalid desk binding") end if
        if tab.id == s.strip.active then data[6] = i as u8 end if
        let count = card_count(s.books[i].desk.page)
        if count > cell_capacity then return Result.Error("Too many instruments") end if
        data.push(owner as u8)
        data.push(tab.title.len() as u8)
        data.push(count as u8)
        let mut j: i64 = 0
        while j < tab.title.len()
            let ch = byte_at(tab.title, j)
            if ch < 32 or ch > 126 then return Result.Error("Invalid desk title byte") end if
            data.push(ch as u8)
            j = j + 1
        end while
        let issue = write_cards(data, s.books[i])
        if issue != "" then return Result.Error(issue) end if
        i = i + 1
    end while
    if data[6] == 255 as u8 then return Result.Error("Unknown active desk") end if
    data.push(s.canvas.mode as u8)
    let failure = write_bindings(data, s.bindings)
    if failure != "" then return Result.Error(failure) end if
    let footer = data.len()
    if footer + 4 > layout_limit then return Result.Error("Layout exceeds size limit") end if
    let sum = crc32(data, 0, footer).unwrap()
    while data.len() < footer + 4
        data.push(0 as u8)
    end while
    let written = write_u32_le(data, footer, data.len(), sum).unwrap()
    return Result.Ok(data)
end fn

# The caller bounds the entire row block before any field read. Replaying
# the checked placement creates fresh identities and host policy decisions.
fn read_cards(data: array<u8>, start: i64, limit: i64) -> Result<Workbench, text>
    let (blank, initial) = new_desktop()
    let mut desk = blank
    let mut names = initial
    let mut pos = start
    while pos < limit
        let at = Rect {
            x: read_u16_le(data, pos + 1, limit).unwrap(),
            y: read_u16_le(data, pos + 3, limit).unwrap(),
            width: read_u16_le(data, pos + 5, limit).unwrap(),
            height: read_u16_le(data, pos + 7, limit).unwrap()
        }
        let (next, table) = restore_instrument(desk, names, data[pos] as i32, at)
        if next.reason != "" then return Result.Error(next.reason) end if
        desk = next
        names = table
        pos = pos + row_size
    end while
    return Result.Ok(new_book(desk, names))
end fn

# Restoring a fresh page appends the cards in their saved order. Record
# only the row pairs. The host must obtain fresh permission to connect.
fn read_wires(data: array<u8>, start: i64, limit: i64, book: Workbench) -> Result<i64, text>
    if start >= limit then return Result.Error("Missing wire count") end if
    let count = data[start] as i64
    let end_pairs = start + 1 + 2 * count
    if end_pairs > limit or (count > 0 and count >= card_count(book.desk.page)) then
        return Result.Error("Invalid wire count")
    end if
    let mut pos = start + 1
    while pos < end_pairs
        let source = data[pos] as i32
        let target = data[pos + 1] as i32
        if not valid_wire(book, source, target) then return Result.Error("Invalid wire endpoints") end if
        for pair in book.pending
            if pair.target == target then return Result.Error("Duplicate wire input") end if
        end for
        book.pending.push(saved_wire { source: source, target: target })
        pos = pos + 2
    end while
    return Result.Ok(end_pairs)
end fn

# Validate the complete map at once. A pair of remapped commands can
# exchange shortcuts even though either change alone would conflict.
fn read_bindings(data: array<u8>, start: i64, limit: i64, overrides: array<desk_binding>) -> Result<i64, text>
    if start >= limit then return Result.Error("Missing shortcut count") end if
    let count = data[start] as i64
    let commands = default_commands()
    if count > commands.len() then return Result.Error("Invalid shortcut count") end if
    let mut pos = start + 1
    while overrides.len() < count
        if pos >= limit then return Result.Error("Missing shortcut entry") end if
        let length = data[pos] as i64
        pos = pos + 1
        let end_id = pos + length
        if length == 0 or end_id + 2 > limit then return Result.Error("Invalid shortcut length") end if
        let mut id = ""
        while pos < end_id
            let ch = data[pos] as i64
            if ch < 33 or ch > 126 then return Result.Error("Invalid command ID") end if
            id = id + from_byte(ch)
            pos = pos + 1
        end while
        overrides.push(desk_binding { id: id, key: data[pos] as i64, mods: data[pos + 1] as i64 })
        pos = pos + 2
    end while
    if bind_commands(commands, overrides).is_error() then return Result.Error("Invalid shortcut overrides") end if
    return Result.Ok(pos)
end fn

pub fn decode_layout(data: array<u8>) -> Result<Uniscreen, text>
    if data.len() < header_size + 4 or data.len() > layout_limit then
        return Result.Error("Invalid layout length")
    end if
    let version = data[4] as i32
    if data[0] != 79 as u8 or data[1] != 67 as u8 or data[2] != 85 as u8 or data[3] != 76 as u8
        or version < 1 or version > 4 then return Result.Error("Unknown layout format") end if
    let limit = data.len() - 4
    if crc32(data, 0, limit).unwrap() != read_u32_le(data, limit, data.len()).unwrap() then
        return Result.Error("Invalid layout checksum")
    end if
    let tabs = data[5] as i64
    let active = data[6] as i64
    if tabs < 2 or tabs > 4 or active >= tabs then return Result.Error("Invalid desk selection") end if
    if data[7] > 1 as u8 or data[8] > 1 as u8 or data[9] > 3 as u8 then
        return Result.Error("Invalid layout settings")
    end if
    let sides = ["left", "top", "right", "bottom"]
    let drawer = drawer_setting { edge: sides[data[9] as i32], anchor: read_u16_le(data, 10, limit).unwrap() }
    if drawer_in_unibar(drawer).is_error() then return Result.Error("Invalid drawer setting") end if

    let s = new_screen()
    let defaults = s.strip
    let books: array<Workbench> = []
    let mut strip = empty_strip()
    let mut pos = header_size
    let mut i: i64 = 0
    while i < tabs
        if pos + 3 > limit then return Result.Error("Truncated desk header") end if
        let owner = data[pos] as i32
        let length = data[pos + 1] as i64
        let count = data[pos + 2] as i64
        pos = pos + 3
        let end_title = pos + length
        let end_cards = end_title + count * row_size
        if length > title_limit or count > cell_capacity or end_cards > limit then
            return Result.Error("Invalid desk length")
        end if
        if package_code(package_for(owner)) != owner then return Result.Error("Unknown desk owner") end if
        let mut title = ""
        while pos < end_title
            let ch = data[pos] as i64
            if ch < 32 or ch > 126 then return Result.Error("Invalid desk title byte") end if
            title = title + from_byte(ch)
            pos = pos + 1
        end while
        let tab = local_tab(defaults, i, owner, title)
        if tab.is_error() then return Result.Error(tab.unwrap_error()) end if
        let added = add_desk(strip, tab.unwrap())
        if added.is_error() then return Result.Error(added.unwrap_error()) end if
        strip = added.unwrap()
        let book = read_cards(data, pos, end_cards)
        if book.is_error() then return Result.Error(book.unwrap_error()) end if
        pos = end_cards
        if version >= 2 then
            let next = read_wires(data, pos, limit, book.unwrap())
            if next.is_error() then return Result.Error(next.unwrap_error()) end if
            pos = next.unwrap()
        end if
        books.push(book.unwrap())
        i = i + 1
    end while
    s.canvas.mode = plain_canvas
    if version >= 3 then
        if pos >= limit or data[pos] as i32 > movie_canvas then return Result.Error("Invalid canvas") end if
        s.canvas.mode = data[pos] as i32
        pos = pos + 1
    end if
    if version >= 4 then
        let next = read_bindings(data, pos, limit, s.bindings)
        if next.is_error() then return Result.Error(next.unwrap_error()) end if
        pos = next.unwrap()
    end if
    if pos != limit then return Result.Error("Trailing layout bytes") end if
    s.books = books
    s.strip = select_desk(strip, strip.tabs[active].id).unwrap()
    s.drawer = drawer
    s.dark = data[7] == 1 as u8
    s.reduce_motion = data[8] == 1 as u8
    return Result.Ok(s)
end fn
