# Host the server-backed edition of Antimatter in a single Dimension control.
# The launcher owns the server. The NIL UI window owns the browser slot.
module oculus.lambda.web

import nil.std.core
import nil.std.system
import nil.std.threading
import nil.std.ui
import nilwebview
import anomalous.html

# Probe the mounted Lambda document and a read-only call through its own
# origin. Returning from navigation alone cannot establish either one.
fn probe(view: html_control, phase: i32) -> Result<Operation, text>
    # Shrink the native slot, then restore it. Require the same live DOM
    # across both layouts. A separate top-level browser would never resize.
    if phase > 0 then
        let mut delta = "48"
        if phase == 2 then delta = "0" end if
        let size = "const before=window.__oculusSize; const delta=" + delta + ";"
            + "return !!before && before.root === document.querySelector('.lambda[data-lambda-theme]')"
            + " && innerWidth===before.w-delta && innerHeight===before.h-delta;"
        return evaluate_function(view.surface, size)
    end if
    let script = "if (!document.querySelector('.lambda[data-lambda-theme]') || !window.lambda"
        + " || !window.lambda.document().root || !window.lambda.atoms().length) return false;"
        + "if (!window.__oculusCheck) { window.__oculusCheck='pending';"
        + "fetch('/api/bridge',{method:'POST',headers:{'Content-Type':'application/json'},"
        + "body:JSON.stringify({channel:'surface:get',args:[]})})"
        + ".then(r=>r.json()).then(v=>{window.__oculusCheck=v.ok && ['lambda','legacy'].includes(v.result)?'ok':'failed'})"
        + ".catch(()=>{window.__oculusCheck='failed'}); }"
        + "if (window.__oculusCheck!=='ok' || innerWidth<=48 || innerHeight<=48) return false;"
        + "window.__oculusSize={w:innerWidth,h:innerHeight,root:document.querySelector('.lambda[data-lambda-theme]')}; return true;"
    return evaluate_function(view.surface, script)
end fn

fn run_view(host: nil.std.ui::Window, slot: Widget, view: html_control, port: i64, smoke: bool) -> text
    let mut phase: i32 = 0
    let mut probing: i64 = 0
    let mut loaded = false
    let mut attempts: i32 = 0
    while true
        let polled = nil.std.ui::poll_event(host)
        if polled.is_error() then return polled.unwrap_error() end if
        let notification = polled.unwrap()
        if notification.is_some() then
            if is_close_request(notification.unwrap()) then
                if smoke then return "Host closed during the check" end if
                return ""
            end if
        end if
        let answer = poll_html(view)
        if answer.is_error() then return answer.unwrap_error() end if
        let pending = answer.unwrap()
        if pending.is_none() then
            sleep_ms(8)
        else
            let event = pending.unwrap()
            match event.kind
                nilwebview::EventKind.Ready ->
                    let started = load_local(view, port, "/?surface=lambda")
                    if started.is_error() then return started.unwrap_error() end if
                    let shown = show_html(view)
                    if shown.is_error() then return shown.unwrap_error() end if
                    let presented = nil.std.ui::show_window(host)
                    if presented.is_error() then return presented.unwrap_error() end if
                nilwebview::EventKind.NavigationCompleted -> loaded = true
                nilwebview::EventKind.NavigationFailed -> return "Lambda navigation failed. " + event.detail
                nilwebview::EventKind.NavigationRequested -> println("Blocked an unrequested navigation")
                nilwebview::EventKind.InitializationFailed -> return "WebView initialization failed. " + event.detail
                nilwebview::EventKind.ProviderFailed -> return "WebView failed. " + event.detail
                nilwebview::EventKind.CloseRequested ->
                    if smoke then return "Closed before Lambda was ready" end if
                    return ""
                nilwebview::EventKind.ScriptFailed -> return "Lambda inspection failed. " + event.detail
                nilwebview::EventKind.ScriptCompleted ->
                    if probing == 0 or event.operation.is_none() then return "Unexpected script event" end if
                    let operation = event.operation.unwrap()
                    if operation.id != probing or operation.window.handle != view.surface.handle then
                        return "Mismatched inspection"
                    end if
                    if event.payload_json == "true" then
                        if phase == 2 then
                            println("Lambda resized in its native slot and retained the same document")
                            return ""
                        end if
                        let mut margin: i64 = 0
                        if phase == 0 then
                            println("Lambda mounted and the same-origin bridge replied")
                            margin = 24
                        end if
                        let resized = set_margin(slot, margin)
                        if resized.is_error() then return resized.unwrap_error() end if
                        phase = phase + 1
                    end if
                    probing = 0
                    sleep_ms(40)
                _ -> continue
            end match
        end if
        if smoke and loaded and probing == 0 then
            if attempts >= 300 then return "Timed out waiting for Lambda, its bridge or native layout" end if
            let requested = probe(view, phase)
            if requested.is_error() then return requested.unwrap_error() end if
            probing = requested.unwrap().id
            attempts = attempts + 1
        end if
    end while
    return ""
end fn

fn run_host(host: nil.std.ui::Window, port: i64, smoke: bool) -> text
    let container = create_column(window_root(host))
    if container.is_error() then return container.unwrap_error() end if
    let slot = container.unwrap()
    let expanded = set_expansion(slot, true, true)
    if expanded.is_error() then return expanded.unwrap_error() end if
    let opened = mount_html(arg(0), slot)
    if opened.is_error() then return opened.unwrap_error() end if
    let view = opened.unwrap()
    let issue = run_view(host, slot, view, port, smoke)
    let closed = close_html(view)
    if issue != "" then return issue end if
    if closed.is_error() then return closed.unwrap_error() end if
    return ""
end fn

fn main() -> i32
    if arg_count() != 3 then return 2 end if
    let port = Convert.try_to_i64(arg(1)).unwrap_or(0)
    if port < 1 or port > 65535 or Convert.i64_to_text(port) != arg(1) then return 2 end if
    if arg(2) != "smoke" and arg(2) != "run" then return 2 end if
    let opened = nil.std.ui::create_window("Lambda", 1200, 780)
    if opened.is_error() then
        println(opened.unwrap_error())
        return 1
    end if
    let host = opened.unwrap()
    let issue = run_host(host, port, arg(2) == "smoke")
    let closed = nil.std.ui::close_window(host)
    if issue != "" then println(issue) end if
    if closed.is_error() then println(closed.unwrap_error()) end if
    if issue != "" or closed.is_error() then return 1 end if
    return 0
end fn
