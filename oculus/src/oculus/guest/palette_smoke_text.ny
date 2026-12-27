# Strict VM substitute for draw.ny. Match the guest's bounded literal
# reader for the ASCII catalogue without linking the framebuffer adapter.
module oculus.guest.draw

@intrinsic("text.byte_at")
fn byte_at(value: text, index: i64) -> i64

pub fn exec_anomalous_oculus_text_octet(value: text, index: i64) -> i64
    if index < 0 or index >= 96 then return 0 end if
    if byte_at(value, 96) >= 0 then return 0 end if
    let code = byte_at(value, index)
    if code < 0 then return 0 end if
    return code
end fn
