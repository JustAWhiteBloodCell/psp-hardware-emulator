use crate::address::{PhysAddr, VirtAddr};

const PHYSICAL_MASK: u32 = 0x1FFF_FFFF;

/// See docs/hardware/cpu.md#address-segments
pub(super) fn translate(at: VirtAddr) -> Option<PhysAddr> {
    let is_known = matches!(at.0 >> 28, 0x0 | 0x1 | 0x4 | 0x5 | 0x8..=0xB);
    is_known.then_some(PhysAddr(at.0 & PHYSICAL_MASK))
}

/// User mode cannot use the high half of the addresses.
pub(super) fn is_kernel_only(at: VirtAddr) -> bool {
    at.0 >= 0x8000_0000
}
