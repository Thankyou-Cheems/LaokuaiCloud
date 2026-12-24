# 唠蒯 11 · Windows x64

11 版按声卡的播放和采集时间对齐回声参考，按实际输出记录静音和缺帧。回声消除可在关闭降噪时独立工作。客户端内置[签名更新](../updates/README.md)，在退出后切换版本。实机外放和多人同时讲话仍需在实际房间验证。

[使用说明](使用说明.txt) · [群管理](../control/README.md) · [节点部署](../README.md)

## 进程与数据

- Laokuai.exe 是统一的 Rust 入口。主进程使用 Tauri 2 和 React，负责托盘、命令、房间状态和 UDP 传输。界面只读状态快照和提交操作。可从托盘重新加载界面。
- src/native.rs 按启动参数区分音频、Windows 联机和提权助手。进程间使用匿名管道和有界队列。音频中断后客户端静音并尝试重启音频，游戏连接继续保留。退出主程序会停止联机。
- src/audio 通过 CPAL 调用 WASAPI。输入按需开启，转为 48 kHz 单声道，20 毫秒一帧。Rust 负责音量门限、丝瓜模式、试麦回听、按成员维护抖动缓冲和动态增益、限峰与混音。Opus 和 SpeexDSP 静态链接。有中继收听者时目标码率由 24 降到 16 kbps。设备名和快捷键保存在当前用户设置里。
- src/network.rs 校验固定版本的 EasyTier，使用独立提权助手创建虚拟网卡。src/platform.rs 封装 Windows API。配置保存在 %LOCALAPPDATA%/LaokuaiFriends/native/profile，由当前用户的 DPAPI 保护。不要跨电脑复制或公开该文件。忘记群密码不清除设备身份。网络组件编入 Laokuai.exe，联机前释放到程序旁 lk-network-10 子目录，逐字节校验，提权助手启动前再次核验。只按绝对路径启动，修复失败则停止。
- src/control.rs 通过 HTTPS 联系管理服务。默认使用 rustls。匿名探测无法完成时会尝试 Windows 自带的 curl.exe，仍校验证书，敏感请求通过标准输入传递。身份、权限和地址由群管理服务维护，语音不经过该服务。管理服务不可用时新登录受阻，已有会话保留。独立 EasyTier 客户端不受群管理限制。

- [同房互助与核心构建](../et/README.md) 介绍调度、许可和验收方法。调度器在 src/session/assist.rs。

## 构建

从仓库根目录运行。需要 PowerShell 7.4+、VS 2022 的 MSVC 与 Windows SDK、Git、7z、protoc、CMake、WebView2、Node.js 22.16+、npm 和稳定版 Rust x86_64-pc-windows-msvc。构建脚本用 SHA-256 校验 SpeexDSP 源码。Cargo.lock 和 package-lock.json 固定依赖。

~~~powershell
./friends/desktop/package.ps1
./friends/desktop/verify.ps1 -Zip .local/Laokuai-Friends-11-win-x64.zip
~~~

package.ps1 会执行群管理测试、界面构建、Rust 构建与测试，按白名单打包并解压自检。verify.ps1 使用隔离配置启动隐藏窗口和真实音频进程，验证界面重载、配置往返和合成音频。在隔离目录用 --prepare 校验内置组件释放、损坏修复和独立路径。不会启动真实组网。手动运行 Rust 测试时将 LK_TEST_BINARY 指向同一源码构建的 Laokuai.exe。

## 实机验收

两台私人电脑分别登录，在右上角「群管理」核对各自编号和地址。退出后重新登录，确认身份、权限和地址不变。先验证游戏，再开麦。试拖动换房、全群禁麦和解除禁麦，确认不会自动开麦，再测试设备拔插和托盘恢复。踢出会打断游戏，留到对局后测，确认该设备 3 分钟内不能重连。最后扩到 7–12 人。遇到问题双方保留复制诊断和发生时间。

许可证和来源见发布包中的 THIRD-PARTY.txt 与 SpeexDSP.txt。内置的修改版 EasyTier 2.7.1 见 LGPL-3.0.txt、GPL-3.0.txt 和 EasyTier-dependencies.txt，Wintun 见 Wintun.txt。补充声明分别来自 [alloc-stdlib](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE)、[webview2-rs](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE)、[dasp_sample](https://github.com/RustAudio/dasp/blob/97c3bb9b2363c0b46ac1633858bf1054fd02a980/LICENSE-MIT) 和 selectors 使用的 MPL 2.0 标准文本。
