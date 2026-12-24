# 唠蒯好友联机官网

保留旧首页的奇丽叶原图。模板和静态资源服务于官网，群管理使用独立的 POST /friends/v1。部署时只替换旧首页和已退役的默认代理。web.caddy 是站点内的网页规则，不能覆盖整个虚拟主机或共享 Caddyfile。

update.py 从公开的 GitHub 发布记录按发布时间选择最新的 Windows x64 ZIP，包含好友测试版。上传未完成、草稿、无关客户端或文件名不匹配的记录会跳过。页面只链接到指定的仓库。Cloudflare 备用下载还需 GitHub 文件摘要匹配和 ZIP 检查通过。同步失败时保留最近一次可用页面。

运行 python -B -m unittest test_update 验证选择和回退。自动同步任务每五分钟运行一次。页面只包含静态文字、插画、链接和 Web Analytics，不收集群密码或设备信息。
