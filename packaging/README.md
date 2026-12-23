# Packaging

`scripts/build-deb.sh` builds a self-contained `amd64` package:

```sh
sh scripts/build-deb.sh
# -> dist/redmi-g-2021-linux_<version>-1_amd64.deb
```

The package contains:

- prebuilt Rust `redmi-g-control` and `redmi-g-indicator` binaries;
- the driver source under `/usr/src/bitland-mifs-wmi-<version>/` plus a
  `dkms.conf` so DKMS builds it for the running and future kernels;
- driver persistent configuration (blacklist, modules-load, udev, PPD unit);
- system-wide desktop/autostart entries, icon, helper and notifier service.

The package does not ship a compiled `.ko`, because the kernel ABI is
machine-specific. `postinst` runs `dkms add/build/install` and loads the
module. The package currently targets Ubuntu 26.04 (amd64) and requires
`libgtk-4-1` 4.10+.

The source installer scripts (`scripts/install-driver.sh` and
`scripts/install-ui.sh`) remain available for development and for Ubuntu
versions where the prebuilt package is not suitable.
