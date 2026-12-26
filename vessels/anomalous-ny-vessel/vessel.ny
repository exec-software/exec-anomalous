module anomalous_ny_vessel

import anomalous.vessel_reply
import oculus.lattice.stage_edges

# A Ny vessel that issues its own rites, and now hears an answer to one.
#
# The console write and the input read are symbols the Anomalous half of this
# vessel defines and Ny declares with @interop("host"). Nothing of the rite ABI
# is in Ny: it sees a function that takes text and returns a count, and one
# that takes nothing and returns text. That is the whole point -- the ABI is
# ours and unstable, so what the toolchain supplies is the ability to reach it,
# not bindings to it.
#
# The vessel composes its message rather than naming a constant, because
# composition is what needs the allocator the host installed, and the bytes
# land in the host's region. It then reads the rite's result back and only
# speaks a second time if the first write committed what it sent, so the
# vessel is acting on the ABI rather than merely crossing it.
#
# Ny reads a line it could not have contained, then calls a Matrix paragraph
# to compose the answer in the same region. Ny submits that answer as a rite.
#
# One run of this vessel is meant to fail. The host asks for it through a cell
# rather than a rite, and the vessel answers by exhausting the region on
# purpose, so what Ny does when an allocation cannot be satisfied is something
# the kernel observes rather than something a comment claims.

@interop("host")
fn anomalous_rite_console_write(message: text) -> i64
end fn

@interop("host")
fn anomalous_rite_input_read() -> text
end fn

# Drawing. A rectangle and one colour to fill it with, which is a damage
# region -- what oculus.lattice.present computes and oculus.lattice.painting
# cuts into pieces this rite will accept.
#
# The colour is 0x00RRGGBB. Filling rather than taking a buffer of pixels is a
# limit with a reason: only i64 and text have ever crossed @interop here, and a
# pixel buffer means an array ABI that does not exist yet. Ny has no idiomatic
# way to build arbitrary bytes as a text either, so an entry taking pixels that
# way would have been unreachable from Ny while looking reachable -- which is
# the failure this tree keeps finding. A flat fill is narrower and is what most
# repaints are anyway: a cleared pane, a background, flat chrome.
#
# Answers the number of pixel bytes drawn, or -1 if the request was malformed.
@interop("host")
fn anomalous_rite_display_fill(x: i64, y: i64, width: i64, height: i64, colour: i64) -> i64
end fn

# The vessel gives up the processor in the middle of its own work. Whether
# anything else ran while it was away is not observable from here, which is
# the point: everything Ny holds has to be exactly as it left it, and the
# composition after the call is what shows that it was.
@interop("host")
fn anomalous_rite_yield() -> i64
end fn

# Not a rite: the host writes a cell before the vessel runs and this reads it.
# It is how one image can be asked for the run that is meant to fail.
@interop("host")
fn anomalous_vessel_mode() -> i64
end fn

# The first link. Asks for an export port on an endpoint, carrying a
# classification, and gets a reference back or -1 if the kernel refused.
#
# The vessel cannot decide whether it may. The exposure this is checked
# against says the minimum every port of this program must carry and was
# written by somebody else, so asking for a quieter port than the program was
# admitted for is refused. Ny sees the refusal as a value and can act on it,
# which is the whole reason the stub returns one instead of faulting.
@interop("host")
fn anomalous_rite_port_declare(endpoint_slot: i64, tags: i64) -> i64
end fn

# The third link. The value leaves by the port declared above, and there is no
# classification argument because there is nowhere to put one: the kernel reads
# the label off the port's own declaration. Returns 1 if it crossed.
@interop("host")
fn anomalous_rite_endpoint_send(bond_slot: i64, value: text) -> i64
end fn

# A receive needs an explicit purpose. The host returns empty text only
# for a denied request. A successful delivery is nonempty and borrowed
# until the next receive.
@interop("host")
fn anomalous_rite_endpoint_receive(endpoint_slot: i64, purpose: i64) -> text
end fn

# Pure comparison of two bounded texts in the vessel. Plain Ny text
# equality currently lowers to libc strcmp even in freestanding mode.
@interop("host")
fn anomalous_vessel_text_equal(left: text, right: text) -> i64
end fn

let* vessel_message: text = ""
let* vessel_scratch: text = ""

fn main() -> i64
    let mode: i64 = anomalous_vessel_mode()
    if mode == 3 then
        # Draw the middle of three columns on a stage shifted left by 11.
        # Use the same Matrix edges as Oculus. Rounding to the nearest pixel
        # or truncating the width separately changes the patch the kernel sees.
        let left: i64 = stage_edge(-11, 47, 3, 1)
        let right: i64 = stage_edge(-11, 47, 3, 2)
        let drawn: i64 = anomalous_rite_display_fill(left, 7, right - left, 3, 3368652)
        # 16 * 3 pixels at three bytes each. Checked here so the answer is
        # something the vessel observed, not something the host asserts about
        # itself.
        if drawn != 144 then
            return 30
        end if
        # A rectangle with no area is refused, and the refusal is a value.
        # Asked for after the good call, so a vessel that cannot draw at all
        # fails on the line above rather than passing this one by accident.
        let refused: i64 = anomalous_rite_display_fill(0, 0, 0, 1, 0)
        if refused != -1 then
            return 31
        end if
        return 44
    end if
    if mode == 1 then
        # The run the host asked to fail. Concatenating without bound is the
        # one failure a vessel can reach deliberately: the region it was given
        # runs out, the allocation returns nothing, and the runtime's failure
        # hook takes it from there. Nothing below this line executes.
        let seed: text = "0123456789"
        vessel_scratch = seed
        let mut index: i64 = 0
        while index < 400 do
            vessel_scratch = vessel_scratch + seed
            index = index + 1
        end while
        return 1
    end if
    if mode == 2 then
        # The run that walks the links (ADR 0176). The host admitted this
        # program as handling classification 1 and bonded its port's endpoint
        # to a destination before the vessel was entered, because admitting,
        # bonding and ruling are decisions a program may not make about itself
        # and no person's surface exists yet to make them.
        #
        # Under-declaring first, on purpose. The program was admitted as
        # handling something and asks for a port carrying nothing, which is
        # exactly how a classification would be laundered if link 1 were not
        # there. Ny checks that it was refused, so the refusal is a thing this
        # vessel observed rather than a thing a comment claims.
        let laundered: i64 = anomalous_rite_port_declare(1, 0)
        if laundered != -1 then
            return 20
        end if
        # And now honestly.
        let port: i64 = anomalous_rite_port_declare(1, 1)
        if port != 0 then
            return 21
        end if
        let offered: text = "hello"
        let crossed: i64 = anomalous_rite_endpoint_send(0, offered)
        if crossed != 1 then
            return 22
        end if
        # A wrong purpose must leave the value queued. Check the refusal
        # before the second receive reuses its storage, then compare every
        # delivered byte with what this program actually sent.
        let rejected: text = anomalous_rite_endpoint_receive(0, 99)
        if anomalous_vessel_text_equal(rejected, "") != 1 then
            return 23
        end if
        let delivered: text = anomalous_rite_endpoint_receive(0, 7)
        if anomalous_vessel_text_equal(delivered, offered) != 1 then
            return 24
        end if
        return 43
    end if
    let subject: text = "Anomalous"
    let predicate: text = " vessel speaks through a rite"
    vessel_message = subject + predicate
    let written: i64 = anomalous_rite_console_write(vessel_message)
    if written != 38 then
        return 9
    end if
    let confirmation: text = "ny saw the rite succeed"
    let echoed: i64 = anomalous_rite_console_write(confirmation)
    if echoed != 23 then
        return 8
    end if
    let heard: text = anomalous_rite_input_read()
    # Hold the delivered pointer across the yield and pass it to Matrix only
    # after Ny resumes.
    let yields: i64 = anomalous_rite_yield()
    if yields != 1 then
        return 6
    end if
    let answer: text = anomalous.vessel_reply::reply(heard)
    let spoken: i64 = anomalous_rite_console_write(answer)
    if spoken != 21 then
        return 7
    end if
    return 42
end fn
