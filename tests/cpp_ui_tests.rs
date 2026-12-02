mod cpp_compile;

use indoc::indoc;
use quote::quote;

/// This is a regression test for `static_assert(::rust::is_complete...)`
/// which we started to emit in <https://github.com/dtolnay/cxx/commit/534627667>
#[test]
fn test_unique_ptr_of_incomplete_foward_declared_pointee() {
    let test = cpp_compile::Test::new(quote! {
        #[cxx::bridge]
        mod ffi {
            unsafe extern "C++" {
                include!("include.h");
                type ForwardDeclaredType;
            }
            impl UniquePtr<ForwardDeclaredType> {}
        }
    });
    test.write_file(
        "include.h",
        indoc! {"
            class ForwardDeclaredType;
        "},
    );
    let err_msg = test.compile().expect_single_error();
    assert!(err_msg.contains("definition of `::ForwardDeclaredType` is required"));
}

/// This is a regression test for returning a struct with reference members
/// across extern "C" without triggering Clang's `-Wreturn-type-c-linkage`. See
/// also: <https://github.com/dtolnay/cxx/issues/1753>
///
/// Note that the original repro required explicitly opting into extra C/C++
/// warnings (as already done by `.github/workflows/ci.yml`):
///
/// ```sh
/// $ CXX=clang++ CXXFLAGS="-Werror -Wall -Wpedantic" cargo test --test cpp_ui_tests
/// ```
///
/// This is a separate test from `tests/ffi/lib.rs` and `tests/ffi/module.rs` to
/// avoid the risk that some other input (e.g. callback functions) will suppress
/// the warning via `out.pragma.return_type_c_linkage = true` and `#pragma clang
/// diagnostic ignored "-Wreturn-type-c-linkage"`.
#[test]
fn test_return_struct_with_ref() {
    let test = cpp_compile::Test::new(quote! {
        #[cxx::bridge]
        mod ffi {
            struct StructWithRef<'a> {
                r: &'a usize,
            }

            unsafe extern "C++" {
                include!("include.h");
                fn c_return_struct_with_ref<'a>(r: &'a usize) -> StructWithRef<'a>;
            }
        }
    });
    test.write_file(
        "include.h",
        indoc! {"
            #pragma once
            #include <cstddef>
            struct StructWithRef;
            StructWithRef c_return_struct_with_ref(size_t const &r);
        "},
    );
    test.compile().assert_success();
}

/// Regression test for <https://github.com/dtolnay/cxx/issues/1769>.
///
/// `Vec<T>::Vec()` for a shared struct value-initializes through
/// `cxxbridge1$rust_vec$...$new`. That shim writes a new vector, so its
/// pointer parameter must not be const. A const pointer makes GCC treat the
/// uninitialized `this` as a read and reject the constructor under
/// `-Wmaybe-uninitialized` (which `-Werror` turns into a failed build).
#[test]
fn test_vec_of_shared_struct_constructor() {
    let test = cpp_compile::Test::new(quote! {
        #[cxx::bridge]
        mod ffi {
            struct BlobMetadata {
                size: usize,
            }

            extern "Rust" {
                fn example(vec: Vec<BlobMetadata>);
            }
        }
    });

    // Same translation unit as the explicit specialization, so GCC inlines the
    // constructor and reports -Wmaybe-uninitialized when `new` takes const.
    // `-fno-pic` overrides cc's default `-fPIC`, which hides this diagnostic
    // on GCC 13; GCC 16 reports it even in PIC builds (issue 1769).
    test.append_generated_cc(indoc! {"
        void cxx_test_construct_shared_struct_vec() {
          ::rust::Vec<::BlobMetadata> vec;
          static_cast<void>(vec);
        }
    "});

    test.compile_with_args(&["-Werror=maybe-uninitialized", "-fno-pic"])
        .assert_success();

    let generated = test.generated_cc();
    assert!(
        generated.contains(
            "void cxxbridge1$rust_vec$BlobMetadata$new(::rust::Vec<::BlobMetadata> *ptr) noexcept;",
        ),
        "rust_vec new must take a mutable pointer, matching the write in the Rust shim:\n{generated}",
    );
}
