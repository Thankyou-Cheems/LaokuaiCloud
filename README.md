# 唠蒯 · 好友联机

[下载 Windows x64 测试版 04](https://github.com/Thankyou-Cheems/LaokuaiCloud/releases/tag/v0.1.0-friends.4) · [使用说明](friends/使用说明.txt) · [源码与构建](friends/README.md)

在 Windows 上和朋友玩局域网游戏。群内共用一个游戏网络，语音分三个房间。进房默认静音，换房和退出语音都保留游戏连接。

## 第一次使用

1. 将测试包完整解压到私人电脑上的可写目录，运行 Laokuai.exe。群密码由群主私下提供。
2. 首次连接可从 GitHub 获取 [EasyTier 2.7.1](https://github.com/EasyTier/EasyTier/releases/tag/v2.7.1)，或导入同一版本的官方 Windows x86_64 压缩包。客户端会校验文件。
3. 确认 Windows 授权。EasyTier 会创建虚拟网卡并添加防火墙规则。只加入你信任的群，同一网络内的服务可能对好友可见。
4. 看到“已接入好友群”后即可联机。加入同一语音房，再点“开启麦克风”。使用耳机效果更好。

「在线好友」查看全群，进入频道后在另一个页签查看房间成员。切换名单不影响通话，默认窗口一屏可显示 12 行。列表显示麦克风与收听状态、P2P 或中继路径、往返延迟和探测丢包率。可单独调每个人的音量，开启动态响度均衡。点“按键设置”可修改丝瓜模式的三个 Squad 通话键，以及开麦、收听和按住说话的快捷键。

## 测试范围

语音由成员间传输，收听端混音。EasyTier 优先直连，中继默认按全群合计约 3 Mbps 限速。中继游戏和语音共享带宽，拥塞时会丢包。已做本机 12 节点回环与限速实验。真实异地进局、长时间开麦和设备兼容性仍在测试。掉线时可点“复制诊断”留存近期状态。

## 早期版本

本版代码位于 [friends](friends/)，不依赖原 Gryt / SFU。旧实验、组件、许可证与验收记录用于追溯，旧版结论不适用于本版。见 [旧版开发记录](HANDOFF.md)、[源码材料](https://github.com/Thankyou-Cheems/LaokuaiCloud/releases/tag/source-materials-20261013) 和 [历史清理记录](docs/history/2026-10-13-public-cleanup/README.md)。
