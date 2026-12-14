fn main() {
    tauri_build::build();

    // Without the `custom-protocol` feature the `tauri` crate is built with
    // `cfg(dev)`: no frontend assets are embedded and every window navigates to
    // `build.devUrl` (http://localhost:1420), which fails with
    // ERR_CONNECTION_REFUSED when no dev server is running. A release binary is
    // never meant to run against the dev server, so fail the build instead of
    // shipping a blank window.
    let profile = std::env::var("PROFILE").unwrap_or_default();
    if profile == "release" && tauri_build::is_dev() {
        panic!(
            "release build without the `custom-protocol` feature: the frontend would \
             not be embedded and the app would load build.devUrl. Build with \
             `npm run desktop:build` (tauri build) or \
             `cargo build --release --features custom-protocol`."
        );
    }
}
