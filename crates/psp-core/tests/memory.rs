use psp_core::{address::PhysAddr, fault::Fault, memory::Memory};

fn memory() -> Memory {
    let mut rom = [0; 0x1000];
    rom[0] = 0xAB;
    Memory::new(rom)
}

#[test]
fn each_region_keeps_data_at_its_two_ends() {
    let regions = [
        (0x0001_0000, 0x4000),
        (0x0400_0000, 0x20_0000),
        (0x0800_0000, 0x200_0000),
        (0x1FD0_0000, 0x1000),
    ];
    for (base, size) in regions {
        let mut memory = memory();
        for at in [PhysAddr(base), PhysAddr(base + size - 4)] {
            memory.write(at, [1, 2, 3, 4]).unwrap();
            assert_eq!(memory.read(at), Ok([1, 2, 3, 4]), "{at}");
        }
        let end = PhysAddr(base + size);
        assert_eq!(memory.read::<4>(end), Err(Fault::Unmapped(end)));
    }
}

#[test]
fn the_boot_rom_is_read_only() {
    let mut memory = memory();
    let at = PhysAddr(0x1FC0_0000);
    assert_eq!(memory.read(at), Ok([0xAB]));
    assert_eq!(memory.write(at, [0]), Err(Fault::ReadOnly(at)));
}

#[test]
fn an_access_must_be_aligned() {
    let at = PhysAddr(0x0800_0002);
    assert_eq!(memory().read::<4>(at), Err(Fault::Unaligned(at)));
    assert_eq!(memory().read::<2>(at), Ok([0, 0]));
}

#[test]
fn a_reset_puts_the_block_buffer_at_the_reset_vector() {
    let mut memory = memory();
    let (rom, buffer) = (PhysAddr(0x1FC0_0000), PhysAddr(0x1FD0_0000));
    memory.write(buffer, [7]).unwrap();
    memory.hide_boot_rom();
    assert_eq!(memory.read(rom), Ok([7]));
    assert_eq!(memory.write(rom, [8]), Ok(()));
    assert_eq!(memory.read::<1>(buffer), Err(Fault::Unmapped(buffer)));
}

#[test]
fn a_slice_stays_in_one_region() {
    let mut memory = memory();
    let at = PhysAddr(0x1FD0_0FF0);
    memory.slice_mut(at, 16).unwrap().fill(9);
    assert_eq!(memory.slice(at, 16), Ok(&[9; 16][..]));
    assert_eq!(memory.slice(at, 17), Err(Fault::Unmapped(at)));
}
