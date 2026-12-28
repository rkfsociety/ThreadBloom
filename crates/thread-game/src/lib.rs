//! Android client. Platform-independent rules live in thread-core.
#[cfg(target_os = "android")]
mod board;
#[cfg(any(target_os = "android", test))]
mod board_cache;
#[cfg(any(target_os = "android", test))]
mod color;
#[cfg(any(target_os = "android", test))]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod font;
#[cfg(target_os = "android")]
mod game;
#[cfg(any(target_os = "android", test))]
mod import;
#[cfg(any(target_os = "android", test))]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod play;
#[cfg(any(target_os = "android", test))]
mod preview;
#[cfg(any(target_os = "android", test))]
mod progress;
#[cfg(target_os = "android")]
mod renderer;
#[cfg(target_os = "android")]
mod spool;
#[cfg(any(target_os = "android", test))]
mod touch;

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(android_app: android_activity::AndroidApp) {
    game::run(android_app);
}

#[cfg(test)]
mod tests {
    #[test]
    fn shader_is_valid() {
        for source in [
            include_str!("stitches.wgsl"),
            include_str!("spool.wgsl"),
            include_str!("board.wgsl"),
        ] {
            let module = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .expect("valid shader");
        }
    }
}
