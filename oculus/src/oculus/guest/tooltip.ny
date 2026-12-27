# Keep only the current control and its enabled neighbours. The UNIBAR
# supplies the real order and geometry on each paint.
module oculus.guest.tooltip
import oculus.guest.model
import oculus.lambda.desk_actions

pub const tooltip_width: i64 = 252
pub const tooltip_top: i64 = 33
pub const tooltip_option_y: i64 = 94
pub const tooltip_option_height: i64 = 36

let* source: i64 = 0
let* visible: i64 = 0
let* keyboard: i64 = 0
let* alternate: i64 = 0
let* budget: i64 = 0
let* crossing: i64 = 0
let* lift: i64 = 0
let* source_x: i64 = 0
let* source_w: i64 = 0
let* first: i64 = 0
let* last: i64 = 0
let* preceding: i64 = 0
let* following: i64 = 0

pub fn exec_anomalous_oculus_tooltip_source() -> i64
    return source
end fn

pub fn exec_anomalous_oculus_tooltip_visible() -> i64
    return visible
end fn

pub fn exec_anomalous_oculus_tooltip_keyboard() -> i64
    return keyboard
end fn

pub fn exec_anomalous_oculus_tooltip_related(action: i64) -> i64
    if action == action_activity then return action_shapes end if
    if action == action_settings then return action_canvas end if
    if action == action_reactor then return desk_list end if
    if action == action_commands then return action_category_shortcuts end if
    if action == action_shapes then return action_reactor end if
    if action == desk_list then return action_reactor end if
    if action == drawer_toggle then return drawer_settings end if
    if action == desktop_layer then return action_canvas end if
    if action == wiring_layer then return action_shapes end if
    if action == workspace_tab then return desk_list end if
    if action == input_tab then return desk_list end if
    return 0
end fn

pub fn exec_anomalous_oculus_tooltip_target() -> i64
    if visible == 0 then return 0 end if
    if alternate == 1 then return exec_anomalous_oculus_tooltip_related(source) end if
    return source
end fn

pub fn exec_anomalous_oculus_tooltip_clear()
    source = 0
    visible = 0
    keyboard = 0
    alternate = 0
    budget = 0
    crossing = 0
    lift = 0
end fn

pub fn exec_anomalous_oculus_tooltip_bar_begin()
    source_w = 0
    first = 0
    last = 0
    preceding = 0
    following = 0
end fn

pub fn exec_anomalous_oculus_tooltip_bar_key(action: i64, x: i64, width: i64)
    if first == 0 then first = action end if
    if action == source then
        source_x = x
        source_w = width
        preceding = last
    else if last == source then following = action end if
    last = action
end fn

pub fn exec_anomalous_oculus_tooltip_bar_end()
    if source_w == 0 then exec_anomalous_oculus_tooltip_clear() end if
    if preceding == 0 then preceding = last end if
    if following == 0 then following = first end if
end fn

pub fn exec_anomalous_oculus_tooltip_explore(action: i64)
    exec_anomalous_oculus_tooltip_clear()
    if action == 0 then return end if
    source = action
    visible = 1
    keyboard = 1
end fn

pub fn exec_anomalous_oculus_tooltip_cycle(direction: i64)
    if keyboard == 0 then return end if
    if direction < 0 then exec_anomalous_oculus_tooltip_explore(preceding)
    else exec_anomalous_oculus_tooltip_explore(following) end if
end fn

pub fn exec_anomalous_oculus_tooltip_select()
    if keyboard == 0 then return end if
    if exec_anomalous_oculus_tooltip_related(source) != 0 then alternate = 1 - alternate end if
end fn

pub fn exec_anomalous_oculus_tooltip_anchor() -> i64
    return source_x + source_w / 2
end fn

pub fn exec_anomalous_oculus_tooltip_left() -> i64
    let left = exec_anomalous_oculus_tooltip_anchor() - tooltip_width / 2
    if left < 4 then return 4 end if
    if left > 1020 - tooltip_width then return 1020 - tooltip_width end if
    return left
end fn

pub fn exec_anomalous_oculus_tooltip_height() -> i64
    if exec_anomalous_oculus_tooltip_related(source) == 0 then return 38 end if
    return tooltip_option_y + tooltip_option_height - tooltip_top
end fn

fn exec_anomalous_oculus_tooltip_span(x: i64) -> i64
    let left = exec_anomalous_oculus_tooltip_left()
    if x < left then return 0 end if
    if x >= left + tooltip_width then return 0 end if
    return 1
end fn

pub fn exec_anomalous_oculus_tooltip_contains(x: i64, y: i64) -> i64
    if visible == 0 then return 0 end if
    if y < tooltip_top then return 0 end if
    if y >= tooltip_top + exec_anomalous_oculus_tooltip_height() then return 0 end if
    return exec_anomalous_oculus_tooltip_span(x)
end fn

fn exec_anomalous_oculus_tooltip_wait(action: i64)
    exec_anomalous_oculus_tooltip_clear()
    source = action
    if action != 0 then budget = 32 end if
end fn

# A diagonal approach can briefly cross a neighbouring key. Start a
# single grace interval and let a stationary pointer retarget on expiry.
pub fn exec_anomalous_oculus_tooltip_point(action: i64, x: i64, y: i64)
    if visible == 1 then
        keyboard = 0
        alternate = 0
        if exec_anomalous_oculus_tooltip_contains(x, y) == 1 then
            budget = 0
            return
        end if
        if action == source then
            budget = 0
            return
        end if
        if y >= 16 then
            if y < tooltip_top then
                if exec_anomalous_oculus_tooltip_related(source) != 0 then
                    if exec_anomalous_oculus_tooltip_span(x) == 1 then
                        crossing = action
                        if budget == 0 then budget = 18 end if
                        return
                    end if
                end if
            end if
        end if
    end if
    if source != action then exec_anomalous_oculus_tooltip_wait(action) end if
end fn

# Count completed waits, never input packets. Each adapter call permits
# up to sixteen wakes. A partial wait need not repaint the desktop.
pub fn exec_anomalous_oculus_tooltip_wakes() -> i64
    if budget > 16 then return 16 end if
    return budget
end fn

pub fn exec_anomalous_oculus_tooltip_elapsed(wakes: i64, motion: i64) -> i64
    if budget == 0 then return 0 end if
    budget = budget - wakes
    if budget > 0 then return 0 end if
    budget = 0
    if visible == 1 then exec_anomalous_oculus_tooltip_wait(crossing)
    else
        visible = 1
        lift = 2 * motion
    end if
    return 1
end fn

pub fn exec_anomalous_oculus_tooltip_lift() -> i64
    return lift * lift * 2
end fn

pub fn exec_anomalous_oculus_tooltip_step()
    if lift > 0 then lift = lift - 1 end if
end fn
