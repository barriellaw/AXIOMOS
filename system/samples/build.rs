//! These programs talk to Windows directly, without its C library.
fn main() {
    for (bin, sub) in [("hello-windows", "console"), ("clicker", "windows"), ("sockets", "console"), ("letters", "windows"), ("random", "console"), ("names", "console"), ("copies", "console"), ("memory", "console")] {
        for a in ["/nodefaultlib", "/entry:start", &format!("/subsystem:{sub}")] { println!("cargo:rustc-link-arg-bin={bin}={a}"); }
    }
}
