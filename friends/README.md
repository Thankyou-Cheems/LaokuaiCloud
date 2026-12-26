# 唠蒯 · 好友联机 15

[客户端源码和构建](desktop/README.md) · [使用说明](desktop/使用说明.txt) · [群管理服务](control/README.md)

## 联机和语音

使用同一群密码的好友共用一张 EasyTier 游戏网络。客户端先从 HTTPS 管理服务领取与设备身份绑定的地址，再使用该地址连接游戏网络。房间决定语音分发和[同房互助转发](et/README.md)范围，游戏网络依然全群共享。媒体使用虚拟网卡上的 UDP 39177 端口，每台客户端独立解码和混音。默认优先直连，允许走限速中继。无需部署 Gryt 或 SFU。

## 本地网络实验

先运行 ./friends/prepare.ps1 获取并校验 EasyTier 2.7.2。确保未设置 LK_TEST_SECRET 后，在仓库根目录运行下面的命令。

~~~powershell
node friends/probe.mjs
node friends/probe.mjs --direct
node friends/probe.mjs --bench
node friends/probe.mjs --compat
~~~

默认探针使用随机群密码、静态虚拟地址和本机回环节点，不创建 TUN。第一项强制中继，第二项测试直连和不同长度的 UDP 数据，第三项使用端口转发压测中继限速。第四项使用 .local/embedded272 内置组件，让一端打开兼容模式，另一端沿用普通模式，验证中继 UDP 数据。均不能替代两地真实游戏。使用云节点时，必须先取得本次联机测试授权。

## 云端

独立目录 /opt/stacks/laokuai-friends，目录权限 700。relay.sh 与 bin 下的 Linux x86_64 v2.7.2 两个官方可执行文件配套。secret.env 权限 600，仅一行 ET_NETWORK_SECRET，群密码支持 16 至 64 个英文字母、数字、下划线或短横线，建议随机生成，不写入仓库。只开放 TCP 11015、UDP 3478。若重启原有语音服务，需先处理 3478 端口冲突。旧的 Gryt / SFU 和社区管理组件已停用，保留私人 CheemsTier。

用 sh relay.sh status 查看状态。仅在维护窗口执行 sh relay.sh down 和 sh relay.sh up，前者检查容器标签后仅停删本容器。独立运行时换密码需要停服、更新私密文件、重新启动，再单独通知群成员。停止节点不会强制切断已建立的点对点连接。彻底下线需同时回收新建的云端 TCP 11015 放行规则。

RELAY_BYTES_PER_SECOND 默认 375000，同时传入 foreign-relay-bps-limit 和 instance-recv-bps-limit。按每秒字节数限速，未设月配额。这两项只限制 EasyTier 的速率。自建 DERP 另设出口限速，两种中继和同机其他业务都计入整机流量保护。中继游戏和语音共享预算，额外协议流量与突发使账单字节和应用载荷不同。超过预算会丢包。12 人同时持续说话且全部走中继可能超限。

## 可选 Web 控制台托管

节点可以沿用原有独立启动方式。若已配好 console.env、machine-id 与 managed 目录，启动脚本会从本机 TOML 加载实例，并通过私有配置端接受控制台下发。请勿提交或分发这些文件。每个节点需要独立的固定设备标识。游戏客户端不需要控制台账号。

托管模式使用 managed 目录中的实例配置。密码、端口与限速以该文件和运行状态为准。单改 secret.env 或 RELAY_BYTES_PER_SECOND 不会覆盖实例配置。Web 2.6.4 编辑再应用可能丢掉 foreign_relay_bps_limit，务必保留 instance_recv_bps_limit 并核对网络白名单、私有模式和接入端口。修改前确认有独立管理通道。

## 仍待实测

两台私人 Windows 电脑使用不同网络，先只联机，再进同房静音、轮流开麦、同时说话、切房、拔插设备，检查游戏不断线。记录进局状态和游戏时延，掉线时保留双方的复制诊断。检验首次授权、正常重启、断开后忘记密码、虚拟网卡与防火墙规则清理。再逐步增至 7–12 人，分别记录直连与中继人数、同时说话人数、游戏丢包和实际听感。旧版掉线原因尚未复现。
