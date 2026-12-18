//! A stand-in for the crate "stacker", which makes a program's stack larger while it runs and
//! needs a C compiler to be built. BIMCraft reads Python only in a thread that begins with a
//! stack of 128 MB (see src/js.rs), and code nested deeper than that is refused before it is
//! read, so here nothing has to grow: each function simply does the work.

/// Does the work on the stack there is.
pub fn maybe_grow<R, F: FnOnce() -> R>(_red_zone: usize, _stack_size: usize, callback: F) -> R {
    callback()
}
/// Does the work on the stack there is.
pub fn grow<R, F: FnOnce() -> R>(_stack_size: usize, callback: F) -> R {
    callback()
}
/// Not known.
pub fn remaining_stack() -> Option<usize> {
    None
}
