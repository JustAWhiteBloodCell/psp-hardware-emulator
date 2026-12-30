#!/bin/sh
# Everything a change must pass. Never runs the firmware suite.
set -eu
cd "$(git rev-parse --show-toplevel)"
tools/guard.sh
tools/test_tools.sh
tools/shaders.sh check
python3 -I tools/test_pbp.py
python3 -I tools/test_adpcm_data.py
bootrom/test.sh
guest/test.sh
# rustup does not always put cargo on the PATH.
PATH=$PATH:$HOME/.cargo/bin
if git ls-files --error-unmatch Cargo.toml >/dev/null 2>&1; then
    cargo fmt --all --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items --quiet
    cargo test --locked --workspace
    # Without psp-gcc, there is no image. bootrom/test.sh then tells it.
    [ ! -f bootrom/build/bootrom.bin ] || cargo test --locked -p psp-core --test service_mode -- --ignored
    guest/ipl/test.sh target/debug/psp
    guest/rom-dump/test.sh target/debug/psp
else
    echo "rust: skipped, no committed workspace yet"
fi
python3 tools/test_decrypt_psp.py
python3 tools/test_ppsspp_keys.py
python3 tools/test_check_keys.py
python3 tools/test_ark_files.py
python3 tools/test_start.py
python3 tools/test_launcher.py
python3 tools/test_setup_programs.py
python3 tools/test_psar.py
python3 tools/test_name_list_key.py
python3 tools/test_ipl_image.py
python3 tools/test_ipl_blocks.py
python3 tools/test_updater_ipl.py
python3 tools/test_firmware_suite.py
python3 tools/test_feature_runs.py
python3 tools/test_feature_suite.py
python3 tools/test_fat_image.py
python3 tools/test_stick_image.py
python3 tools/test_stick_changes.py
python3 tools/test_rom_dump_stick.py
python3 tools/test_partition_table.py
python3 tools/test_disk_target.py
python3 tools/test_magic_stick.py
python3 tools/test_id_storage.py
python3 tools/test_region_leaves.py
python3 tools/test_certificate_leaf.py
python3 tools/test_invented_disc.py
python3 tools/test_silent_mp3.py
python3 tools/test_console_layer.py
python3 tools/test_invented_stick.py
python3 tools/test_nand_image.py
python3 tools/test_page_scramble.py
python3 tools/test_wiki.py
python3 tools/test_ppm_png.py
python3 tools/test_draw_tiles.py
python3 tools/test_doc_pictures.py
python3 tools/vfpu_record/test_recording.py
python3 tools/vfpu_record/test_find_tables.py
python3 tools/vfpu_record/test_select_lines.py
python3 tools/case_record/test_cases.py
python3 tools/ge_time_record/test_times.py
python3 -I tools/test_check_docs.py
python3 -I tools/test_setup_page.py
python3 -I tools/test_measurement_page.py
python3 -I tools/check_docs.py
python3 tools/ge_division_record/test_measurement.py
python3 tools/ge_division_record/test_depths.py
echo "firmware suite: not run (opt-in, see docs/testing.md)"
echo "check: ok"
