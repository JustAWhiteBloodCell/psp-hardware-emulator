//! Something outside the CPUs can change the machine between two steps.

use crate::{
    ACTIVE, CLOCK_ON, OTHER_CPU, RESETS, SEND_INTERRUPT, START_TIMER, machine,
    program::{CONTROLLER, SWITCH, Task},
};
use psp_core::{
    access::Access,
    address::PhysAddr,
    device::Device,
    fault::Fault,
    machine::Machine,
    memory::Memory,
    saved_state::{StateError, StateFile},
};

/// Both CPUs are halted. They accept interrupts, but no device gives one.
fn waiting_machine() -> Machine {
    let main = Task {
        status: SWITCH | CONTROLLER,
        start: &[CLOCK_ON],
        ..Task::default()
    };
    let media_engine = Task { start: &[], ..main };
    let mut machine = machine(main, media_engine);
    machine.check_events(false);
    advance(&mut machine, 100);
    assert_eq!(machine.skip_idle(5), 5);
    machine
}

fn advance(machine: &mut Machine, steps: u64) {
    let mut step = 0;
    while step < steps {
        step += machine.skip_idle(steps - step);
        if step < steps {
            machine.step().unwrap();
            step += 1;
        }
    }
}

#[test]
fn a_new_request_permits_no_idle_step() {
    const TO_THE_MEDIA_ENGINE: (u32, u32) = (SEND_INTERRUPT, 1);
    const RESET_THE_MEDIA_ENGINE: (u32, u32) = (RESETS, 1 << 2);
    const RESET_THE_MAIN_CPU: (u32, u32) = (RESETS, 1 << 1);
    for (at, value) in [
        TO_THE_MEDIA_ENGINE,
        RESET_THE_MEDIA_ENGINE,
        RESET_THE_MAIN_CPU,
    ] {
        let mut machine = waiting_machine();
        machine.bus.write32(PhysAddr(at), value).unwrap();
        // The machine also examines each change of the bus. This test does not want it.
        assert!(machine.bus.take_change());
        assert_eq!(machine.skip_idle(5), 0, "{at:#x} {value:#x}");
    }
}

#[test]
fn a_call_of_the_media_engine_permits_no_idle_step() {
    let mut machine = waiting_machine();
    let mut view = machine.media_engine.view(&mut machine.bus);
    view.write32(PhysAddr(SEND_INTERRUPT), 1).unwrap();
    assert_eq!(machine.skip_idle(5), 0);
}

#[test]
fn a_new_interrupt_line_permits_no_idle_step() {
    let mut machine = waiting_machine();
    for (at, value) in START_TIMER {
        machine.bus.write32(PhysAddr(at), value).unwrap();
    }
    machine.bus.advance(5000);
    assert!(machine.bus.take_change());
    assert_eq!(machine.bus.interrupts(), 1 << 15);
    assert_eq!(machine.skip_idle(5), 0);
}

/// The controller sees only the start of a signal, so it must also see the end of the first one.
#[test]
fn the_media_engine_gets_two_calls_in_sequence() {
    const FLAGS: PhysAddr = PhysAddr(0x1C30_0004);
    let mut machine = waiting_machine();
    for call in 1..=2 {
        let send = PhysAddr(SEND_INTERRUPT);
        machine.bus.write32(send, 1).unwrap();
        advance(&mut machine, 5);
        let mut view = machine.media_engine.view(&mut machine.bus);
        assert_eq!(view.read32(FLAGS), Ok(OTHER_CPU), "call {call}");
        view.write32(PhysAddr(ACTIVE), OTHER_CPU).unwrap();
    }
}

/// The Media Engine waits, so the machine must not examine its requests in each step.
#[test]
fn a_call_from_outside_is_not_lost() {
    let mut machine = waiting_machine();
    machine.step().unwrap();
    let mut view = machine.media_engine.view(&mut machine.bus);
    view.write32(PhysAddr(SEND_INTERRUPT), 1).unwrap();
    for _ in 0..3 {
        machine.step().unwrap();
    }
    assert_eq!(machine.skip_idle(5), 5, "the main CPU took the call");
}

/// Its interrupt line becomes active after an access, but it does not tell the bus.
struct ForgetsItsEvent(u32);

impl Device for ForgetsItsEvent {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn advance(&mut self, cycles: u32) {
        self.0 += cycles;
    }

    fn interrupts(&self) -> u64 {
        u64::from(self.0 > 50) << 20
    }

    fn state(&mut self, _: &mut StateFile<'_>) -> Result<(), StateError> {
        Ok(())
    }
}

/// The reference must examine the lines after each step, also if nothing changed.
#[test]
#[should_panic(expected = "ForgetsItsEvent changed its interrupt lines")]
fn the_reference_finds_a_device_that_forgets_an_event() {
    let mut machine = waiting_machine();
    let device = Box::new(ForgetsItsEvent(0));
    machine.bus.attach(PhysAddr(0x1F00_0000), 4, device);
    machine.check_events(true);
    // `skip_idle` also examines the lines, so this test does not use it.
    for _ in 0..100 {
        machine.step().unwrap();
    }
}
