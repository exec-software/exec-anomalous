# Command identity, wording and default desk bindings for both presenters.
# This scalar subset needs neither collections nor a host runtime.
module oculus.lambda.desk_actions

pub const action_home: i64 = 1
pub const action_across: i64 = 2
pub const action_down: i64 = 3
pub const action_stage: i64 = 4
pub const action_collapse: i64 = 5
pub const action_next_shape: i64 = 6
pub const action_activity: i64 = 7
pub const action_settings: i64 = 8
pub const action_category_appearance: i64 = 9
pub const action_category_shortcuts: i64 = 10
pub const action_category_display: i64 = 11
pub const action_theme: i64 = 12
pub const action_reactor: i64 = 13
pub const action_shapes: i64 = 14
pub const action_canvas: i64 = 15
pub const action_source_plain: i64 = 16
pub const action_source_field: i64 = 17
pub const action_commands: i64 = 18
pub const action_quit: i64 = 19

pub fn desk_id(action: i64) -> text
    if action == action_home then return "home" end if
    if action == action_across then return "across" end if
    if action == action_down then return "down" end if
    if action == action_stage then return "stage" end if
    if action == action_collapse then return "collapse" end if
    if action == action_next_shape then return "next_shape" end if
    if action == action_activity then return "activity" end if
    if action == action_settings then return "settings" end if
    if action == action_category_appearance then return "category.appearance" end if
    if action == action_category_shortcuts then return "category.shortcuts" end if
    if action == action_category_display then return "category.display" end if
    if action == action_theme then return "theme" end if
    if action == action_reactor then return "reactor" end if
    if action == action_shapes then return "shapes" end if
    if action == action_canvas then return "canvas" end if
    if action == action_source_plain then return "source.plain" end if
    if action == action_source_field then return "source.field" end if
    if action == action_commands then return "commands" end if
    if action == action_quit then return "quit" end if
    return ""
end fn

pub fn desk_title(action: i64) -> text
    if action == action_home then return "Home" end if
    if action == action_across then return "Split across" end if
    if action == action_down then return "Split down" end if
    if action == action_stage then return "Stage card" end if
    if action == action_collapse then return "Close region" end if
    if action == action_next_shape then return "Select next shape" end if
    if action == action_activity then return "Activity" end if
    if action == action_settings then return "Settings" end if
    if action == action_category_appearance then return "Appearance" end if
    if action == action_category_shortcuts then return "Keyboard shortcuts" end if
    if action == action_category_display then return "Display" end if
    if action == action_theme then return "Switch theme" end if
    if action == action_reactor then return "Browse Reactor" end if
    if action == action_shapes then return "Inspect shapes" end if
    if action == action_canvas then return "Personalize canvas" end if
    if action == action_source_plain then return "Plain background" end if
    if action == action_source_field then return "Particle field" end if
    if action == action_commands then return "Command palette" end if
    if action == action_quit then return "Exit desktop preview" end if
    return ""
end fn

pub fn desk_key(action: i64) -> i64
    if action == action_home then return 104 end if
    if action == action_activity then return 97 end if
    if action == action_settings then return 115 end if
    if action == action_theme then return 116 end if
    if action == action_reactor then return 114 end if
    if action == action_shapes then return 105 end if
    if action == action_canvas then return 99 end if
    if action == action_commands then return 107 end if
    if action == action_quit then return 113 end if
    return 0
end fn

pub fn desk_mods(action: i64) -> i64
    if action == action_commands then return 2 end if
    return 0
end fn
