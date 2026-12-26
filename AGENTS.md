先读 `HANDOFF.md` 和 `friends/README.md`。唯一开发目录为 `D:\Dev\LaokuaiCloud`。
旧 Task-6/owner 分工已结束。早期 Gryt、SFU、Electron 和 EasyTier 2.7.0 的构建及验收记录见交接文档中的固定快照。

- Windows 使用 PowerShell 7.4 或更新版本和 UTF-8 无 BOM。客户端在 `friends/desktop`，群管理在 `friends/control`，定制 EasyTier 及其来源在 `friends/et`。
- 保留游戏网络和语音房间的独立性。改动联机或语音后，按 `friends/desktop/README.md` 和 `friends/README.md` 核对客户端和回环测试。真实跨网、游戏和音频设备需要实机验证。
- 更新和分发见 `friends/updates/README.md`。保留原始更新包、签名材料、发布记录和网络组件。核对官网及更新流程时使用 `friends/publish.ps1 -Check`，演练时省略参数。
- Git 提交使用已有有效身份和英中双语 Conventional Commit。

## 操作边界

- 本轮可修改本地源码/文档、运行轻量检查、清理已核实的历史分支/工作树。
  清理前保存完整 bundle，核实未提交及忽略文件，恢复材料留在 `.local/`。
- 真实 profile、凭据、密码、原始机器日志不进入 Git；社区密码由用户在
  安全 UI 输入，不替换为邀请、管理员权限或设备共享凭据。
- 正常 UAC 不绕过；安装持久提权服务须单独明确批准。当前运行客户端、
  私人 CheemsTier、生产部署、TUN、驱动、防火墙/路由操作需具体运行范围。
- 用户已恢复开发、构建轻量绿色测试包、同步对应源码并公开
  `Thankyou-Cheems/LaokuaiCloud`。随后明确批准删除 GitHub 旧仓库并同名重建，
  用清理后的 main 和源码标签重新推送；本地旧备份保留且不得推入新仓库。
  公开前检查将公开的完整历史和材料，包引用精确版本对应源码，不内嵌源包。
  保留必要许可证/声明；不操作 i18n fork。持久服务安装仍需另行批准。
- 用户已明确批准修改提交历史以移除 Npcap 分发。先完整备份，再清除历史中
  3 个架构的 Packet.dll/Packet.lib；校验所有公开 refs，不扩大历史重写范围。
- 保留许可证、对应源码、来源和历史失败证据；文档整理不提升发布就绪状态。
- 同名重建后仓库为 PUBLIC。每次推送先核对目标仓库及将公开的改动；只推
  明确的分支/标签，不使用 mirror 推送本地 Codex 检查点或恢复引用。

旧流水记录可从 `HANDOFF.md` 中的历史文档查看，仅追溯时读取。其中临时任务分工和一次性许可不授权新运行。
