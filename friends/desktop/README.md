# 唠蒯 08 · Windows x64 预发布版

[使用说明](使用说明.txt) · [07 与共用网络配置](../README.md)

游戏可以单独连接。进出语音房、关闭收听和重载界面都不要求重建游戏网络。两版用同一 Windows 用户配置、虚拟网卡和 UDP 39177 端口。升级或回退前，请从托盘彻底退出当前版本，另一版解压到独立目录。

## 进程分工

- Laokuai.exe 使用 Tauri 2 托管 React 和 TypeScript 界面。Rust 管理托盘、命令和状态快照。界面不收发媒体。界面异常时可从托盘选择「重新加载界面，保留联机」。
- src/engine.rs 串行处理房间切换、静音和设备事件。src/session.rs 维护 LK v1 UDP 会话、心跳、丢包和语音转发。只绑定指定的虚拟 IP，按 EasyTier 路由表和同房状态收发。媒体由各成员编码和混音。存在中继收听者时目标码率从 24 降至 16 kbps。全群共享节点带宽，拥塞仍会影响游戏。
- src/worker.rs 使用有界队列和匿名管道连接两个 LaokuaiWindows.exe 进程。网络进程处理 Windows 当前用户的 DPAPI 存储、运行文件校验、EasyTier 启停和路由查询。联机时仍需通过 Windows 授权，沿用 07 的独立提权助手。已保存的密码不会回传给界面。
- 音频进程复用 C# 的 NAudio、Concentus 和 SpeexDSP 处理。按成员解码、缓冲、均衡和混音。音频进程退出或超过 6 秒没有状态时，Rust 将本机静音并尝试重启音频。恢复后手动开麦。音频与游戏网络分离不保证故障时完全不断线。主进程或网络助手退出仍会影响联机。
- 客户端不需要控制台账号，未改动服务器。仍需在私人电脑验证实际授权、虚拟网卡、MagicDNS、异地直连和中继。不要在不可信网络开启搜房辅助。

## 构建和检查

从仓库根目录运行。准备 PowerShell 7.4+、VS 2022 Community 的 MSVC 与 Roslyn、Windows SDK、.NET Framework 4.8 开发包、WebView2、Node.js 22.16+、npm 和稳定版 Rust 的 x86_64-pc-windows-msvc 工具链。依赖版本见 Cargo.lock 和 package-lock.json。

```powershell
./friends/prepare.ps1
./friends/desktop/package.ps1
./friends/desktop/verify.ps1 -Zip .local/Laokuai-Friends-08-win-x64.zip -EasyTier .local/dist271/easytier-windows-x86_64-v2.7.1.zip
```

package.ps1 会重建共用依赖与 Windows 助手，先编译界面，再运行 Rust 测试和正式构建。LegacyProbe.exe 只用于与 07 源码互通的回环测试。发布包按白名单生成，不包含测试探针、EasyTier、凭据或个人配置。额外许可证文本取自 [alloc-stdlib 上游](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE)、[webview2-rs 上游](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE) 和 MPL 2.0 标准文本（selectors）。完整依赖索引在包内 THIRD-PARTY.txt。

verify.ps1 对本地可信构建做校验，使用新目录解压。--smoke 启动隐藏窗口、真实音频进程和隔离的配置助手。使用模拟配置，验证设置往返、界面重载和状态恢复。--audio-check 使用合成信号。可选的 -EasyTier 只校验并提取指定的官方压缩包。以上步骤不会启动真实组网。

## 家庭网络验收

1. 两台电脑分别用 07 和 08。先只联机，记下路由和延迟，进入原先容易掉线的游戏。
2. 保持同一局，依次试同房开麦、换房、关闭收听、重载界面和重新插入耳机。观察游戏是否掉线，换房和音频故障后是否保持静音。
3. 两人稳定后再增至 7–12 人。遇到问题双方点「复制诊断」，附上时间、游戏名、同时开麦人数和直连或中继状态。不要附群密码或整个运行目录。
