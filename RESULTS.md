# Redmi G 2021（TM2037）实验与验证记录

## 环境

- 机型：Redmi G 2021 / TIMI A7S / 主板 TM2037
- 系统：Ubuntu 26.04.1，内核 `7.0.0-43-generic`
- GPU：RTX 3060 Laptop 6GB，NVIDIA 595.99.02
- CPU：Ryzen 7 5800H
- 驱动：`bitland-mifs-wmi` 定制模块（上游源码 + Redmi G 2021 修改）
- Rust：1.97.0；GTK 4.22.4；`gtk4` 0.11.5
- 顶部栏：`ksni` 0.3.9（StatusNotifierItem + Ayatana 标签）
- 应用 ID：`io.github.hialuoy.RedmiGControl`

## 驱动与模式

- WMI 控制 GUID `B60BFB48-...` 和事件 GUID `46C93E13-...` 绑定到
  `bitland-mifs-wmi`。
- 检测到 `Redmi G 2021` ops；`platform_profile` 暴露
  `low-power balanced performance`。
- 模式编码：
  - 1 = balanced，2 = quiet / low-power，3 = full speed / performance；
  - `balanced-performance` 不被固件接受，已隐藏；
  - generic Bitland 的 1=performance 和新 Redmi 的 4=performance 均不适用于
    TM2037。
- 固件 SET 成功应答中 function 字段为 0；驱动接受该应答。
- Fn+K 发 0x16 事件（1/2/3）；驱动映射为平台模式更新。
- 原版 `redmi_wmi` 拒绝 8 字节 MIFS 事件；当前使用定制模块并屏蔽原版。
- PPD：udev 在 `platform_profile` 设备加入时触发
  `redmi-ppd-rebind.service` 重启 PPD；重启后 `powerprofilesctl get`
  能反映 EC 模式。
- 持久化：模块安装在 `/lib/modules/7.0.0-43-generic/updates/`；黑名单、
  modules-load、udev 规则和 systemd 单元均已配置。2026-12-23 重启验证过
  自动加载和 PPD 绑定。

## TGP / 性能

- 默认 GPU 功率上限 95W；性能模式约 115W，硬件最大 130W。
- 早期 Qwen4 2195-token prefill：约 112.7W，920.7 tok/s；decode 约
  61.6 tok/s（PCIe 3.0 x8 限制）。
- `nvidia-smi -pl` 不能直接修改 TGP；EC 模式决定功耗上限。
- 2026-12-23 Rust 面板背景动画测试中，GPU 负载 99%、约 121.6W、SM
  1942MHz，说明动态加速可以在 130W 上限内工作。

## Rust UI

### 结构

- `redmi-g-core`：模式枚举、`platform_profile` 读取、PPD 切换、GPU/CPU/
  内存/风扇遥测、CPU 使用率采样。
- `redmi-g-control`：GTK4 + Cairo 控制面板和统计窗口。
- `redmi-g-indicator`：ksni 顶部栏指示器，内嵌模式 PNG 图标。

### 功能验证

- 主页 640×300：三条折线（显卡负载、CPU 频率、GPU 频率）、模式切换、模式
  配色、统计按钮、关闭隐藏。
- 统计窗口 1000×540：10 条折线（含风扇“—”占位）；关闭隐藏；与主窗口共享
  `stats` action。
- 背景动画：在 Qwen prefill 负载下验证，背景光晕跟随 GPU 负载；空闲时回到
  暗色。
- 模式切换：`--set balanced` / `--set performance` 后
  `/sys/firmware/acpi/platform_profile` 和 `powerprofilesctl get` 同步。
- 自启动：`--hidden` 启动后不显示窗口；调用
  `org.freedesktop.Application.Activate` 后显示；`quit` action 可退出。
- 顶部栏：Rust 指示器在 Ubuntu AppIndicator 中显示“极速/均衡/节能”标签和
  模式色图标；切换模式后标签和通知同步变化。
- D-Bus：验证了 `org.gtk.Actions.Activate` 的 `(sava{sv})` 签名；指示器
  通过 zbus 打开统计、面板和退出。
- 桌面通知：`redmi-profile-notify.service` 在 EC 模式变化时发送中文通知。
- 应用 action 成功测试：

```sh
gdbus call --session --dest io.github.hialuoy.RedmiGControl \
  --object-path /io/github/hialuoy/RedmiGControl \
  --method org.gtk.Actions.Activate stats '[]' '{}'
```

### 截图

- `screenshots/main.png`：普通性能模式主页
- `screenshots/main-load.png`：GPU 负载时背景动画
- `screenshots/stats.png`：性能统计窗口
- `screenshots/topbar.png`：顶部栏“极速”指示器

## .deb / DKMS 安装验证

- 构建命令：`sh scripts/build-deb.sh`；产物
  `dist/redmi-g-2021-linux_0.1.0-6_amd64.deb`。
- 包内提供预编译 Rust 二进制、系统级启动器/自启动、helper、通知服务、
  系统配置和 DKMS 驱动源码；安装时不需要 Rust、GTK 开发包或 Python。
- 在当前 Ubuntu 26.04 系统上实际安装验证：
  - `dkms status` 显示 `bitland-mifs-wmi/0.1.0` 已为
    `7.0.0-42-generic`、`7.0.0-43-generic`、`7.0.0-48-generic` 构建并安装；
  - 当前内核模块已加载，`platform_profile` 和 PPD 都是 `performance`；
  - `/usr/bin/redmi-g-control`、`/usr/bin/redmi-g-indicator` 已启动；
  - `/etc/xdg/autostart` 系统级自启动、`/usr/lib/systemd/user` 通知服务和
    `/etc/systemd/user/default.target.wants` 全局启用已就位；
  - helper 路径为 `/usr/libexec/redmi-g-2021/redmi-profile-helper`，
    Rust 核心同时兼容旧的 `/usr/local/libexec/redmi-profile-helper`。
- 卸载测试发现 0.1.0-1 在 purge 后留下 DKMS 残留：`dkms remove` 放在 postrm 时源码目录已被 dpkg 删除。已将 DKMS 移除移到 prerm，0.1.0-2 卸载后 `dkms status` 为空、模块和 `/var/lib/dkms` 均已清理。
- 内存优化：面板默认设置 `GSK_RENDERER=cairo`，可见时 RSS 从约 160 MB 降到约 65 MB；可用 `GSK_RENDERER=gl` 覆盖。
- Dock 图标修复：Wayland 下 GNOME 用 GApplication ID 关联 `.desktop` 文件。原桌面文件名是 `redmi-g-control.desktop`，与 `io.github.hialuoy.RedmiGControl` 不匹配，因此显示通用齿轮图标。已把桌面文件改名为应用 ID，并增加 `StartupWMClass` 和窗口默认图标。
- 顶部栏指示器生命周期修复：面板启动/激活时会自动拉起缺失的 `redmi-g-indicator`；指示器使用运行时锁保证单实例。此前 `Application.hold()` 在 GApplication 注册前调用，导致从应用菜单重复点击面板会残留多个无窗口进程，已改为仅在主实例首次激活时持有。
- 当前系统已从手工安装迁移到 .deb；原先的用户级 `~/.local/bin`、
  `~/.config/autostart`、`~/.config/systemd/user` 和 `/usr/local` helper
  已移除，Python 面板不在运行路径中。
- 后续内核升级会由 DKMS 的 kernel postinst 钩子自动重建模块。

## 风扇转速

- Windows 版小米 GCommandCenter 能读取风扇转速。
- Linux 当前未完成：
  - MIFS 风扇查询 `0x0D00` 被 2021 固件返回 `unknown`；
  - CPU/GPU 风扇 WMI 事件（26/32）未收到；
  - `bitland_mifs` hwmon fan 输入返回 `Operation not supported`；
  - `nvidia-smi fan.speed` 为 `[N/A]`。
- 主页已按用户要求移除风扇折线；统计窗口保留占位。驱动中有 CPU/GPU 风扇
  事件缓存回退，如果 EC 通过事件上报则 hwmon fan 输入会返回缓存值。
- Data 分区的旧 Windows 安装包
  `Box\工具\XiaomiPCManager\XiaomiGCommandCenter.zip` 留作后续逆向参考。

## 旧 Python 面板

原 Python / GTK4 面板和 Ayatana 指示器保留在 `legacy/python-panel/`，不再
安装或维护。当前安装、自启动与文档均已切换到 Rust 二进制。

## 检查命令

```sh
cat /sys/firmware/acpi/platform_profile
powerprofilesctl get
lsmod | grep -E 'bitland_mifs_wmi|redmi_wmi'
systemctl --user status redmi-profile-notify.service
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## 风险

- 未签名树外内核模块；Secure Boot 必须关闭。
- 驱动 bug 可能导致 kernel oops；出问题先重启。
- 只绑定 Bitland MIFS 两个 WMI GUID，不修改 GPU 或模型文件。
- 只在 TM2037 上验证；其他 Redmi 型号可能需要不同模式映射。
