# Redmi G 2021 Linux 性能模式控制

[![CI](https://github.com/hialuoy/redmi-g-2021-linux/actions/workflows/ci.yml/badge.svg)](https://github.com/hialuoy/redmi-g-2021-linux/actions/workflows/ci.yml)

面向 **Redmi G 2021 / TIMI A7S / 主板 TM2037** 的 Linux 性能模式工具：

- 定制 `bitland-mifs-wmi` 内核驱动（三档 EC 模式、Fn+K、平台模式、PPD 绑定）
- **Rust + GTK4 + Cairo** 控制面板（极速 / 均衡 / 节能、三条实时折线、性能统计窗口）
- **Rust + ksni** 顶部栏指示器（Ubuntu AppIndicator / StatusNotifierItem）
- 电源模式、桌面通知、开机自启动

> 非小米官方项目。仅在一台 Redmi G 2021（TM2037）、Ubuntu 26.04.1、
> 内核 `7.0.0-43-generic` 上验证。内核模块未签名，使用前请确认 Secure Boot
> 已关闭并自行承担风险。

## 截图

![控制面板](screenshots/main.png)

![显卡负载时背景会随负载发光](screenshots/main-load.png)

![性能统计窗口](screenshots/stats.png)

![顶部栏指示器](screenshots/topbar.png)

## 功能

- 三档 EC 性能模式：极速（`performance`）、均衡（`balanced`）、节能（`low-power`）。
- Fn+K 循环切换；切换时发送中文桌面通知。
- 系统电源模式（PPD）与 EC 模式联动；在系统菜单或顶部栏切换都会同步。
- Rust GTK4 面板：
  - 640×300 无边框窗口、15px 圆角；
  - 当前模式配色贯穿背景、标题、logo、hero 卡片和模式按钮；
  - 主页三条折线：显卡负载、CPU 频率、GPU 频率；
  - 显卡有负载时，背景用当前模式色做光晕流动/呼吸动画；
  - “统计”按钮打开性能统计窗口：显卡负载、CPU 使用率、CPU 频率、GPU 频率、
    GPU 温度、CPU 温度、GPU 功耗、显存占用、内存占用、风扇转速；
  - `--status` / `--set <mode>` CLI。
- Rust 顶部栏指示器：
  - 显示模式色图标和“极速/均衡/节能”标签；
  - 菜单切换模式、打开性能统计、打开控制面板、退出控制程序；
  - 使用 `ksni` 实现 StatusNotifierItem + DBusMenu，带 Ayatana 标签扩展。
- 开机自动启动后台面板和顶部栏指示器；面板启动时会自动拉起缺失的指示器，指示器带单实例锁，重复启动不会多开。
- 顶部栏菜单“退出控制程序”会退出面板和指示器；重新打开面板会自动恢复顶部栏指示器。
- 驱动持久化安装：模块自动加载、原版 `redmi_wmi` 被屏蔽、PPD 在
  `platform_profile` 设备出现时自动重新绑定。

## 目录

```text
crates/redmi-g-core      模式定义、GPU/CPU 遥测、PPD/profile 操作
crates/redmi-g-control   Rust GTK4 控制面板
crates/redmi-g-indicator Rust 顶部栏指示器
assets/                  CSS、图标
bitland-mifs-wmi.c       定制驱动源码
redmi-wmi.c              原版驱动参考
contrib/                 系统/桌面配置模板
scripts/                 源码安装和 .deb 构建脚本
packaging/               .deb/DKMS 打包文件
legacy/python-panel/     已归档的旧 Python 面板
screenshots/             当前 Rust 界面截图
```

## 安装（推荐：.deb）

适用于 **Ubuntu 26.04 amd64**，不需要安装 Rust、GTK4 开发包或 Python。安装包内含预编译
的 Rust 面板和顶部栏指示器；驱动源码通过 DKMS 在安装时自动编译。

从 [GitHub Releases](https://github.com/hialuoy/redmi-g-2021-linux/releases) 下载最新
`.deb`，例如：

```sh
wget https://github.com/hialuoy/redmi-g-2021-linux/releases/download/v1.0.0/redmi-g-2021-linux_1.0.0_amd64.deb
sudo apt install ./redmi-g-2021-linux_1.0.0_amd64.deb
```

`apt` 会自动安装 `libgtk-4-1`、`dkms`、内核头文件、PPD、pkexec、libnotify 等依赖。
安装后的效果：

- `/usr/bin/redmi-g-control`：控制面板和性能统计窗口；
- `/usr/bin/redmi-g-indicator`：顶部栏指示器；
- `/usr/libexec/redmi-g-2021/`：helper 和通知脚本；
- `/usr/src/bitland-mifs-wmi-1.0.0/`：DKMS 驱动源码；
- `/etc/xdg/autostart/`：所有用户的桌面自启动；
- `power-profiles-daemon` 自动绑定。

安装完成后**注销并重新登录**（或重启），顶部栏会出现“极速/均衡/节能”指示器。
驱动会在安装时针对当前及已安装的内核构建，并在以后安装新内核时由 DKMS 的
kernel postinst 钩子自动重建。

检查驱动和 PPD：

```sh
cat /sys/firmware/acpi/platform_profile
powerprofilesctl get
dkms status
```

### 卸载 .deb

```sh
sudo apt purge redmi-g-2021-linux
```

注销后，系统级自启动、顶部栏、helper 和 DKMS 模块会一起移除；`purge` 同时删除
`/etc` 下的配置。若还需要保留手动源码安装的配置，参考下面的完整卸载章节。

## 源码构建与安装（开发）

### 构建要求

- Ubuntu 24.04+（当前测试环境为 26.04.1，内核 `7.0.0-43-generic`）
- Rust 1.92+（`rustup` 即可）
- GTK4 开发文件：`libgtk-4-dev`
- 当前内核头文件：`linux-headers-$(uname -r)`
- `power-profiles-daemon`（PPD）
- NVIDIA 驱动与 `nvidia-smi`
- 顶部栏需要 StatusNotifierItem 宿主（Ubuntu 默认的 AppIndicator 扩展）
- 通知需要 `notify-send`（`libnotify-bin`）

```sh
sudo apt install libgtk-4-dev pkg-config linux-headers-$(uname -r) \
    power-profiles-daemon libnotify-bin
```

### 构建

```sh
cargo build --release
# 或单独构建：
cargo build --release -p redmi-g-control -p redmi-g-indicator
```

产物：

- `target/release/redmi-g-control`
- `target/release/redmi-g-indicator`

构建 `.deb`：

```sh
sh scripts/build-deb.sh
# -> dist/redmi-g-2021-linux_<version>-1_amd64.deb
```

驱动模块（需要内核头文件）：

```sh
make -C /lib/modules/$(uname -r)/build M=$PWD modules
```

### 源码安装

#### 1. 驱动与 PPD 集成（需要 root）

从桌面用户执行（脚本会读取 `SUDO_USER` 生成 polkit 规则）：

```sh
sudo sh scripts/install-driver.sh
```

脚本会：

- 编译并安装 `bitland-mifs-wmi.ko` 到
  `/lib/modules/$(uname -r)/updates/`；
- 安装黑名单、开机自动加载配置、PPD 重绑 udev 规则和 systemd 单元；
- 安装可选 helper 和只允许当前桌面用户调用它的 polkit 规则；
- 加载定制模块。

#### 2. 控制面板、顶部栏、自启动

```sh
sh scripts/install-ui.sh
```

脚本会构建并安装：

- `~/.local/bin/redmi-g-control`
- `~/.local/bin/redmi-g-indicator`
- 应用图标、启动器、两个自启动 `.desktop`；
- 通知用户服务 `redmi-profile-notify.service` 并启用。

然后注销并重新登录。也可以手动启动：

```sh
~/.local/bin/redmi-g-indicator &
~/.local/bin/redmi-g-control --hidden &
```

`BINDIR` 可以覆盖二进制安装目录：

```sh
BINDIR="$HOME/bin" sh scripts/install-ui.sh
```

### 只临时测试（不持久化）

```sh
sudo sh ./load-test.sh
```

`ops_mode=auto` 默认为 TM2037 选择 `redmi-g-2021` 编码。若平台模式没有出现，
可以试：

```sh
sudo sh ./load-test.sh ops_mode=bitland
```

## 使用

### 控制面板

在应用菜单搜索“Redmi G 性能控制”，或运行：

```sh
redmi-g-control
```

关闭窗口只隐藏；后台继续运行。从顶部栏菜单“退出控制程序”可以彻底退出。

### 切换模式

- 面板：点“极速 / 均衡 / 节能”。
- 顶部栏：点“极速/均衡/节能”图标，从菜单选择。
- 系统菜单：设置 → 电源 → 性能/均衡/省电（PPD）。
- Fn+K：循环三档，发送中文通知。
- CLI：

```sh
redmi-g-control --status
redmi-g-control --set performance
redmi-g-control --set balanced
redmi-g-control --set low-power
```

`--status` 示例：

```text
platform_profile: performance
gpu_power: draw=15.85 W limit=115.00 W max=130.00 W
gpu_thermal: temp=48 °C sm=210 MHz util=0 % pstate=P8
```

### 顶部栏菜单

- 极速 / 均衡 / 节能（根据当前模式显示）
- 打开性能统计
- 打开控制面板
- 退出控制程序

### 开机自启动与通知

已由 `scripts/install-ui.sh` 安装：

- `~/.config/autostart/redmi-g-control.desktop`：`redmi-g-control --hidden`
- `~/.config/autostart/redmi-g-indicator.desktop`：`redmi-g-indicator`
- `~/.config/systemd/user/redmi-profile-notify.service`

```sh
systemctl --user status redmi-profile-notify.service
journalctl --user -u redmi-profile-notify.service
```

## 卸载 / 回滚

### .deb

```sh
sudo apt purge redmi-g-2021-linux
```

### 源码安装：临时回到原版驱动（只影响当前开机）

```sh
sudo sh ./revert.sh
```

持久化配置仍在，重启后定制模块会重新加载。

### 源码安装：完整卸载

先通过顶部栏菜单“退出控制程序”，然后：

```sh
# 用户侧：通知服务、自启动、启动器、二进制和图标
systemctl --user disable --now redmi-profile-notify.service
rm -f ~/.config/systemd/user/redmi-profile-notify.service
rm -f ~/.config/autostart/redmi-g-control.desktop \
      ~/.config/autostart/redmi-g-indicator.desktop
rm -f ~/.local/share/applications/redmi-g-control.desktop
rm -f ~/.local/bin/redmi-g-control ~/.local/bin/redmi-g-indicator
rm -f ~/.local/share/icons/hicolor/scalable/apps/redmi-g-control.svg

# 系统侧：停止并删除驱动持久化配置
sudo systemctl disable --now redmi-ppd-rebind.service 2>/dev/null || true
sudo sh ./revert.sh
sudo rm -f /etc/udev/rules.d/70-redmi-ppd-rebind.rules \
    /etc/systemd/system/redmi-ppd-rebind.service \
    /etc/modules-load.d/bitland-mifs-wmi.conf \
    /etc/modprobe.d/redmi-wmi-blacklist.conf
sudo rm -f /lib/modules/$(uname -r)/updates/bitland-mifs-wmi.ko
sudo depmod -a
sudo udevadm control --reload-rules
sudo systemctl daemon-reload
sudo rm -f /usr/local/libexec/redmi-profile-helper \
    /etc/polkit-1/rules.d/50-redmi-profile-control.rules
```

随后重启，原版 `redmi_wmi` 会恢复自动加载。项目目录可以保留，也可以删除。

## 实现说明

- **模式编码**：1 = balanced，2 = quiet / low-power，3 = full speed /
  performance；`balanced-performance` 被固件拒绝，驱动中隐藏该模式。
- **PPD**：udev 在 `platform_profile` 设备加入时触发
  `redmi-ppd-rebind.service` 重启 PPD，使 PPD 自动绑定。面板优先通过
  `powerprofilesctl` 切换，失败后回退到 helper。
- **TGP**：性能模式上限约 115W，硬件最大 130W；`nvidia-smi -pl` 不能直接
  改 TGP，TGP 由 EC 模式决定。
- **顶部栏**：使用 `ksni`（StatusNotifierItem）而不是 GNOME Shell 扩展，
  因此在 GNOME Shell 当前会话不重新扫描新扩展时也能工作；`ksni` 的
  `ayatana` 特性提供标签，图标以 ARGB32 pixmap 内嵌。
- **应用 ID**：`io.github.hialuoy.RedmiGControl`；Dock 使用 `io.github.hialuoy.RedmiGControl.desktop` 关联图标。
- **内存**：面板默认使用 Cairo 软件渲染（`GSK_RENDERER=cairo`），640×300 可见窗口约 65 MB RSS，GL 渲染约 160 MB；如果更重视 GPU 渲染，可在启动前设置 `GSK_RENDERER=gl`。
- **旧 Python 面板**保留在 `legacy/python-panel/`，不再由安装脚本使用。

## 已知限制

- **风扇转速未完成**：Windows 版小米 GCommandCenter 可以读，但 Linux 侧
  当前固件拒绝 `0x0D00` 风扇查询，也没有收到 CPU/GPU 风扇事件；
  `nvidia-smi` 的 `fan.speed` 为 `N/A`。主页已移除风扇折线，统计窗口保留
  “—”占位。驱动里已有风扇事件缓存回退。
- 本机只有三个 EC 模式；`balanced-performance` 被隐藏。
- 驱动是未签名树外模块；Secure Boot 必须关闭。
- 仅在 TM2037 上验证；其他 Redmi G/Redmi Book 型号可能需要不同的模式映射。
- 风扇/温度/功耗遥测来自 `nvidia-smi` 与 hwmon，依赖 NVIDIA 驱动。
- Fn+K 没有 OSD，只发送桌面通知。
- helper 路径：源码安装为 `/usr/local/libexec/redmi-profile-helper`，.deb 安装为 `/usr/libexec/redmi-g-2021/redmi-profile-helper`。

## 致谢 / 许可证

- `bitland-mifs-wmi` 来自上游 Bitland MIFS 驱动，原始代码
  Copyright (C) 2026 Mingyou Chen，**GPL-2.0-or-later**；本仓库包含针对
  Redmi G 2021 的模式编码、SET 应答、Fn+K 与风扇事件处理修改。
- `redmi-wmi.c` 为原版参考驱动，**GPL-2.0**。
- Rust 使用 gtk-rs、ksni、zbus、image 等开源 crates。

### 本项目原创部分

Rust 控制面板/顶部栏/核心、脚本、打包文件、文档和资源采用
**MIT + NO CLAUDE License (MITNC-1.0)**，即 MIT 条款加上针对
Anthropic, PBC 及其关联方和 Claude 等系统的排除条款。完整文本见
[LICENSE](LICENSE)。

**MITNC-1.0 不是 OSI 开源许可，也不是 FSF 自由软件许可**；它属于
source-available 许可，因为开源定义不允许针对特定主体施加限制。
MITNC 许可的文本来源：<https://github.com/the-shop/mitnc>。

### 内核驱动部分

`bitland-mifs-wmi.c` 及 `redmi-wmi.c` 来自 GPL 上游，必须继续以
GPL-2.0-or-later / GPL-2.0 分发。本仓库不能把上游 GPL 代码改成带
“禁止 Claude”限制的许可，因此 **No Claude 条款不适用于这些 GPL 驱动文件**，
整个仓库/安装包也不是单一的 OSI 开源许可证。GPL 文本见
[COPYING.GPL-2.0-or-later](COPYING.GPL-2.0-or-later)。

已有的 GPL 版本副本仍可依 GPL 使用；当前版本的新许可只适用于本项目
原创代码的新分发。
