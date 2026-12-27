# Verify the same pixel rectangles the guest paints and commits.
module oculus.guest.card_smoke
import oculus.guest.card

fn exec_anomalous_oculus_card_test_limits() -> i64
    let mut i: i64 = 0
    while i <= 773 do
        let x = 8 + i
        let y = 56 + i % 427
        let original = exec_anomalous_oculus_card_bounds(x, y, 235, 230)
        let grown = exec_anomalous_oculus_card_resize(original, 1023, 767)
        if exec_anomalous_oculus_card_x(grown) != x or exec_anomalous_oculus_card_y(grown) != y then return 1 end if
        if exec_anomalous_oculus_card_width(grown) != 1016 - x or exec_anomalous_oculus_card_height(grown) != 712 - y then return 2 end if
        if exec_anomalous_oculus_card_resize(grown, -1023, -767) != original then return 3 end if
        if exec_anomalous_oculus_card_resize(original, 0, 0) != original then return 4 end if
        let pushed = exec_anomalous_oculus_card_move(grown, original, 1023, 767, 0)
        if pushed != grown then return 5 end if
        let raised = exec_anomalous_oculus_card_move(grown, original, -1023, -767, 0)
        if raised != exec_anomalous_oculus_card_bounds(8, 56, 1016 - x, 712 - y) then return 6 end if
        i = i + 1
    end while
    return 0
end fn

fn main() -> i64
    let check = exec_anomalous_oculus_card_test_limits()
    if check != 0 then return check end if
    let original = exec_anomalous_oculus_card_bounds(62, 195, 430, 398)
    let small = exec_anomalous_oculus_card_resize(original, -110, -88)
    if small != exec_anomalous_oculus_card_bounds(62, 195, 320, 310) then return 7 end if
    if exec_anomalous_oculus_card_resize(small, 10, 0) != exec_anomalous_oculus_card_bounds(62, 195, 330, 310) then return 8 end if
    if exec_anomalous_oculus_card_resize(small, 0, -10) != exec_anomalous_oculus_card_bounds(62, 195, 320, 300) then return 9 end if
    let peer = exec_anomalous_oculus_card_bounds(532, 195, 302, 240)
    # The alignment target depends on which of the two resized cards moves.
    if exec_anomalous_oculus_card_move(small, peer, 145, -11, 1) != exec_anomalous_oculus_card_bounds(212, 195, 320, 310) then return 10 end if
    if exec_anomalous_oculus_card_move(peer, small, -144, 9, 1) != exec_anomalous_oculus_card_bounds(382, 195, 302, 240) then return 11 end if
    let near = exec_anomalous_oculus_card_move(small, peer, 145, -11, 0)
    if near != exec_anomalous_oculus_card_bounds(207, 184, 320, 310) then return 12 end if
    if exec_anomalous_oculus_card_move(near, peer, 0, 0, 1) != near then return 13 end if
    return 0
end fn
