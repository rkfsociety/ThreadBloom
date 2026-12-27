//! Android client. Platform-independent rules live in thread-core.
#[cfg(any(target_os = "android", test))]
mod game;
#[cfg(any(target_os = "android", test))]
mod progress;
#[cfg(any(target_os = "android", test))]
mod spool;

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(android_app: android_activity::AndroidApp) {
    game::run(android_app);
}

#[cfg(test)]
mod tests {
    #[test]
    fn shader_is_valid() {
        for source in [include_str!("stitches.wgsl"), include_str!("spool.wgsl")] {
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
