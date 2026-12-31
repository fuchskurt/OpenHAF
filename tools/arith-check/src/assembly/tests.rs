use crate::{Kind, check};

/// Get the kinds of the findings in `source`.
fn kinds(source: &str) -> Vec<Kind> {
    check(source, false).expect("the source is Rust").iter().map(|found| found.kind).collect()
}

#[test]
fn assembly_is_found_everywhere() {
    for source in [
        "fn f() { unsafe { asm!(\"nop\") } }",
        "fn f() { unsafe { r#asm!(\"nop\") } }",
        "global_asm!(\"nop\");",
        "extern \"C\" fn f() { naked_asm!(\"ret\") }",
        "macro_rules! m { () => { asm!(\"nop\") }; }",
        "m! { x: asm!(\"nop\") }",
        "#[cfg(test)] mod t { fn f() { unsafe { asm!(\"nop\") } } }",
        "#[unsafe(naked)] extern \"C\" fn f() {}",
        "#[naked] extern \"C\" fn f() {}",
        "#[cfg_attr(unix, unsafe(naked))] extern \"C\" fn f() {}",
        "#[link(name = \"m\")] unsafe extern \"C\" {}",
    ] {
        assert_eq!(kinds(source), [Kind::Assembly], "{source}");
        assert_eq!(kinds(&format!("{source} // strict: nonzero: needed")), [Kind::Assembly], "{source}");
    }
}

#[test]
fn the_module_of_instructions_is_found_by_any_name() {
    for source in [
        "use core::arch::asm as a;",
        "use core::arch::*;",
        "use core::arch as x;",
        "use core::{arch as x, mem};",
        "use core::{arch::{asm, x86_64}, mem};",
        "use core::{arch::asm, mem};",
    ] {
        assert_eq!(kinds(source), [Kind::Assembly], "{source}");
    }
}

#[test]
fn machine_code_in_a_static_is_found() {
    let code = "#[unsafe(link_section = \".text.start\")] static CODE: [u32; 1] = [0x8082];";
    let placed = |section: &str| kinds(&code.replace("\".text.start\"", section));
    for section in [
        "\".text.start\"",
        "\".init\"",
        "\".ramfunc.x\"",
        "\".trap\"",
        "\".trap.x\"",
        "\".unknown\"",
        "\".database\"",
        "\"\"",
        "r\".text.x\"",
        "r#\".trap\"#",
        "\"\\x2Etext\"",
        "concat!(\".ramfunc.\", \"x\")",
        "concat!(\".te\", \"xt\")",
        "concat!(\".te\", 'x', \"t\")",
        "concat!(\".data\", stringify!(base))",
        "$section",
        "NAME",
    ] {
        // In macro rules the section name may still be a variable.
        let source = format!("macro_rules! m {{ () => {{ {} }}; }}", code.replace("\".text.start\"", section));
        assert_eq!(kinds(&source), [Kind::Assembly], "{section}");
    }
    for section in ["\".bss.upper\"", "r\".rodata\"", "concat!(\".data.\", stringify!(x))"] {
        assert_eq!(placed(section), [], "{section}");
    }
    for source in [
        "#[cfg_attr(unix, link_section = \".trap\")] #[used] pub static A: fn() = f;",
        "#[link_section = \".trap\"] static mut A: u8 = 0; fn f() {}",
        "macro_rules! m { ($i:item) => { #[link_section = \".text\"] $i }; }",
        "macro_rules! m { ($($i:tt)*) => { #[link_section = \".text\"] $($i)*; fn f() {} }; }",
    ] {
        assert_eq!(kinds(source), [Kind::Assembly], "{source}");
    }
    let function = "#[unsafe(link_section = \".text.start\")] extern \"C\" fn f() { static A: u8 = 0; }";
    assert_eq!(kinds(function), []);
}

#[test]
fn words_about_assembly_are_none() {
    for source in [
        "/// `asm!` and `naked_asm!` are gone.\nfn f() {}",
        "// asm!(\"nop\"); global_asm!\nfn f() {} /* naked */",
        "const A: &str = \"core::arch::asm!(nop)\";",
        "use riscv::asm; fn f() { asm::nop(); riscv::asm::wfi(); }",
        "fn f(arch: &str) -> bool { arch == \"riscv32\" && naked(arch) }",
        "#[cfg(target_arch = \"riscv32\")] #[unsafe(link_section = \".bss\")] static A: u8 = 0;",
        "fn f(asm: bool) -> bool { asm != true }",
    ] {
        assert_eq!(kinds(source), [], "{source}");
    }
}
