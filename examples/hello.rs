//! Build check only: proves a plain program built with this folder's settings starts.
fn main() {
    let _ = std::fs::write("target/hello.txt", "hello ran");
}
