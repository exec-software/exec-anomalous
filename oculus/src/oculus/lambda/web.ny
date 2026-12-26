# Host the server-backed edition of Antimatter in a single Dimension control.
# The launcher owns the server. The NIL UI window owns the browser slot.
module oculus.lambda.web

import nil.std.core
import nil.std.system
import nil.std.threading
import nil.std.ui
import nilwebview
import anomalous.html

# Only the isolated smoke enters this probe. Agnes is a caller-supplied
# actor label. The real harness decides and records both operations.
fn note_probe(view: html_control, phase: i32) -> Result<Operation, text>
    # Fresh profiles may cover the editor with first-run dialogs. Use only
    # their ordinary skip buttons and wait for the app to dismiss them.
    let guard = "const test=window.__oculusSize;"
        + "if (test.root!==document.querySelector('.lambda[data-lambda-theme]')) throw Error('Lambda remounted');"
        + "for (const [title,label] of [['setup-title','Skip setup'],['hag-welcome-title','Keep current setup']]) {"
        + "const dialog=document.querySelector('[role=dialog][aria-modal=true][aria-labelledby='+title+']');"
        + "if (!dialog) continue;const skip=[...dialog.querySelectorAll('button')].find(b=>b.textContent===label);"
        + "if (skip && !skip.disabled && !test[title]) {test[title]=true;skip.click();}return false;}"
    if phase == 3 then
        let place = guard
            + "const agent=window.lambda.as({kind:'agent',id:'agnes'}), before=agent.inspect();"
            + "const root=before.lattice.root, id='oculus-agnes-'+crypto.randomUUID(), atom=id+'-text';"
            + "const tag='Agnes smoke '+id, original=JSON.stringify(root);"
            + "const card=()=>test.root.querySelector('[data-lam-card-frame='+id+']');"
            + "if (test.note || root.kind!=='field' || !window.lambda.atoms().some(a=>a.id==='lambda.note')"
            + " || JSON.stringify(before.lattice).includes(id) || card()) throw Error('Expected a new note on a field');"
            + "const submit=op=>{const previous=agent.ledger().at(-1), result=agent.apply(op), entry=agent.ledger().at(-1);"
            + "if (!result.ok || !result.verdict.allowed || !entry || entry===previous || !entry.verdict.allowed"
            + " || entry.request.operation!=='lattice.'+op.kind || entry.request.consequence!=='arrangement'"
            + " || entry.request.actor.kind!=='agent' || entry.request.actor.id!=='agnes'"
            + " || entry.request.actor.attended!==false) throw Error('Missing Agnes decision for '+op.kind);};"
            + "submit({kind:'place-molecule',cell:root.id,at:{x:0.32,y:0.30,width:0.36,height:0.24},"
            + "molecule:{id,title:'Agnes smoke',atoms:[{id:atom,atom:'lambda.note',props:{text:tag}}]}});"
            + "test.note={agent,id,atom,tag,card,revision:before.revision,original,attempts:0,"
            + "remove:()=>submit({kind:'remove-molecule',molecule:id})};return true;"
        return evaluate_function(view.surface, place)
    end if
    # React can commit after inspect() already sees a predicted change.
    # Wait for the real field to be visible at its own centre before removal.
    let inspect = guard + "const n=test.note, state=n.agent.inspect(), card=n.card();"
    if phase == 4 then
        let shown = inspect
            + "const item=state.atoms.find(a=>a.instance===n.atom);"
            + "if (state.revision!==n.revision+1 || !item || item.atom!=='lambda.note' || item.molecule!==n.id"
            + " || item.props.text!==n.tag || !state.lattice.root.placements.some(p=>p.molecule.id===n.id"
            + " && p.molecule.atoms.length===1)) throw Error('Agnes note inspection mismatch');"
            + "const wait=why=>{if (++n.attempts>100) throw Error('Agnes note '+why);return false;};"
            + "const field=card?.querySelector('textarea');if (!field) return wait('editor did not mount');"
            + "if (field.value!==n.tag) return wait('text did not match');"
            + "const r=field.getBoundingClientRect();if (!r.width || !r.height"
            + " || document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)!==field) return wait('editor was covered');"
            + "for (let p=field;p;p=p.parentElement) if (Number(getComputedStyle(p).opacity)===0) return wait('editor was hidden');"
            + "n.remove();return true;"
        return evaluate_function(view.surface, shown)
    end if
    let gone = inspect
        + "if (state.revision!==n.revision+2 || state.atoms.some(a=>a.instance===n.atom)"
        + " || state.molecules.some(m=>m.id===n.id) || JSON.stringify(state.lattice.root)!==n.original)"
        + " throw Error('Agnes removal did not restore the original field');"
        + "if (card) return false;delete test.note;return true;"
    return evaluate_function(view.surface, gone)
end fn

# Probe the mounted Lambda document and a read-only call through its own
# origin. Returning from navigation alone cannot establish either one.
fn probe(view: html_control, phase: i32) -> Result<Operation, text>
    if phase >= 3 then return note_probe(view, phase) end if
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
                        if phase == 5 then
                            println("Agnes removed the note and the original Lambda field returned")
                            return ""
                        else if phase == 4 then
                            println("Agnes placed a note matching both inspection and the visible editor")
                        else if phase == 2 then
                            println("Lambda resized in its native slot and retained the same document")
                        else if phase < 2 then
                            let mut margin: i64 = 0
                            if phase == 0 then
                                println("Lambda mounted and the same-origin bridge replied")
                                margin = 24
                            end if
                            let resized = set_margin(slot, margin)
                            if resized.is_error() then return resized.unwrap_error() end if
                        end if
                        phase = phase + 1
                    end if
                    probing = 0
                    sleep_ms(40)
                _ -> continue
            end match
        end if
        if smoke and loaded and probing == 0 then
            if attempts >= 300 then
                if phase >= 3 then return "Timed out waiting for the Agnes note editor or its removal" end if
                return "Timed out waiting for Lambda, its bridge or native layout"
            end if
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
