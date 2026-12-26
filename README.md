<a href="https://voice.ruikang.wang/"><img align="right" src="friends/website/assets/mascot.png" width="136" alt="戴着耳机的唠蒯吉祥物奇丽叶"></a>

唠蒯让你和异地好友在 Windows 上玩局域网游戏，边玩边聊。全群共用一个游戏网络，语音分三个房间。可以只联机，也可以随时换房或退出语音，不会断开游戏连接。

[官网下载 Windows 版](https://voice.ruikang.wang/) | [GitHub 预发布版 15](https://github.com/Thankyou-Cheems/LaokuaiCloud/releases/tag/v0.1.0-friends.15) | [使用说明](friends/desktop/使用说明.txt) | [服务状态](https://status.ruikang.wang/)

需要 Windows x64 和 WebView2 运行时。唠蒯内置 EasyTier，无需单独安装。

---

第一次联机，先私下向群主要群密码。只加入你信任的群。即使分处不同语音房，群友也可能访问你电脑上对局域网开放的服务。

1. 把压缩包完整解压到可写的新文件夹，用普通用户权限运行 `Laokuai.exe`。
2. 填写昵称和群密码，点「连接游戏网络」。按 Windows 提示授权，允许 EasyTier 创建虚拟网卡并添加防火墙规则。
3. 等大家都看到「已接入好友群」再启动游戏。房主在游戏里创建局域网房间，其他人搜房加入。如果游戏支持 IP 直连，点房主昵称就能复制对方的虚拟 IP。
4. 想聊天就和队友进同一个语音房，点「开启麦克风」。进房和换房时默认静音。

关闭窗口时，唠蒯默认收进托盘。联机和语音会继续，关窗口前开着的麦克风也不会自动静音。要彻底退出，右键托盘里的黄色声波图标，选「退出唠蒯并断开联机」。

---

<details>
<summary>怎么切换自由说话和按键说话？</summary>

在「按键设置」里给「按住说话」和「切换说话模式」绑定不同的键，点「保存按键」。进房后按一下切换键就能更换模式。切换模式不会解除静音，按键说话也要先开麦。

打开设置或最后一名队友离开时，麦克风开关保持原样。独处时暂停采集，队友回来后按原模式恢复。

</details>

<details>
<summary>队友听到自己的回声，谁来调麦克风？</summary>

用音响的人先换耳机试试。如果继续用音响，把麦克风放得离音响远一些，在麦克风菜单打开「回声消除」。它用唠蒯播放的语音作参考，游戏等其他程序的外放声仍可能被麦克风收进去。

静音时点「试麦」可以录 5 秒语音并在本机回听，声音不会发给队友。

</details>

<details>
<summary>有人开游戏加速器后，语音断断续续怎么办？</summary>

让开加速器的人先退出对局，在「游戏联机设置」里点「断开联机以修改设置」，打开「加速器兼容模式」，保存后重新联机。其他人保持标准模式即可。

兼容模式会暂停自动打洞和互助转发。游戏和语音可能改走群节点，共享带宽，延迟也可能升高。如果仍然断续，双方都可以点「复制诊断」，记下游戏名和出问题的时间。

</details>

<details>
<summary>一直显示「本机网卡已就绪」，能进游戏吗？</summary>

这时还没连上群节点。先核对群密码和网络，再看[服务状态](https://status.ruikang.wang/)。管理服务暂时不可用时，已有连接可以继续，新连接需要等服务恢复。

</details>

<details>
<summary>游戏只能搜房，找不到房主怎么办？</summary>

双方先退出对局，在「游戏联机设置」里点「断开联机以修改设置」，打开「搜房辅助」，保存后重新联机再启动游戏。它只适用于部分游戏，也可能把其他软件的 UDP 广播转给全群，请只在可信的私人网络使用。

</details>

<details>
<summary>虚拟 IP 会变吗？可以用域名连接吗？</summary>

同一台电脑上沿用原来的 Windows 用户和本地配置，改昵称、重启或换解压目录都能保留虚拟 IP。给朋友发下载链接，别把自己的配置一起发过去。

游戏支持输入域名时，房主可以在「游戏联机设置」里设置设备名。连接方启用 MagicDNS 后，右键房主昵称即可核对并复制域名。MagicDNS 会修改 Windows 名称解析规则，默认关闭。

</details>

<details>
<summary>房间名单里的 P2P、队友和中继有什么区别？</summary>

P2P 表示双方直连。无法直连时，同房的第三名队友可以代转加密语音和游戏流量。互助默认开启，可在「游戏联机设置」里限制上传或关闭。「只联机」不参与互助。走中继时全群共享带宽，拥塞时可能丢包。常规线路不通时，客户端还可以通过 HTTPS 443 端口连接自建 DERP。整台服务器的出口用量接近套餐上限时，会先停用 DERP，直连不受这一步影响。

</details>

<details>
<summary>群主如何管理成员？</summary>

在「群管理」输入独立的管理密码。拖动昵称可以给成员换房，昵称旁的菜单可以禁麦、踢出成员或设置管理员。只有群主能撤销管理员。踢出会同时断开游戏和语音，3 分钟后该设备可以重连。请把管理密码和群密码分开保管。

</details>

<details>
<summary>如何升级？会打断正在玩的游戏吗？</summary>

11 版起，唠蒯会自动检查更新，也可以点左上角的版本号手动检查。客户端优先下载增量包，必要时下载完整程序。看到「退出后更新」可以先打完这局，再从托盘退出，下次启动就会用新版。只收进托盘不会安装更新。

10 版及更早版本需要手动升级一次。退出旧客户端，从[官网](https://voice.ruikang.wang/)下载最新压缩包，解压到新目录后运行。

</details>

---

当前版本的代码在 [friends](friends/README.md)。[桌面端](friends/desktop/README.md)使用 Tauri、Rust、React 和 TypeScript，语音使用 Opus 编码。异地联机、长时间通话和音频设备兼容性仍在测试。

[EasyTier 修改、构建与许可](friends/et/README.md) | [群管理服务](friends/control/README.md) | [更新与发布](friends/updates/README.md) | [官网源码](friends/website/README.md)

早期的 Electron 客户端、Gryt 和 SFU 已停用。需要追溯旧版本时，可查阅[历史源码与许可证](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/components)、[构建与测试记录](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/release)和[源码材料](https://github.com/Thankyou-Cheems/LaokuaiCloud/releases/tag/source-materials-20261013)。
