use super::*;

#[test]
fn the_buffers_are_in_the_graphics_memory() {
    let commands = [
        (0x9C, 0x08_8000),
        (0x9D, 0x04_0200),
        (0x9E, 0x11_0000),
        (0x9F, 0x04_0100),
        (0xD2, 3),
    ];
    let engine = state(&commands);
    let color = ColorBuffer {
        address: PhysAddr(0x0408_8000),
        stride: 512,
        format: PixelFormat::Rgba8888,
    };
    let depth = DepthBuffer {
        address: PhysAddr(0x0411_0000),
        stride: 256,
    };
    assert_eq!(engine.state().color_buffer(), color);
    assert_eq!(engine.state().depth_buffer(), depth);
}

#[test]
fn the_formats_have_the_sequence_of_the_ge() {
    let formats = [
        PixelFormat::Rgb565,
        PixelFormat::Rgba5551,
        PixelFormat::Rgba4444,
        PixelFormat::Rgba8888,
    ];
    for (number, format) in (0..).zip(formats) {
        let engine = state(&[(0xD2, number), (0xC5, number)]);
        assert_eq!(engine.state().color_buffer().format, format);
        assert_eq!(engine.state().palette().format, format);
    }
}

#[test]
fn each_pixel_test_has_a_switch() {
    let commands = [
        (0xDB, 0xFF_8006),
        (0xDC, 0x0F_0102),
        (0xDD, 0x02_0301),
        (0xDE, 7),
        (0xD8, 3),
        (0xD9, 0x12_3456),
        (0xDA, 0xFF_FFFF),
        (0x22, 1),
        (0x23, 1),
        (0x24, 1),
        (0x27, 1),
    ];
    let test = |comparison, reference, mask| {
        Some(Test {
            comparison,
            reference,
            mask,
        })
    };
    let on = state(&commands);
    let on = on.state();
    assert_eq!(on.alpha_test(), test(Comparison::Greater, 0x80, 0xFF));
    assert_eq!(on.stencil_test(), test(Comparison::Equal, 1, 0x0F));
    assert_eq!(on.stencil_operations(), [1, 3, 2]);
    assert_eq!(on.depth_test(), Some(Comparison::GreaterOrEqual));
    let color = test(Comparison::NotEqual, 0x12_3456, 0xFF_FFFF);
    assert_eq!(on.color_test(), color);

    let off = state(&commands[..7]);
    let off = off.state();
    assert_eq!((off.alpha_test(), off.stencil_test()), (None, None));
    assert_eq!((off.depth_test(), off.color_test()), (None, None));
}

#[test]
fn blending_and_fog_have_a_switch() {
    let commands = [
        (0xDF, 0x01A2),
        (0xE0, 0x11_1111),
        (0xE1, 0x22_2222),
        (0xCD, TWO),
        (0xCE, HALF),
        (0xCF, 0x33_3333),
        (0xE6, 6),
        (0x1F, 1),
        (0x21, 1),
        (0x28, 1),
    ];
    let blend = Blend {
        source: 2,
        destination: 10,
        operation: 1,
        fixed_source: 0x11_1111,
        fixed_destination: 0x22_2222,
    };
    let fog = Fog {
        end: 2.0,
        slope: 0.5,
        color: 0x33_3333,
    };
    let on = state(&commands);
    assert_eq!(on.state().blend(), Some(blend));
    assert_eq!(on.state().fog(), Some(fog));
    assert_eq!(on.state().logic_operation(), Some(6));

    let off = state(&commands[..7]);
    assert_eq!((off.state().blend(), off.state().fog()), (None, None));
    assert_eq!(off.state().logic_operation(), None);
}

#[test]
fn masks_stop_writes() {
    let commands = [(0xE8, 0x12_3456), (0xE9, 0xFF), (0xE7, 1), (0x25, 1)];
    let engine = state(&commands);
    assert_eq!(engine.state().write_mask(), 0xFF12_3456);
    assert!(!engine.state().writes_depth());
    assert!(engine.state().has_smooth_edges());
}

#[test]
fn the_dither_values_have_a_sign() {
    let commands = [(0xE2, 0x7F80), (0xE5, 0x0001), (0x20, 1)];
    let rows = [[0, -8, -1, 7], [0; 4], [0; 4], [1, 0, 0, 0]];
    assert_eq!(state(&commands).state().dither(), Some(rows));
    assert_eq!(state(&commands[..2]).state().dither(), None);
}

#[test]
fn the_clear_mode_selects_the_buffers() {
    let clear = Clear {
        color: true,
        alpha: false,
        depth: true,
    };
    assert_eq!(state(&[(0xD3, 0x0501)]).state().clear(), Some(clear));
    assert_eq!(state(&[(0xD3, 0x0500)]).state().clear(), None);
}
