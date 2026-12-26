# Windows x64 更新

10 版和更早版本需要先从[官网](https://voice.ruikang.wang/)下载新版。退出旧客户端，在新目录解压并运行 Laokuai.exe。请勿清空设备身份文件。

从 11 版起，客户端在普通用户权限下启动时检查更新，界面运行期间每六小时复查。也可以点击左上角版本号。更新服务只提供静态文件。检查和下载不需要群密码、设备凭据或管理员权限。

客户端使用固定的 HTTPS 地址访问 channel.json。先校验 Ed25519 签名和通道，再比较版本。当前程序的 SHA-256 与更新包要求的基线一致，才会使用对应的 Zstandard 字典增量包。增量包不可用或损坏时改用完整程序包。解压前核对文件大小和摘要，解压后再次核对目标大小和 SHA-256。

正在语音房中时推迟发起包下载。程序正常退出时等待工作进程关闭，再切换主程序。同目录保留旧文件的 .bak 备份，切换失败时尝试恢复。收进托盘不会触发安装。手工恢复时先退出客户端，移开当前程序，再将备份改回 Laokuai.exe。程序只更新可执行文件，随包说明和许可文本可在对应版本的 ZIP 中查阅。

## 用 Edge 网页发布

仅允许通过 Microsoft Edge 管理 Cloudflare 时，使用 `browser_release.py` 分步发布。下文旧流程里的 `publish.ps1` 包含命令行部署和在线核对，此模式不要调用它。构建机沿用其 Python、Cargo 和本地工具环境，以下各步通过同一个 Python 解释器运行。

1. 确认正式频道清单和上次归档的 SHA-256 一致。用 `browser_release.py prepare` 在隔离目录构建，验签并检查增量回退。核对本批源码及版本提交。两套静态目录分别用于回退和新版本。
2. 用 `browser_release.py draft --observed 旧清单摘要` 同步已审核源码与标签，并在 GitHub 准备预发布草稿。13 版起，附件包括签名清单、完整包、增量包、ZIP 和 ZIP 校验文件。
3. 在 Edge 的原静态站项目中选择新部署，上传新版本完整的 assets 文件夹，保留历史文件和 _headers。核对目录、限额和目标域名后部署。不要上传仓库、工作目录或签名材料。用 Edge 复查线上文件、摘要和下载链接。若不一致，先恢复旧目录，不发布草稿。
4. 用 `browser_release.py finish --observed 新清单摘要` 校验源码和附件后公开预发布版，确认官网的两个下载地址均已更新。首次发布中断可用同一批清单续跑。

从 13 版开始，客户端在主源请求或清单校验失败时检查 GitHub 已公开的好友联机预发布版。只接受同一个发布公钥签名的对应清单。文件损坏或不可用时会换源重试，增量还原失败时仍可回退完整包。

## 原有命令行发布流程

先提交并核对准备公开的功能改动。保持工作区干净，不用修改版本号、打标签或创建 GitHub Release。在仓库根目录用 PowerShell 7.4 或更新版本执行一次。

~~~powershell
./friends/publish.ps1 -Publish
~~~

脚本只发布当前分支已提交的改动。它会将下一个版本号写进源码、锁文件和说明，生成版本提交，快进当前分支，并将该提交和对应标签一起推送到公开仓库的 main 和版本标签。仓库、账号、旧版、历史或标签有冲突时停止。只在本机审核过源码和依赖后运行。直接在 GitHub 网页上传附件不会触发本机签名。

| 命令 | 效果 |
| --- | --- |
| `./friends/publish.ps1 -Check` | 只读核对当前版本的 GitHub 标签、发布附件摘要、签名清单、Cloudflare 文件和官网链接 |
| `./friends/publish.ps1` | 用临时密钥在隔离目录构建下一版，测试后运行 Wrangler 预演，不推送、不部署 |
| `./friends/publish.ps1 -Publish` | 构建并发布下一版。遇到已有的未完成发布时继续原版 |

1. 构建前核对线上版本和原始 ZIP，用 [easytier.json](easytier.json) 校验本次使用的上游构建脚本、补丁、内置网络组件和配套许可。11 版原始 ZIP 仍用于历史归档和增量基线。群管理测试、TypeScript、Rust、界面启动、音频和联机组件解压自检都通过后，才会制作更新文件。
2. 从最近三个支持自动更新的版本中选取基线。Zstandard 增量包只有更小时才会保留。上一版必须能走增量。客户端测试逐个验证还原、签名和全量回退。正式发布使用 Windows 当前用户的 DPAPI 保护的 Ed25519 私钥。公钥见 desktop/src/update-public.txt。
3. 检查公开文件清单、摘要、单文件 25 MiB 和每次部署 2 万文件的上限。保留旧版不可变文件。构建使用本机资源，分发使用 [Workers 静态资源](https://developers.cloudflare.com/workers/static-assets/billing-and-limitations/) 和 [GitHub Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)。不启动云端构建、不启用按量付费存储。超出[免费限制](https://developers.cloudflare.com/workers/platform/limits/)时停止。
4. 上传 GitHub 草稿并核对附件。部署静态文件后回读线上清单、增量、全量、ZIP 和摘要。确认一致后公开预发布版，等待官网每五分钟一次的同步任务更新主下载和备用下载。

## 中断与恢复

网络或登录故障修复后重跑同一条发布命令。生成发布记录前失败可以重新构建。已生成的记录和原包保存在 `.local/publisher/pending`。重试会核对源码提交、标签、附件和线上清单，继续未完成的步骤。不要删除记录或用重新编译的包替换已发布的文件。如果已经部署了新清单，客户端可能已收到更新。需要修复时发布更高的版本。

完整发布后，保留 `.local/update-dist` 中的 11 版原件以及 `.local/publisher/v版本号` 的全部记录和原包。不要单独部署 11 版目录。缓存、发布机配置和私钥都不进入仓库。不要对已有通道运行私钥初始化命令。

## 发布机环境

沿用桌面构建环境、Git、已登录的 GitHub CLI 和 Wrangler。Python 3.12 需安装 cryptography 和 zstandard，脚本也会从 `.local/update-build` 加载依赖。仓库的 `.local/publisher-tools.json` 记录 python 可执行文件、node 所在目录和 wrangler 所属 npm 项目目录，字段名分别为 `python`、`node`、`wrangler`。凭据仍由 Windows 用户环境和原有工具保管。更换电脑前先安排密钥恢复、历史包迁移，并保留发布机的 `.local/embedded272`。每次发布都要校验这个目录里的七个文件。需要更换网络组件时，先在独立目录按 [EasyTier 构建说明](../et/README.md) 重新构建并验证，再一起更新源码、摘要和使用说明。
