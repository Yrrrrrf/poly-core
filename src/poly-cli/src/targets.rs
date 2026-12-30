//! The one place targets are named. Each is a crate behind a `lang-*` / `face-*` feature;
//! adding a language is adding a crate and one line here.

use poly_codegen::Targets;

pub fn builtin() -> Targets {
    #[allow(unused_mut)]
    let mut targets = Targets::new();
    #[allow(unused_macros)]
    macro_rules! add {
        ($target:expr) => {
            targets
                .register(Box::new($target))
                .expect("built-in target names are unique");
        };
    }
    #[cfg(feature = "lang-typescript")]
    add!(poly_lang_typescript::TypeScript);
    #[cfg(feature = "lang-python")]
    add!(poly_lang_python::Python);
    #[cfg(feature = "lang-go")]
    add!(poly_lang_go::Go);
    #[cfg(feature = "lang-kotlin")]
    add!(poly_lang_kotlin::Kotlin);
    #[cfg(feature = "lang-csharp")]
    add!(poly_lang_csharp::CSharp);
    #[cfg(feature = "face-wasm")]
    add!(poly_face_wasm::Wasm);
    targets
}

#[cfg(test)]
mod tests {
    #[test]
    fn registers_every_enabled_target() {
        let targets = super::builtin();
        for name in ["ts", "py", "golang", "kt", "dotnet", "wasm"] {
            assert!(targets.find(name).is_some(), "{name}");
        }
    }
}
