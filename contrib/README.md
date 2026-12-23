# contrib

These files are the system and desktop integration installed by the scripts in
`../scripts/`. `@USER@`, `@BINDIR@`, and `@PROJECT_DIR@` placeholders are
rendered by the installer.

- `50-redmi-profile-control.rules.in` — optional polkit rule for the fallback
  helper; replace `@USER@` with the desktop user.
- `70-redmi-ppd-rebind.rules`, `redmi-ppd-rebind.service` — make PPD rebind
  after the custom `platform_profile` device appears.
- `bitland-mifs-wmi.modules-load.conf`, `redmi-wmi-blacklist.conf` — boot-time
  module selection.
- `redmi-profile-helper` — narrow root helper used only when PPD does not apply
  the mode (the Rust UI normally uses PPD directly).
- `redmi-g-control.desktop.in`, `redmi-g-control-autostart.desktop.in`,
  `redmi-g-indicator-autostart.desktop.in` — launcher and XDG autostart entries.
- `redmi-profile-notify.service.in` — user service for Fn+K/desktop notices.
