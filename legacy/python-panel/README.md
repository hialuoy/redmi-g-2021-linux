# Legacy Python / GTK4 panel

These are the original Python implementations of the Redmi G 2021 control
panel and the Ayatana AppIndicator. They were replaced by the Rust workspace at
the repository root (`crates/redmi-g-control` and `crates/redmi-g-indicator`).
They are kept for history and for comparing the UI behaviour.

The old panel used the application ID `io.github.aluoy.RedmiGControl`, the old
panel path `/home/aluoy/strata-redmi-driver/redmi-g-control.py`, and a helper
script path. They are not part of the installed setup anymore and are not
maintained. Use the Rust binaries instead.
