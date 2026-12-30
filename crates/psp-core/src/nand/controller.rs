use super::{
    image::{BLOCK_PAGES, NandImage, PAGE_DATA_SIZE, PAGE_SIZE, PAGES},
    page_ecc::page_ecc,
    word,
    work::{End, Work},
};
use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};
use std::collections::VecDeque;

pub(super) const DEVICE: &str = "NAND";

const CONTROL: u32 = 0x00;
const STATUS: u32 = 0x04;
const COMMAND: u32 = 0x08;
const ADDRESS: u32 = 0x0C;
const RESET: u32 = 0x14;
const DMA_ADDRESS: u32 = 0x20;
const DMA_CONTROL: u32 = 0x24;
const DMA_STATUS: u32 = 0x28;
const INTERRUPT: u32 = 0x38;
const UNKNOWN_200: u32 = 0x200;
const SERIAL_DATA: u32 = 0x300;

const CONTROL_ECC_BITS: u32 = 0x3_0000;
const MAKE_PAGE_ECC: u32 = 1 << 17;
const READY: u32 = 1 << 0;
const WRITE_ENABLE: u32 = 1 << 7;
const PAGE_SHIFT: u32 = 10;

const DMA_START: u32 = 1 << 0;
const DMA_READ: u32 = 0x301;
const DMA_WRITE: u32 = 0x303;
const INTERRUPT_LINE: u64 = 1 << 20;

/// The IPL and the driver of 1.50 write this value. Its function is not known.
const UNKNOWN_200_VALUE: u32 = 0x0B04_0205;

const COMMAND_READ_SPARE: u32 = 0x50;
const COMMAND_ERASE: u32 = 0x60;
const COMMAND_READ_STATUS: u32 = 0x70;
const COMMAND_READ_ID: u32 = 0x90;
const COMMAND_START_ERASE: u32 = 0xD0;
const COMMAND_RESET: u32 = 0xFF;
/// The write protection is `WRITE_ENABLE`, also in the status of the chip.
/// See docs/hardware/nand.md#status-of-the-chip
const CHIP_READY: u32 = 1 << 6;
const CHIP_ID: [u32; 2] = [0xEC, 0x75];

pub struct Controller {
    pub image: NandImage,
    /// The page buffer, the page ECC and the spare buffer.
    pub page: [u8; PAGE_SIZE],
    control: u32,
    write_enable: u32,
    command: u32,
    serial_data: VecDeque<u32>,
    erase_page: Option<u32>,
    dma_page: u32,
    dma_control: u32,
    interrupt_enable: u32,
    interrupt_events: u32,
    unknown_200: u32,
    work: Work,
}

impl Controller {
    pub fn new(image: NandImage) -> Self {
        Self {
            image,
            page: [0; PAGE_SIZE],
            control: 0,
            write_enable: 0,
            command: 0,
            serial_data: VecDeque::new(),
            erase_page: None,
            dma_page: 0,
            dma_control: 0,
            interrupt_enable: 0,
            interrupt_events: 0,
            unknown_200: 0,
            work: Work::default(),
        }
    }

    /// See docs/hardware/nand.md#loss-of-the-power
    pub fn lose_power(&mut self) -> Result<(), Fault> {
        if let Some(page) = self.work.page_to_change() {
            let what = "a loss of the power during a change that starts at page";
            return Err(unsupported(what, page));
        }
        let Self {
            image: _,
            page,
            control,
            write_enable,
            command,
            serial_data,
            erase_page,
            dma_page,
            dma_control,
            interrupt_enable,
            interrupt_events,
            unknown_200,
            work,
        } = self;
        *work = Work::default();
        *page = [0; PAGE_SIZE];
        serial_data.clear();
        *erase_page = None;
        for register in [
            control,
            write_enable,
            command,
            dma_page,
            dma_control,
            interrupt_enable,
            interrupt_events,
            unknown_200,
        ] {
            *register = 0;
        }
        Ok(())
    }

    fn start_command(&mut self, command: u32) -> Result<(), Fault> {
        if command != COMMAND_READ_STATUS {
            self.examine_ready("this command while the chip is busy:", command)?;
        }
        self.serial_data.clear();
        let erase_page = self.erase_page.take();
        match (command, erase_page) {
            (COMMAND_START_ERASE, Some(page)) => self.erase(page)?,
            (COMMAND_READ_STATUS, _) => self.serial_data.push_back(self.chip_status()),
            (COMMAND_RESET, _) => self.work = Work::reset(),
            (COMMAND_READ_SPARE | COMMAND_READ_ID | COMMAND_ERASE, _) => {}
            _ => return Err(unsupported("command", command)),
        }
        self.command = command;
        Ok(())
    }

    fn chip_status(&self) -> u32 {
        if self.work.is_active() {
            self.write_enable
        } else {
            CHIP_READY | self.write_enable
        }
    }

    fn set_address(&mut self, address: u32) -> Result<(), Fault> {
        self.examine_ready("an address while the chip is busy:", address)?;
        match (self.command, address) {
            (COMMAND_READ_ID, 0) => self.serial_data.extend(CHIP_ID),
            (COMMAND_ERASE, _) => self.erase_page = Some(first_page_of_block(address)?),
            (COMMAND_READ_SPARE, _) => {
                let spare = self.image.spare(page_number(address)?);
                self.serial_data
                    .extend((0..spare.len()).step_by(4).map(|at| word(spare, at)));
                self.work = Work::read_spare();
            }
            _ => return Err(unsupported("this address after the command", address)),
        }
        Ok(())
    }

    fn erase(&mut self, page: u32) -> Result<(), Fault> {
        self.examine_protection("an erase with write protection at page", page)?;
        self.image.erase_block(page);
        self.work = Work::erase_block(page);
        Ok(())
    }

    fn start_transfer(&mut self, value: u32) -> Result<(), Fault> {
        self.examine_ready("a transfer while the chip is busy:", value)?;
        match value {
            DMA_READ => self.work = Work::read_page(self.dma_page),
            DMA_WRITE => self.write_page()?,
            _ => return Err(unsupported("the DMA operation", value)),
        }
        self.dma_control = value;
        Ok(())
    }

    fn finish(&mut self, end: &End) {
        if let Some(page) = end.page_to_read {
            self.page.copy_from_slice(self.image.page(page));
        }
        self.dma_control &= !DMA_START;
        self.interrupt_events |= end.events;
    }

    /// The hardware holds the CPU until the spare data is ready. A device cannot do this, so
    /// the time is absent. See docs/hardware/nand.md#what-we-do-not-emulate
    fn read_serial_data(&mut self) -> Result<u32, Fault> {
        self.work.end_spare_read();
        self.serial_data
            .pop_front()
            .ok_or(unsupported("more serial data after command", self.command))
    }

    fn write_page(&mut self) -> Result<(), Fault> {
        self.examine_protection("a write with write protection at page", self.dma_page)?;
        if self.control & MAKE_PAGE_ECC != 0 {
            let ecc = page_ecc(&self.page[..PAGE_DATA_SIZE]);
            self.page[PAGE_DATA_SIZE..][..ecc.len()].copy_from_slice(&ecc);
        }
        self.image.program(self.dma_page, &self.page);
        self.work = Work::program_page(self.dma_page);
        Ok(())
    }

    fn examine_ready(&self, what: &'static str, value: u32) -> Result<(), Fault> {
        if self.work.is_active() {
            Err(unsupported(what, value))
        } else {
            Ok(())
        }
    }

    fn examine_protection(&self, what: &'static str, page: u32) -> Result<(), Fault> {
        if self.write_enable == 0 {
            Err(unsupported(what, page))
        } else {
            Ok(())
        }
    }

    fn set_interrupt(&mut self, value: u32) {
        self.interrupt_enable = value >> 8;
        self.interrupt_events &= !value;
    }
}

impl Device for Controller {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            CONTROL => Ok(self.control),
            STATUS if self.work.is_active() => Ok(self.write_enable),
            STATUS => Ok(READY | self.write_enable),
            DMA_ADDRESS => Ok(self.dma_page << PAGE_SHIFT),
            DMA_CONTROL => Ok(self.dma_control),
            // We do not examine the page ECC. See docs/hardware/nand.md#what-we-do-not-emulate
            DMA_STATUS => Ok(0),
            INTERRUPT => Ok(self.interrupt_enable << 8 | self.interrupt_events),
            UNKNOWN_200 => Ok(self.unknown_200),
            SERIAL_DATA => self.read_serial_data(),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            CONTROL => self.control = only(CONTROL_ECC_BITS, value, "the control value")?,
            STATUS => {
                self.write_enable =
                    only(READY | WRITE_ENABLE, value, "the status value")? & WRITE_ENABLE;
            }
            COMMAND => self.start_command(value)?,
            ADDRESS => self.set_address(value)?,
            RESET if value == 1 => {
                self.examine_ready("a controller reset while the chip is busy:", value)?;
                self.serial_data.clear();
            }
            RESET => return Err(unsupported("the reset value", value)),
            DMA_ADDRESS => self.dma_page = page_number(value)?,
            DMA_CONTROL => self.start_transfer(value)?,
            INTERRUPT => self.set_interrupt(only(0x303, value, "the interrupt value")?),
            UNKNOWN_200 if value == UNKNOWN_200_VALUE => self.unknown_200 = value,
            UNKNOWN_200 => return Err(unsupported("the value of register 0x200:", value)),
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn advance(&mut self, cycles: u32) {
        if let Some(end) = self.work.advance(cycles) {
            self.finish(&end);
        }
    }

    fn cycles_to_event(&self) -> Option<u64> {
        self.work.cycles_to_end()
    }

    fn interrupts(&self) -> u64 {
        if self.interrupt_events & self.interrupt_enable != 0 {
            INTERRUPT_LINE
        } else {
            0
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 2,
        };
        let Self {
            image,
            page,
            control,
            write_enable,
            command,
            serial_data,
            erase_page,
            dma_page,
            dma_control,
            interrupt_enable,
            interrupt_events,
            unknown_200,
            work,
        } = self;
        file.section(id, |section| {
            section.value(image)?;
            section.bytes(page)?;
            section.value(control)?;
            section.value(write_enable)?;
            section.value(command)?;
            // A program can ask for more data before it reads the first data.
            section.queue(serial_data, usize::MAX)?;
            section.value(erase_page)?;
            let is_block =
                erase_page.is_none_or(|page| page < PAGES && page.is_multiple_of(BLOCK_PAGES));
            section.check(is_block, "the block to erase")?;
            section.value(dma_page)?;
            section.check(*dma_page < PAGES, "the page of a transfer")?;
            section.value(dma_control)?;
            section.value(interrupt_enable)?;
            section.value(interrupt_events)?;
            section.value(unknown_200)?;
            section.value(work)
        })
    }
}

fn page_number(address: u32) -> Result<u32, Fault> {
    let page = address >> PAGE_SHIFT;
    if page < PAGES && page << PAGE_SHIFT == address {
        Ok(page)
    } else {
        Err(unsupported("the page address", address))
    }
}

fn first_page_of_block(address: u32) -> Result<u32, Fault> {
    let page = page_number(address)?;
    if page.is_multiple_of(BLOCK_PAGES) {
        Ok(page)
    } else {
        Err(unsupported("an erase that starts at page", page))
    }
}

/// Refuse a value that has a bit that we do not know.
fn only(bits: u32, value: u32, what: &'static str) -> Result<u32, Fault> {
    if value & !bits == 0 {
        Ok(value)
    } else {
        Err(unsupported(what, value))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
