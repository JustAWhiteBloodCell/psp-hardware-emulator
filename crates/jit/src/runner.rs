//! Finds the frequent blocks, keeps their machine code and runs it.

use crate::{
    block::Block,
    compiler::{Compiler, Enter, Start},
    context::{Context, RAM_SIZE, TARGETS, Target, exit, target_index},
    host::{self, Unavailable, examine_processor},
    links::{Link, Links},
};
use cranelift_module::{FuncId, ModuleError};
use psp_core::{
    address::VirtAddr,
    cpu::{Guest, Translator, load},
    memory::RemovedCode,
};

const PAGE_SIZE: usize = 1 << 12;
/// An entry with this bit is the number of a block. If not, it is the count of its runs.
const HAS_CODE: u32 = 1 << 31;
/// A block that cannot have machine code.
const NEVER: u32 = HAS_CODE - 1;
/// A translation of many blocks uses fewer pages of the host.
const MOST_REQUESTS: usize = 32;
/// The runner removes all code when it is larger than this. The arena is four times as large.
const MOST_CODE: usize = 64 << 20;

struct Ready {
    code: *const u8,
    pc: u32,
    /// The places that continue directly in this block.
    links: Vec<Link>,
}

/// What the machine code did. This is not state of the console.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub blocks: u64,
    /// The blocks that Cranelift refused.
    pub failures: u64,
    /// The blocks whose code changed.
    pub removed: u64,
    /// The times that the memory for the code was full.
    pub restarts: u64,
    /// The bytes of machine code now, also of the removed blocks.
    pub code_bytes: u64,
    /// The starts of machine code by the emulator.
    pub starts: u64,
    pub instructions: u64,
}

/// The kernel and the user mode have different code for the same address.
struct Blocks {
    /// One entry for each word of the main RAM. The host gives memory only for the used part.
    entries: Vec<u32>,
    targets: Vec<Target>,
}

struct Request {
    pc: u32,
    is_kernel: bool,
}

pub struct Runner {
    compiler: Compiler,
    enter: Enter,
    links: Links,
    /// The runs of a block before its translation.
    least_runs: u32,
    /// The bytes of machine code before a restart.
    most_code: usize,
    /// The host refused memory for more code, so there are no new translations.
    is_full: bool,
    /// Makes the compiler of a restart.
    next: fn() -> Result<Start, Unavailable>,
    /// For the user mode and for the kernel.
    modes: [Blocks; 2],
    ready: Vec<Ready>,
    requests: Vec<Request>,
    counts: Counts,
    report: Option<fn(Counts)>,
    warn: Option<fn(&str)>,
}

impl Runner {
    /// A smaller number makes more code that the program does not use again. See
    /// docs/jit.md#translation
    pub const USUAL_RUNS: u32 = 1000;

    /// With `least_runs` of 0, each block has machine code from its first run. This is for tests.
    pub fn new(least_runs: u32) -> Result<Self, Unavailable> {
        Self::with_compiler(least_runs, Compiler::start)
    }

    /// For the tests: the machine code is for a processor without AVX. There, some instructions
    /// need an address that is a multiple of 16.
    pub fn without_avx(least_runs: u32) -> Result<Self, Unavailable> {
        Self::with_compiler(least_runs, Compiler::start_without_avx)
    }

    /// For the tests: the host gives no memory after the first translation.
    pub fn with_refused_memory(least_runs: u32) -> Result<Self, Unavailable> {
        Self::with_compiler(least_runs, Compiler::start_with_refused_memory)
    }

    /// For the tests: the host does not make code executable after the first translation.
    pub fn with_refused_code(least_runs: u32) -> Result<Self, Unavailable> {
        Self::with_compiler(least_runs, Compiler::start_with_refused_code)
    }

    fn with_compiler(
        least_runs: u32,
        start: fn() -> Result<Start, Unavailable>,
    ) -> Result<Self, Unavailable> {
        examine_processor(std::env::consts::ARCH)?;
        let (compiler, enter, back) = start()?;
        Ok(Self {
            compiler,
            enter,
            links: Links::new(back),
            least_runs,
            most_code: MOST_CODE,
            is_full: false,
            next: start,
            modes: [(); 2].map(|()| Blocks::new()),
            ready: Vec::new(),
            requests: Vec::new(),
            counts: Counts::default(),
            report: None,
            warn: None,
        })
    }

    /// Calls `warn` with a text for the user.
    #[must_use]
    pub fn with_warning(mut self, warn: fn(&str)) -> Self {
        self.warn = Some(warn);
        self
    }

    /// For the tests: the host refuses the memory for each restart.
    #[must_use]
    pub fn with_refused_restarts(mut self) -> Self {
        self.next = || host::start(|| -> Result<_, String> { panic!("a part of the test") });
        self
    }

    /// The limit is not exact: the code of one translation can be over it.
    #[must_use]
    pub fn with_most_code(mut self, bytes: usize) -> Self {
        self.most_code = bytes;
        self
    }

    /// Calls `report` with the counts at the end.
    #[must_use]
    pub fn with_report(mut self, report: fn(Counts)) -> Self {
        self.report = Some(report);
        self
    }

    /// The code of the block at this address, if there is some. This counts the run.
    fn find(&mut self, guest: &mut Guest<'_>, pc: u32) -> Option<usize> {
        let is_kernel = guest.mode.is_kernel;
        let word = word_of(pc, is_kernel)?;
        let entry = &mut self.modes[usize::from(is_kernel)].entries[word];
        if *entry & HAS_CODE == 0 {
            if *entry == NEVER {
                return None;
            }
            *entry += 1;
            let runs = *entry;
            if runs < self.least_runs {
                return None;
            }
            self.request(guest, pc, runs);
        }
        self.block_at(pc, is_kernel)
    }

    fn block_at(&self, pc: u32, is_kernel: bool) -> Option<usize> {
        let entry = self.modes[usize::from(is_kernel)].entries[word_of(pc, is_kernel)?];
        if entry & HAS_CODE == 0 || entry == NEVER {
            return None;
        }
        let block = (entry & !HAS_CODE) as usize;
        (self.ready[block].pc == pc).then_some(block)
    }

    /// The other requests wait for more of them, or for more runs of one of them.
    #[cold]
    fn request(&mut self, guest: &mut Guest<'_>, pc: u32, runs: u32) {
        if self.is_full {
            return;
        }
        if runs <= self.least_runs.max(1) {
            let is_kernel = guest.mode.is_kernel;
            self.requests.push(Request { pc, is_kernel });
        }
        let is_urgent = runs >= self.least_runs.saturating_mul(2);
        if is_urgent || self.requests.len() >= MOST_REQUESTS {
            self.translate(guest);
        }
    }

    fn translate(&mut self, guest: &mut Guest<'_>) {
        let mut new = Vec::new();
        let mut is_refused = false;
        for request in std::mem::take(&mut self.requests) {
            let Request { pc, is_kernel } = request;
            let Some(word) = word_of(pc, is_kernel) else {
                continue;
            };
            let block = Block::new(pc, |at| load(guest.memory, VirtAddr(at), 4, is_kernel));
            let code = (block.size() != 0)
                .then(|| self.compiler.translate(&block, is_kernel, &mut self.links));
            let entries = &mut self.modes[usize::from(is_kernel)].entries;
            match code {
                Some(Ok(code)) => {
                    guest
                        .memory
                        .keep_machine_code(4 * word, block.instructions.len());
                    new.push((code, request, word));
                }
                Some(Err(error)) => {
                    is_refused |= matches!(*error, ModuleError::Allocation { .. });
                    self.counts.failures += 1;
                    entries[word] = NEVER;
                }
                None => entries[word] = NEVER,
            }
        }
        if self.compiler.finish().is_ok() {
            for block in new {
                self.keep(block);
            }
        } else {
            is_refused = true;
        }
        if is_refused {
            self.stop_translations(&Unavailable::memory());
        }
        self.counts.code_bytes = self.compiler.size() as u64;
    }

    fn keep(&mut self, (code, request, word): (FuncId, Request, usize)) {
        let entries = &mut self.modes[usize::from(request.is_kernel)].entries;
        entries[word] = self.ready.len() as u32 | HAS_CODE;
        self.ready.push(Ready {
            code: self.compiler.code(code),
            pc: request.pc,
            links: Vec::new(),
        });
        self.counts.blocks += 1;
    }

    #[cold]
    fn remove_old_code(&mut self, removed: &RemovedCode) {
        match removed {
            RemovedCode::All => (0..RAM_SIZE / PAGE_SIZE).for_each(|page| self.remove_page(page)),
            RemovedCode::Pages(pages) => {
                for page in pages {
                    self.remove_page(usize::from(*page));
                }
            }
        }
    }

    /// Removes all machine code, also the code that no block uses. The frequent blocks get new code
    /// after some runs. If the host has no memory for a second arena, the old code stays in use, and
    /// new blocks stay in the interpreter.
    #[cold]
    fn restart(&mut self) {
        let (compiler, enter, back) = match (self.next)() {
            Ok(start) => start,
            Err(reason) => return self.stop_translations(&reason),
        };
        self.enter = enter;
        self.links = Links::new(back);
        self.modes = [(); 2].map(|()| Blocks::new());
        self.ready.clear();
        self.requests.clear();
        self.compiler = compiler;
        self.counts.restarts += 1;
    }

    fn stop_translations(&mut self, reason: &Unavailable) {
        self.is_full = true;
        self.requests.clear();
        if let Some(warn) = self.warn {
            warn(&format!(
                "{reason} for more machine code. The old code stays in use, and new blocks use the \
                 interpreter"
            ));
        }
    }

    /// Also the counts start again.
    fn remove_page(&mut self, page: usize) {
        const WORDS: usize = PAGE_SIZE / 4;
        for Blocks { entries, targets } in &mut self.modes {
            for entry in &mut entries[page * WORDS..][..WORDS] {
                if *entry == 0 {
                    continue;
                }
                let old = std::mem::take(entry);
                if old & HAS_CODE == 0 {
                    continue;
                }
                let block = &mut self.ready[(old & !HAS_CODE) as usize];
                for link in block.links.drain(..) {
                    self.links.disconnect(link);
                }
                let target = &mut targets[target_index(block.pc)];
                if target.pc == block.pc {
                    *target = Target::EMPTY;
                }
                self.counts.removed += 1;
            }
        }
    }

    /// The next jump to this block does not come back to the emulator.
    fn connect(&mut self, block: usize, last_exit: u64, is_kernel: bool) {
        let Ready { code, pc, links } = &mut self.ready[block];
        if last_exit == exit::FIND {
            self.modes[usize::from(is_kernel)].targets[target_index(*pc)] = Target {
                pc: *pc,
                code: *code,
            };
        } else if last_exit != exit::INTERPRET {
            let link = Link::from_exit(last_exit);
            self.links.connect(link, *code);
            links.push(link);
        }
    }
}

impl Translator for Runner {
    fn run(&mut self, guest: &mut Guest<'_>) -> u32 {
        debug_assert!(host::has_usual_numbers());
        let is_kernel = guest.mode.is_kernel;
        let limit = guest.limit;
        let mut remaining = limit;
        let mut last_exit = exit::INTERPRET;
        loop {
            if self.compiler.size() > self.most_code && !self.is_full {
                self.restart();
                last_exit = exit::INTERPRET;
            }
            if guest.memory.has_removed_code() {
                let removed = guest.memory.take_removed_code();
                self.remove_old_code(&removed);
                last_exit = exit::INTERPRET;
            }
            let Some(block) = self.find(guest, guest.pc.0) else {
                break;
            };
            self.connect(block, last_exit, is_kernel);
            let targets = self.modes[usize::from(is_kernel)].targets.as_ptr();
            guest.limit = remaining;
            let Some(mut context) = Context::new(guest, targets) else {
                break;
            };
            let (code, pc) = (self.ready[block].code, guest.pc.0);
            // SAFETY: `enter` has these arguments, and `code` is a complete block. `guest` has the
            // only borrow of all parts of the context during the call.
            unsafe { (self.enter)(&raw mut context, code, remaining, pc) };
            self.counts.starts += 1;
            remaining = context.remaining;
            guest.pc = VirtAddr(context.pc);
            last_exit = context.exit;
            if last_exit == exit::INTERPRET || remaining == 0 {
                break;
            }
        }
        let done = limit - remaining;
        self.counts.instructions += u64::from(done);
        done
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if let Some(report) = self.report {
            report(self.counts);
        }
    }
}

impl Blocks {
    fn new() -> Self {
        Self {
            entries: vec![0; RAM_SIZE / 4],
            targets: vec![Target::EMPTY; TARGETS],
        }
    }
}

/// The word of the main RAM at this address of the guest.
fn word_of(pc: u32, is_kernel: bool) -> Option<usize> {
    const MAIN_RAM: u32 = 0x0800_0000;
    let is_permitted = pc & 3 == 0 && (is_kernel || pc < 0x8000_0000);
    let offset = (pc & 0x1FFF_FFFF).wrapping_sub(MAIN_RAM) as usize;
    (is_permitted && offset < RAM_SIZE).then_some(offset / 4)
}

#[cfg(test)]
mod tests {
    use super::word_of;

    /// The interpreter gives the exception. A block for this address would take the entry of the
    /// permitted address of the same word.
    #[test]
    fn user_mode_has_no_blocks_at_kernel_addresses() {
        for kernel in [0x8800_0100, 0xA800_0100] {
            assert_eq!(word_of(kernel, false), None);
            assert_eq!(word_of(kernel, true), Some(0x40));
        }
        assert_eq!(word_of(0x0800_0100, false), Some(0x40));
    }
}
