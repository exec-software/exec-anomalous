# Host the server-backed edition of Antimatter in a single Dimension control.
# The launcher owns the server. This program owns only the view.
module oculus.lambda.web

import nil.std.core
import nil.std.system
import nil.std.threading
import nilwebview
import anomalous.html

# Probe the mounted Lambda document and a read-only call through its own
# origin. Returning from navigation alone cannot establish either one.
fn probe(view: html_control) -> Result<Operation, text>
    let script = "if (!document.querySelector('.lambda[data-lambda-theme]') || !window.lambda"
        + " || !window.lambda.document().root || !window.lambda.atoms().length) return false;"
        + "if (!window.__oculusCheck) { window.__oculusCheck='pending';"
        + "fetch('/api/bridge',{method:'POST',headers:{'Content-Type':'application/json'},"
        + "body:JSON.stringify({channel:'surface:get',args:[]})})"
        + ".then(r=>r.json()).then(v=>{window.__oculusCheck=v.ok && ['lambda','legacy'].includes(v.result)?'ok':'failed'})"
        + ".catch(()=>{window.__oculusCheck='failed'}); }"
        + "return window.__oculusCheck==='ok';"
    return evaluate_function(view.surface, script)
end fn

fn run_view(view: html_control, port: i64, smoke: bool) -> text
    let mut probing: i64 = 0
    let mut loaded = false
    let mut attempts: i32 = 0
    while true
        let answer = poll_html(view)
        if answer.is_error() then return answer.unwrap_error() end if
        let pending = answer.unwrap()
        if pending.is_none() then
            sleep_ms(8)
        else
            let event = pending.unwrap()
            match event.kind
                EventKind.Ready ->
                    let started = load_local(view, port, "/?surface=lambda")
                    if started.is_error() then return started.unwrap_error() end if
                    let shown = show_html(view)
                    if shown.is_error() then return shown.unwrap_error() end if
                EventKind.NavigationCompleted -> loaded = true
                EventKind.NavigationFailed -> return "Lambda navigation failed. " + event.detail
                EventKind.NavigationRequested -> println("Blocked an unrequested navigation")
                EventKind.InitializationFailed -> return "WebView initialization failed. " + event.detail
                EventKind.ProviderFailed -> return "WebView failed. " + event.detail
                EventKind.CloseRequested ->
                    if smoke then return "Closed before Lambda was ready" end if
                    return ""
                EventKind.ScriptFailed -> return "Lambda inspection failed. " + event.detail
                EventKind.ScriptCompleted ->
                    if probing == 0 or event.operation.is_none() then return "Unexpected script event" end if
                    let operation = event.operation.unwrap()
                    if operation.id != probing or operation.window.handle != view.surface.handle then
                        return "Mismatched inspection"
                    end if
                    if event.payload_json == "true" then
                        println("Lambda mounted and the same-origin bridge replied")
                        return ""
                    end if
                    probing = 0
                    sleep_ms(40)
                _ -> continue
            end match
        end if
        if smoke and loaded and probing == 0 then
            if attempts >= 300 then return "Timed out waiting for Lambda and its bridge" end if
            let requested = probe(view)
            if requested.is_error() then return requested.unwrap_error() end if
            probing = requested.unwrap().id
            attempts = attempts + 1
        end if
    end while
    return ""
end fn

fn main() -> i32
    if arg_count() != 3 then return 2 end if
    let port = Convert.try_to_i64(arg(1)).unwrap_or(0)
    if port < 1 or port > 65535 or Convert.i64_to_text(port) != arg(1) then return 2 end if
    if arg(2) != "smoke" and arg(2) != "run" then return 2 end if
    let opened = open_html(arg(0), "Lambda", 1200, 780)
    if opened.is_error() then
        println(opened.unwrap_error())
        return 1
    end if
    let view = opened.unwrap()
    let issue = run_view(view, port, arg(2) == "smoke")
    let closed = close_html(view)
    if issue != "" then println(issue) end if
    if closed.is_error() then println(closed.unwrap_error()) end if
    if issue != "" or closed.is_error() then return 1 end if
    return 0
end fn
