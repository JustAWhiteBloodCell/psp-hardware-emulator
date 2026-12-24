use super::*;

#[test]
fn a_light_has_its_own_commands() {
    let engine = state(&[
        (0x17, 1),
        (0x19, 1),
        (0x60, 0x0201),
        (0x66, ONE),
        (0x67, TWO),
        (0x68, HALF),
        (0x72, HALF),
        (0x73, ONE),
        (0x74, TWO),
        (0x7E, ONE),
        (0x7F, HALF),
        (0x80, TWO),
        (0x88, TWO),
        (0x8C, HALF),
        (0x92, 0x01_0203),
        (0x93, 0x04_0506),
        (0x94, 0x07_0809),
    ]);
    let light = Light {
        is_on: true,
        kind: 2,
        components: 1,
        position: [1.0, 2.0, 0.5],
        direction: [0.5, 1.0, 2.0],
        attenuation: [1.0, 0.5, 2.0],
        spot_exponent: 2.0,
        spot_cutoff: 0.5,
        ambient: 0x01_0203,
        diffuse: 0x04_0506,
        specular: 0x07_0809,
    };
    assert!(engine.state().is_lighting_on());
    assert_eq!(engine.state().light(1), light);
    assert!(!engine.state().light(0).is_on);
}

#[test]
fn the_material_has_colors_and_a_power() {
    let engine = state(&[
        (0x53, 5),
        (0x54, 0x11_1111),
        (0x55, 0x22_2222),
        (0x56, 0x33_3333),
        (0x57, 0x44_4444),
        (0x58, 0x80),
        (0x5B, TWO),
        (0x5C, 0x55_5555),
        (0x5D, 0xFF),
        (0x5E, 1),
    ]);
    let material = Material {
        vertex_colors: 5,
        emissive: 0x11_1111,
        ambient: 0x8022_2222,
        diffuse: 0x33_3333,
        specular: 0x44_4444,
        specular_power: 2.0,
    };
    assert_eq!(engine.state().material(), material);
    assert_eq!(engine.state().ambient_light(), 0xFF55_5555);
    assert!(engine.state().has_separate_specular());
}
