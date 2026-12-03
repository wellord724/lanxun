<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="邻讯应用图标" width="104" height="104">

<h1>邻讯 · Lanxun</h1>

<p><strong>打开就能找到同网设备的桌面聊天工具。</strong></p>
<p>在自己的 Windows、macOS 和 Linux 电脑之间发送消息、图片和文件。</p>

[![最新版本](https://img.shields.io/github/v/release/wellord724/lanxun?label=Release&color=6247d7)](https://github.com/wellord724/lanxun/releases/latest)
[![发布构建](https://github.com/wellord724/lanxun/actions/workflows/release.yml/badge.svg)](https://github.com/wellord724/lanxun/actions/workflows/release.yml)
[![平台](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-473d5d)](#下载)

[下载](#下载) · [Quick Start](#quick-start) · [功能](#功能) · [从源码构建](#从源码构建) · [问题反馈](https://github.com/wellord724/lanxun/issues)

</div>

<p align="center">
  <img src="docs/screenshots/chat.png" alt="邻讯聊天界面，显示联系人、消息、Markdown 附件和图片预览（示例对话）" width="900">
</p>

## 下载

| 系统 | 架构 | 安装包 |
| --- | --- | --- |
| Windows | x64 | [下载安装程序](https://github.com/wellord724/lanxun/releases/latest/download/Lanxun-windows-x64-setup.exe) |
| macOS | Apple Silicon（M 系列） | [下载 DMG](https://github.com/wellord724/lanxun/releases/latest/download/Lanxun-macos-arm64.dmg) |
| macOS | Intel | [下载 DMG](https://github.com/wellord724/lanxun/releases/latest/download/Lanxun-macos-x64.dmg) |
| Ubuntu / Debian | x86-64 | [下载 DEB](https://github.com/wellord724/lanxun/releases/latest/download/Lanxun-linux-amd64.deb) |

[查看全部版本与 SHA-256 校验值](https://github.com/wellord724/lanxun/releases)。Windows 安装包未做 Authenticode 签名，macOS 应用使用临时签名（ad-hoc），首次打开时系统可能要求确认。

## Quick Start

1. **安装并启动。** 两台电脑接入同一个局域网，然后打开邻讯。Windows 提示时允许专用网络通信。macOS 提示时允许访问本地网络。
2. **选择联系人。** 对方会以电脑的设备名出现在左侧，例如 `desk-pc` 和 `laptop`。如果广播被拦截，在对方窗口左下角复制连接地址，再在本机点击「通过 IP 连接」粘贴。
3. **开始聊天。** 按 Enter 发送、Shift + Enter 换行。拖入文件或点回形针添加附件。拖选聊天文本后按 Ctrl+C / ⌘C，或点对话右上角的复制按钮复制完整记录。

Ubuntu / Debian 也可在下载目录通过命令安装：

```bash
sudo apt install ./Lanxun-linux-amd64.deb
```

## 功能

- **局域网发现。** 从电脑的设备名读取显示 ID，同名电脑按设备区分。打开会话右上角的设备信息可设置仅本机可见的备注，也可以按备注、设备名或 IP 搜索。
- **个性化。** 点击左下角头像或设置图标可更换头像、选择浅色或深色模式，自定义强调色和聊天背景。头像会显示给同一局域网里的邻讯联系人。
- **聊天和文件。** 支持表情、拖拽、图片预览和附件另存。Markdown、Office 文档及压缩包都可按原文件传输，单个文件最大 1 GiB。
- **本机历史。** 消息和附件保存在操作系统的应用数据目录。复制完整对话时，文本包含日期、发件人和附件名称。
- **桌面体验。** 自绘标题栏，发送文字时消息会从输入区滑入会话。未读总数会显示在 Windows 任务栏、macOS Dock 以及兼容 Unity Launcher 协议的 Linux Dock（如 Ubuntu Dock 和 Dash to Dock）。操作系统和 Dock 设置可以关闭角标。

## 网络说明

自动发现使用 IPv4 UDP `42763`，聊天和文件默认使用 TCP `42764`。备用端口以界面显示的地址为准。如果手动连接也失败，请检查访客 Wi-Fi 的设备隔离、VPN 和防火墙。消息和文件采用局域网明文直连，适合可信的个人网络。每台设备只保存本机的聊天记录，无需云服务和额外账号。

## 从源码构建

准备 Node.js、Rust 1.94 或以上版本及 [Tauri 的系统依赖](https://v2.tauri.app/start/prerequisites/)。Ubuntu / Debian 需要 WebKitGTK 4.1 等依赖，Windows 使用 MSVC 工具链，macOS 使用 Xcode 命令行工具。

```bash
git clone https://github.com/wellord724/lanxun.git
cd lanxun
npm ci
npm run dev
```

| 打包平台 | 命令 |
| --- | --- |
| Linux | `npm run build -- --bundles deb -- --locked` |
| Windows | `npm run build -- --bundles nsis -- --locked` |
| macOS | `npm run build -- --bundles dmg -- --locked` |

原生打包输出到 `src-tauri/target/release/bundle/`。运行网络、附件和历史记录测试：

```bash
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

## 发布更新

打更新包时同步 GitHub。版本号更新后推送相同的 `v<版本>` 标签，GitHub Actions 会构建 Linux、Windows 和两种 macOS 安装包，全部成功后把安装包和 SHA-256 校验文件发布到 GitHub Releases。

## 问题反馈

遇到问题时，请在 [GitHub Issues](https://github.com/wellord724/lanxun/issues) 附上操作系统版本、邻讯版本和复现步骤。若自动发现失败，也请注明手动连接 IP 的结果。
