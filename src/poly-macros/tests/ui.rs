#[test]
fn port_ui() {
    let t = trybuild::TestCases::new();
    t.pass("tests/ui/pass_valid_port.rs");
    t.compile_fail("tests/ui/fail_u64.rs");
    t.compile_fail("tests/ui/fail_async.rs");
    t.compile_fail("tests/ui/fail_arc.rs");
    t.compile_fail("tests/ui/fail_wire_u64.rs");
    t.compile_fail("tests/ui/fail_wire_tuple.rs");
    t.compile_fail("tests/ui/fail_wire_result.rs");
    t.compile_fail("tests/ui/fail_wire_i128.rs");
    t.compile_fail("tests/ui/fail_wire_rename_all.rs");
    t.compile_fail("tests/ui/fail_wire_field_skip.rs");
    t.compile_fail("tests/ui/fail_wire_nested_option.rs");
    t.compile_fail("tests/ui/fail_wire_map_key.rs");
    t.pass("tests/ui/pass_wire_names_and_macros.rs");
}
