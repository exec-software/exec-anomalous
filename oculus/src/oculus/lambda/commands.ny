# The host assigns stable names and decides which operations are possible.
# Dimension validates the binding map and ranks the detached descriptions.
module oculus.lambda.commands

import nil.std.core
import nil.std.text
import anomalous.desk
import oculus.lambda.desk_actions
import lambda.surface.desktop
import lambda.surface.reactor

pub struct tool_state
    category: text
    query: text
    index: i64
    capturing: text
    notice: text
    scoped: bool
    confirm_reset: bool
    catalogue: array<desk_command>
    rows: array<desk_command>
end struct

pub fn fresh_tools() -> tool_state
    let rows: array<desk_command> = []
    let catalogue: array<desk_command> = []
    return tool_state { category: "appearance", query: "", index: 0, capturing: "",
        notice: "", scoped: false, confirm_reset: false, catalogue: catalogue, rows: rows }
end fn

pub fn command_row(id: text, title: text, group: text, keywords: text, key: i64, mods: i64) -> desk_command
    return desk_command { id: id, title: title, group: group, keywords: keywords, enabled: true, key: key, mods: mods }
end fn

pub fn command_piece(id: text) -> i32
    for code in [desk_clock, desk_calendar, desk_geometry, desk_stats, desk_cpu, desk_memory, desk_peak]
        if id == "place." + instrument_id(code) then return code end if
    end for
    return desk_none
end fn

fn packages() -> array<i32>
    return [reactor_time, reactor_workspace, reactor_monitor, reactor_signal]
end fn

pub fn command_package(id: text) -> i32
    for code in packages()
        if id == "preset." + reactor_id(code) or id == "create." + reactor_id(code) then return code end if
    end for
    return desk_none
end fn

fn shared_row(action: i64, group: text, keywords: text) -> desk_command
    return command_row(desk_id(action), desk_title(action), group, keywords, desk_key(action), desk_mods(action))
end fn

pub fn default_commands() -> array<desk_command>
    let rows: array<desk_command> = []
    rows.push(shared_row(action_reactor, "System", "open applications modules atoms presets"))
    rows.push(shared_row(action_canvas, "Appearance", "background wallpaper shader movie image"))
    rows.push(shared_row(action_category_shortcuts, "Settings", "hotkeys bindings remap keys"))
    rows.push(shared_row(action_shapes, "Activity", "atoms data ports connections"))
    rows.push(shared_row(action_across, "Layout", "horizontal side by side"))
    rows.push(shared_row(action_down, "Layout", "vertical stack"))
    rows.push(shared_row(action_settings, "System", "preferences configure"))
    rows.push(shared_row(action_commands, "System", "search actions find"))
    rows.push(shared_row(action_activity, "System", "desk decisions status"))
    rows.push(command_row("terminal", "Terminal", "System", "read only console", 96, 0))
    rows.push(command_row("drawer", "Toggle drawer", "System", "open side panel", 100, 0))
    rows.push(command_row("arrangements", "Desk arrangements", "Desks", "browse profile workbench views", 0, 0))
    rows.push(command_row("new", "New desk", "Desks", "create workbench profile tab", 110, 0))
    rows.push(command_row("rename", "Rename desk", "Desks", "edit title workbench name", 101, 0))
    rows.push(shared_row(action_home, "Layout", "hold restore stage reveal desktop"))
    rows.push(shared_row(action_stage, "Layout", "focus maximize selected"))
    rows.push(shared_row(action_collapse, "Layout", "collapse exit split stage"))
    rows.push(command_row("snap", "Snap edges", "Layout", "align toggle", 0, 0))
    rows.push(command_row("undo", "Undo", "Edit", "history", 122, 2))
    rows.push(command_row("redo", "Redo", "Edit", "history", 122, 3))
    rows.push(shared_row(action_next_shape, "Edit", "cycle card focus"))
    rows.push(command_row("remove", "Remove selected card", "Edit", "delete shape atom", 0, 0))
    rows.push(command_row("wiring", "Toggle wiring", "Connections", "ports desktop layer", 119, 0))
    rows.push(command_row("desktop", "Show desktop", "Layout", "leave wiring layer", 0, 0))
    rows.push(command_row("usage", "New usage desk", "Desks", "system monitor signal cpu memory peak", 0, 0))
    rows.push(command_row("review", "Review saved links", "Connections", "reconnect forget offline wiring", 118, 0))
    rows.push(command_row("access", "Monitor access", "Access", "permission privacy consent revoke usage", 112, 0))
    rows.push(shared_row(action_category_appearance, "Settings", "personalization colors"))
    rows.push(command_row("category.drawer", "Drawer settings", "Settings", "edge position anchor unibar", 0, 0))
    rows.push(shared_row(action_category_display, "Settings", "screen resolution refresh output monitor"))
    rows.push(command_row("category.access", "Access and privacy", "Settings", "permissions grants monitor", 0, 0))
    rows.push(shared_row(action_theme, "Appearance", "dark light colors"))
    rows.push(command_row("motion", "Reduce motion", "Appearance", "animation pause effects", 0, 0))
    rows.push(shared_row(action_source_plain, "Appearance", "solid canvas"))
    rows.push(shared_row(action_source_field, "Appearance", "shader animated canvas background"))
    rows.push(command_row("source.image", "Image background", "Appearance", "photo wallpaper canvas", 0, 0))
    rows.push(command_row("source.movie", "Movie background", "Appearance", "video wallpaper loop canvas", 0, 0))
    for edge in ["left", "top", "right", "bottom"]
        rows.push(command_row("edge." + edge, "Move drawer to " + edge, "Drawer", "position side", 0, 0))
    end for
    rows.push(command_row("edge.minus", "Decrease drawer anchor", "Drawer", "position percentage", 0, 0))
    rows.push(command_row("edge.plus", "Increase drawer anchor", "Drawer", "position percentage", 0, 0))
    for owner in packages()
        let name = reactor_title(owner)
        let package_id = reactor_id(owner)
        rows.push(command_row("create." + package_id, "New " + name + " profile", "Desks",
            "create personal workbench application " + package_id, 0, 0))
        if reactor_piece(owner, 1) != desk_none then
            rows.push(command_row("preset." + package_id, "Place " + name + " layout", name,
                "add preset package both " + package_id, 0, 0))
        end if
        let mut i: i32 = 0
        while i < 2
            let code = reactor_piece(owner, i)
            if code != desk_none then
                rows.push(command_row("place." + reactor_id(code), "Place " + reactor_title(code), reactor_title(owner),
                    "add atom " + reactor_keyword(code) + " " + reactor_description(code), 0, 0))
            end if
            i = i + 1
        end while
    end for
    rows.push(shared_row(action_quit, "System", "quit session"))
    return rows
end fn

pub fn settings_command(row: desk_command) -> bool
    return row.group == "Settings" or row.group == "Appearance" or row.group == "Drawer" or row.group == "Access"
end fn

pub fn shortcut_for(bindings: array<desk_binding>, id: text) -> text
    for binding in bindings
        if binding.id == id then return shortcut_label(binding.key, binding.mods) end if
    end for
    for row in default_commands()
        if row.id == id then return shortcut_label(row.key, row.mods) end if
    end for
    return ""
end fn

pub fn change_binding(bindings: array<desk_binding>, id: text, key: i64, mods: i64, reset: bool)
        -> Result<array<desk_binding>, text>
    let next: array<desk_binding> = []
    let defaults = default_commands()
    let mut known = false
    for row in defaults
        if row.id == id then
            known = true
            if not reset and (key != row.key or mods != row.mods) then
                next.push(desk_binding { id: id, key: key, mods: mods })
            end if
        end if
    end for
    if not known then return Result.Error("Unknown command") end if
    for binding in bindings
        if binding.id != id then next.push(binding) end if
    end for
    let checked = bind_commands(defaults, next)
    if checked.is_error() then return Result.Error(checked.unwrap_error()) end if
    return Result.Ok(next)
end fn

pub fn step_result(tools: tool_state, delta: i64)
    let count = tools.rows.len()
    if count == 0 then return end if
    tools.index = (tools.index + count + delta % count) % count
    tools.notice = ""
    tools.confirm_reset = false
end fn
