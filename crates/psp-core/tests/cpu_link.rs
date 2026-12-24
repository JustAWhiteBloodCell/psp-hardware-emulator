use psp_core::{
    cpu_link::{
        CpuLink,
        Processor::{Main, MediaEngine},
    },
    fault::Fault,
};

const DEVICE: &str = "system registers";
const MAIN_LOCK: u32 = 1;
const MEDIA_ENGINE_LOCK: u32 = 2;

#[test]
fn an_interrupt_goes_one_time_to_the_other_cpu() {
    for (from, to) in [(Main, MediaEngine), (MediaEngine, Main)] {
        let mut link = CpuLink::default();
        link.send_interrupt(from, 1).unwrap();
        assert!(!link.take_interrupt(from), "{from:?}");
        assert!(link.take_interrupt(to), "{from:?}");
        assert!(!link.take_interrupt(to), "{from:?}");
    }
}

#[test]
fn the_value_0_sends_no_interrupt() {
    let mut link = CpuLink::default();
    link.send_interrupt(Main, 0).unwrap();
    assert!(!link.take_interrupt(MediaEngine));
}

#[test]
fn an_unknown_interrupt_bit_is_a_fault() {
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the CPU interrupt bits",
        value: 2,
    };
    assert_eq!(CpuLink::default().send_interrupt(Main, 3), Err(fault));
}

#[test]
fn only_the_owner_can_change_a_locked_semaphore() {
    let mut link = CpuLink::default();
    link.write_semaphore(Main, MAIN_LOCK).unwrap();
    for value in [MEDIA_ENGINE_LOCK, 0] {
        link.write_semaphore(MediaEngine, value).unwrap();
        assert_eq!(link.semaphore(), MAIN_LOCK);
    }
    link.write_semaphore(Main, 0).unwrap();
    assert_eq!(link.semaphore(), 0);
    link.write_semaphore(MediaEngine, MEDIA_ENGINE_LOCK)
        .unwrap();
    assert_eq!(link.semaphore(), MEDIA_ENGINE_LOCK);
}

#[test]
fn a_cpu_cannot_write_the_lock_of_the_other_one() {
    let mut link = CpuLink::default();
    for (from, value) in [(Main, MEDIA_ENGINE_LOCK), (MediaEngine, MAIN_LOCK)] {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what: "the semaphore value",
            value,
        };
        assert_eq!(link.write_semaphore(from, value), Err(fault), "{from:?}");
        assert_eq!(link.semaphore(), 0);
    }
}
