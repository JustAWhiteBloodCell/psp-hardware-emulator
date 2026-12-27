use launcher_core::ark;

#[test]
fn the_person_sees_the_absent_names() {
    let absent = ["cipl_01g.bin", "kd/ark_inferno.prx"].map(str::to_owned);
    let text = ark::problem(&absent).unwrap();
    assert!(
        text.ends_with(":\ncipl_01g.bin\nkd/ark_inferno.prx"),
        "{text}"
    );
    assert_eq!(ark::problem(&[]), None);
}
