fn main() -> Result<(), slint::PlatformError> {
    let storage = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    caderno::run_desktop(storage.into())
}
