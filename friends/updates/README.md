# Windows x64 更新

10 版和更早版本需要先从[官网](https://voice.ruikang.wang/)下载新版。退出旧客户端，在新目录解压并运行 Laokuai.exe。请勿清空设备身份文件。

11 版在普通用户权限下启动时检查更新，界面运行期间每六小时复查。也可以点击左上角版本号。更新服务只提供静态文件。检查和下载不需要群密码、设备凭据或管理员权限。

客户端使用固定的 HTTPS 地址访问 channel.json。先校验 Ed25519 签名和通道，再比较版本。当前程序的 SHA-256 与更新包要求的基线一致，才会使用对应的 Zstandard 字典增量包。增量包不可用或损坏时改用完整程序包。解压前核对文件大小和摘要，解压后再次核对目标大小和 SHA-256。

正在语音房中时推迟发起包下载。程序正常退出时等待工作进程关闭，再切换主程序。同目录保留旧文件的 .bak 备份，切换失败时尝试恢复。收进托盘不会触发安装。手工恢复时先退出客户端，移开当前程序，再将备份改回 Laokuai.exe。程序只更新可执行文件，随包说明和许可文本可在对应版本的 ZIP 中查阅。

## 制作下一版

1. 更新桌面版本、界面显示、使用说明和打包目标，构建 Windows 包。保留已发布版本的原始 ZIP 和校验文件，不要用重新编译的文件代替。涉及网络组件时复核内置文件和许可证。
2. 发布工具使用 Python 3.12、cryptography 和 zstandard。签名密钥由发布者的 Windows 用户凭据保护，公钥固定在 desktop/src/update-public.txt。只有独立新通道首次初始化才用 --init。更换发布环境前妥善保管恢复材料。不要在 Git、构建产物或日志中存放私钥。
3. 在仓库根目录选定本版和可用旧版，指向空的输出目录。例如 11 版使用以下命令。

~~~powershell
python friends/updates/release.py --version 11 --previous 10 --output .local/update-dist
~~~

4. 设置 LK_TEST_DIST 为生成的 laokuai 目录绝对路径。在 friends/desktop 下用 cargo test --release --locked update::tests::real_release -- --ignored 核对真实增量和全量输出。检查版本和产物白名单。每个静态文件必须小于或等于 25 MiB。
5. 用 Wrangler 的 deploy --config friends/updates/wrangler.jsonc --dry-run 检查静态资源目录。发布时保留仍在使用的旧版静态包及其缓存规则，确保旧清单不会指向已删文件。按本次发布授权部署后，设置 LK_TEST_CDN 为 1 重跑上述测试。核对独立下载的 ZIP 摘要，再发布 GitHub 预发布版及源码标签。已发布的文件名不可用来发布不同的字节。
6. 网站从 GitHub Releases 选取最新可用的 Windows x64 ZIP。备用下载还会检查镜像的校验文件和 ZIP 响应。官网不会替发布者签名，也不会把未签名的 GitHub 附件当成客户端更新。
