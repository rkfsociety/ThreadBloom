#[cfg(not(target_os = "android"))]
fn main() {
    thread_game::run();
}
#[cfg(target_os = "android")]
fn main() {}
