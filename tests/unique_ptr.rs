use cxx::{CxxString, UniquePtr};

#[test]
fn test_default() {
    #[derive(Default)]
    struct Owner {
        value: UniquePtr<CxxString>,
    }

    let owner = Owner::default();
    assert!(owner.value.is_null());
}

#[test]
#[should_panic = "called deref on a null UniquePtr<CxxString>"]
fn test_deref_null() {
    let unique_ptr = UniquePtr::<CxxString>::null();
    let _: &CxxString = &unique_ptr;
}
