唠蒯的客户端、群管理、联机、官网和发布工具都在 [friends](friends/README.md) 下。构建桌面端见[构建说明](friends/desktop/README.md)，官网的下载入口由[同步脚本](friends/website/README.md)维护。

发布前先看[发布机配置和中断恢复](friends/updates/README.md)。在仓库根目录运行 `./friends/publish.ps1 -Check` 核对线上版本。省略参数会在临时目录使用临时密钥演练下一版，只有正式发布才使用 `-Publish`。通过 Edge 部署时按文档里的网页流程操作。

发布脚本会更新根目录 README 的预发布版链接。保留原始 ZIP、已签名的更新文件、固定的网络组件和未完成的发布记录。脚本使用最近三个支持自动更新的版本制作增量包。客户端按本机文件摘要选择增量包，无法还原时回退到完整包。

[13 版发布记录](friends/updates/notes/13.md)说明了官网选线和 GitHub 备用下载。跨网联机、多人外放和设备兼容性仍需实机验证。

---

旧版的客户端、Gryt 服务、SFU、网络实验和原生更新器已从主分支移出。对应源码和许可证可按原版本标签查阅。需要对照早期测试结论时，使用当时的提交和构建记录。

[旧版交接记录](https://github.com/Thankyou-Cheems/LaokuaiCloud/blob/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/HANDOFF.md) | [组件与许可证](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/components) | [实验](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/experiments) | [旧工具](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/tools) | [发布与验收](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/release)

[历史文档](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/docs) | [旧版提交映射](https://github.com/Thankyou-Cheems/LaokuaiCloud/tree/b1b072c35e4c3e2121a4d1aa6ea1c345a04f4ebc/docs/history/2026-10-13-public-cleanup) | [源码材料](https://github.com/Thankyou-Cheems/LaokuaiCloud/releases/tag/source-materials-20261013)
