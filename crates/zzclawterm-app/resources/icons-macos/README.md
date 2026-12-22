# ZzClawTerm 应用图标

[彩色 SVG 原稿](../../../../docs-site/static/img/zzclawterm.svg) 同时用于 README 和文档站。
`<g id="mark">` 内的路径定义闪电 Z 和终端提示符，路径坐标使用 1024 × 1024 画布，
不依赖变换或描边。应用运行时只使用这些路径，并按用户的图标颜色设置绘制背景。

修改原稿后，在已安装 PyGObject、GdkPixbuf、librsvg 的 SVG 加载器和 Pillow 的
Linux 环境中，从仓库根目录执行：

```sh
python3 scripts/release/generate_icons.py
```

将生成的资源与原稿一起提交。正常编译和打包直接读取这些文件，无需运行生成器。

- `../../assets/icons/logo.svg`：应用内和各平台动态着色的单色标志。
- `../icons/`：Linux PNG、Windows ICO、通用 ICNS 和 macOS 菜单栏的透明底黑色模板。
- 当前目录的 `icon.icns`：macOS 安装包专用，每边约 10% 透明留白，与运行时 Dock 图标一致。
