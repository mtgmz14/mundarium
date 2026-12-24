fn main() { if std::env::args().nth(1).as_deref() == Some("studio") { mundarium::studio::run(); } }
