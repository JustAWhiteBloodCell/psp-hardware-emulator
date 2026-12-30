//! Gives a block to Cranelift, and keeps the machine code.

use crate::{
    arena::{Arena, Refusal},
    block::Block,
    context::{self, Context},
    emitter::{Emitter, Signatures},
    host::{self, Unavailable},
    links::Links,
};
use cranelift_codegen::{
    Context as Function,
    ir::{
        self, AbiParam, InstBuilder, MemFlagsData, Signature,
        types::{I32, I64},
    },
    isa::{CallConv, OwnedTargetIsa},
    settings::{self, Configurable},
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Module, ModuleError, default_libcall_names};
use std::mem::{ManuallyDrop, offset_of};

/// The usual size. With a larger page, `size` is too small, and the arena has space for this.
const HOST_PAGE: usize = 4096;

/// Starts a block. The arguments are the context, the code, the limit and the program counter.
pub type Enter = unsafe extern "C" fn(*mut Context, *const u8, u32, u32);

/// Also the code that starts a block, and the code that goes back to the emulator.
pub type Start = (Compiler, Enter, *const u8);

pub struct Compiler {
    module: ManuallyDrop<JITModule>,
    function: Function,
    functions: FunctionBuilderContext,
    /// The bytes of all code, with the unused ends of the pages.
    size: usize,
}

impl Compiler {
    pub fn start() -> Result<Start, Unavailable> {
        Self::start_with(&[], None)
    }

    /// For the tests, because each new computer has AVX.
    pub fn start_without_avx() -> Result<Start, Unavailable> {
        Self::start_with(&["has_avx", "has_avx2", "has_fma"], None)
    }

    /// For the tests.
    pub fn start_with_refused_memory() -> Result<Start, Unavailable> {
        Self::start_with(&[], Some(Refusal::Memory))
    }

    /// For the tests.
    pub fn start_with_refused_code() -> Result<Start, Unavailable> {
        Self::start_with(&[], Some(Refusal::ExecutableCode))
    }

    /// The code does not use these features of the processor.
    fn start_with(unused: &[&str], refusal: Option<Refusal>) -> Result<Start, Unavailable> {
        host::start(|| {
            let mut compiler = Self::new(processor(unused)?, Arena::new(refusal)?);
            let entrance = compiler.entrance();
            let (enter, back) = entrance.map_err(|error| error.to_string())?;
            Ok::<_, String>((compiler, enter, back))
        })
    }

    fn new(processor: OwnedTargetIsa, arena: Arena) -> Self {
        let mut builder = JITBuilder::with_isa(processor, default_libcall_names());
        builder.memory_provider(Box::new(arena));
        let module = JITModule::new(builder);
        Self {
            function: module.make_context(),
            module: ManuallyDrop::new(module),
            functions: FunctionBuilderContext::new(),
            size: 0,
        }
    }

    fn entrance(&mut self) -> Result<(Enter, *const u8), Box<ModuleError>> {
        let enter = self.define(
            enter_signature(self.module.isa().default_call_conv()),
            emit_enter,
        )?;
        let back = self.define(block_signature(), emit_back)?;
        self.finish()?;
        let enter = self.code(enter);
        // SAFETY: `emit_enter` made this code with the arguments of `Enter`. The module stays in
        // memory while `Runner` can call it.
        let enter = unsafe { std::mem::transmute::<*const u8, Enter>(enter) };
        Ok((enter, self.code(back)))
    }

    /// The code can run only after `finish`.
    pub fn translate(
        &mut self,
        block: &Block,
        is_kernel: bool,
        links: &mut Links,
    ) -> Result<FuncId, Box<ModuleError>> {
        let outside = self.module.isa().default_call_conv();
        self.define(block_signature(), |builder| {
            let signatures = Signatures {
                block: builder.import_signature(block_signature()),
                two: builder.import_signature(call_signature(outside, 2, I64)),
                three: builder.import_signature(call_signature(outside, 3, I32)),
            };
            Emitter::new(builder, block, is_kernel, signatures, links).run();
        })
    }

    fn define(
        &mut self,
        signature: Signature,
        emit: impl FnOnce(&mut FunctionBuilder<'_>),
    ) -> Result<FuncId, Box<ModuleError>> {
        let id = self
            .module
            .declare_anonymous_function(&signature)
            .map_err(Box::new)?;
        self.function.func.signature = signature;
        let target = self.module.target_config();
        let mut builder = FunctionBuilder::new(&mut self.function.func, &mut self.functions);
        let start = builder.create_block();
        builder.append_block_params_for_function_params(start);
        builder.switch_to_block(start);
        emit(&mut builder);
        builder.seal_all_blocks();
        builder.finalize(target);
        debug_assert!(!promises_alignment(&self.function.func));
        let result = self.module.define_function(id, &mut self.function);
        if let Some(code) = self.function.compiled_code() {
            self.size += code.code_info().total_size as usize;
        }
        // The next function needs an empty context, also after an error.
        self.module.clear_context(&mut self.function);
        result.map_err(Box::new)?;
        Ok(id)
    }

    /// Makes the memory of all new code executable. Each call starts a new page of the host.
    pub fn finish(&mut self) -> Result<(), Box<ModuleError>> {
        self.size = self.size.next_multiple_of(HOST_PAGE);
        self.module.finalize_definitions().map_err(Box::new)
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// The address of complete code. Call `finish` first.
    pub fn code(&self, id: FuncId) -> *const u8 {
        self.module.get_finalized_function(id)
    }
}

impl Drop for Compiler {
    /// Gives the memory of all code back to the host. If not, Cranelift keeps it until the end of the
    /// program.
    fn drop(&mut self) {
        // SAFETY: nothing uses the module after this.
        let module = unsafe { ManuallyDrop::take(&mut self.module) };
        // SAFETY: only `Runner::run` starts code of this module, and it does not run now, because it
        // has the only borrow of the runner. The runner keeps no address of this code after the end
        // of its compiler.
        unsafe { module.free_memory() };
    }
}

/// Tells if an access of 16 bytes promises an address that is a multiple of 16. No part of the
/// emulator has such an address by rule. See docs/jit.md#alignment
fn promises_alignment(function: &ir::Function) -> bool {
    let dfg = &function.dfg;
    let blocks = function.layout.blocks();
    let mut instructions = blocks.flat_map(|block| function.layout.block_insts(block));
    instructions.any(|instruction| {
        let flags = dfg.insts[instruction].memflags_data(dfg);
        flags.is_some_and(MemFlagsData::aligned) && dfg.ctrl_typevar(instruction).bytes() >= 16
    })
}

/// The processor of this computer, and the settings of Cranelift.
fn processor(unused: &[&str]) -> Result<OwnedTargetIsa, String> {
    let is_debug = if cfg!(debug_assertions) {
        "true"
    } else {
        "false"
    };
    let mut flags = settings::builder();
    for (name, value) in [
        // The optimizations need more time than they save. See docs/jit.md#translation
        ("opt_level", "none"),
        ("regalloc_algorithm", "backtracking"),
        ("enable_verifier", is_debug),
        ("unwind_info", "false"),
        // The tail calls of the blocks need them.
        ("preserve_frame_pointers", "true"),
        // `cranelift-jit` needs these two values on x86-64.
        ("use_colocated_libcalls", "false"),
        ("is_pic", "true"),
    ] {
        flags.set(name, value).map_err(|error| error.to_string())?;
    }
    let mut processor = cranelift_native::builder()?;
    for name in unused {
        let result = processor.set(name, "false");
        result.map_err(|error| error.to_string())?;
    }
    let result = processor.finish(settings::Flags::new(flags));
    result.map_err(|error| error.to_string())
}

/// The arguments are the context, the remaining instructions, the program counter and the exit.
fn block_signature() -> Signature {
    let mut signature = Signature::new(CallConv::Tail);
    let arguments = [I64, I32, I32, I64].map(AbiParam::new);
    signature.params.extend(arguments);
    signature
}

fn enter_signature(convention: CallConv) -> Signature {
    let mut signature = Signature::new(convention);
    let arguments = [I64, I64, I32, I32].map(AbiParam::new);
    signature.params.extend(arguments);
    signature
}

fn call_signature(convention: CallConv, numbers: usize, result: ir::Type) -> Signature {
    let mut signature = Signature::new(convention);
    signature.params.push(AbiParam::new(I64));
    signature
        .params
        .extend(std::iter::repeat_n(AbiParam::new(I32), numbers));
    signature.returns.push(AbiParam::new(result));
    signature
}

fn arguments(builder: &FunctionBuilder<'_>) -> [ir::Value; 4] {
    let start = builder.current_block();
    let parameters = start.map_or(&[][..], |start| builder.block_params(start));
    std::array::from_fn(|number| parameters[number])
}

fn emit_enter(builder: &mut FunctionBuilder<'_>) {
    let [context, code, remaining, pc] = arguments(builder);
    let exit = builder.ins().iconst(I64, context::exit::INTERPRET as i64);
    let signature = builder.import_signature(block_signature());
    builder
        .ins()
        .call_indirect(signature, code, &[context, remaining, pc, exit]);
    builder.ins().return_(&[]);
}

fn emit_back(builder: &mut FunctionBuilder<'_>) {
    let [context, remaining, pc, exit] = arguments(builder);
    for (value, offset) in [
        (remaining, offset_of!(Context, remaining)),
        (pc, offset_of!(Context, pc)),
        (exit, offset_of!(Context, exit)),
    ] {
        let flags = MemFlagsData::trusted();
        builder.ins().store(flags, value, context, offset as i32);
    }
    builder.ins().return_(&[]);
}
