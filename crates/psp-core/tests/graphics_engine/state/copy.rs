use super::*;

#[test]
fn a_copy_has_two_areas() {
    let engine = state(&[
        (0xB2, 0x40_0000),
        (0xB3, 0x08_0200),
        (0xB4, 0x08_8000),
        (0xB5, 0x04_0100),
        (0xEB, pair(1, 2)),
        (0xEC, pair(3, 4)),
        (0xEE, pair(479, 271)),
    ]);
    let area = |address, stride, x, y| CopyArea {
        address: PhysAddr(address),
        stride,
        x,
        y,
    };
    let copy = Copy {
        source: area(0x0840_0000, 512, 1, 2),
        destination: area(0x0408_8000, 256, 3, 4),
        width: 480,
        height: 272,
    };
    assert_eq!(engine.state().copy(), copy);
}
