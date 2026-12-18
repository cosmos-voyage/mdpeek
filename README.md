# mdpeek

**基于 Rust + 系统原生 WebView 的极轻量本地 Markdown 阅读器**  
*Extremely lightweight local Markdown reader powered by Rust + system WebView.*

---

## ✨ 特性亮点

- **极致轻量、零运行时捆绑**：使用 `tao` + `wry` 直接调用系统自带 WebView（Windows WebView2 / macOS WebKit / Linux WebKitGTK），无需打包 Electron 或 Chromium。
- **开箱即用、完全离线**：内置所有渲染资源（含字体与脚本），断网环境下也可完整阅读：
  - **GFM 完整支持**：基于 `comrak`，支持表格、任务列表、删除线、脚注、自动链接与标题锚点。
  - **代码高亮**：基于 `syntect` 服务端高亮，自动匹配亮/暗两套主题配色。
  - **数学公式**：离线内置 **KaTeX**（支持 `$...$`、`$$...$$`、`\(...\)`、`\[...\]`）。
  - **流程图表**：按需懒加载 **Mermaid**（` ```mermaid ` 代码块），切换主题时自动重绘。
- **舒适的阅读体验**：
  - 自动提取多级标题生成侧边**大纲目录（TOC）**，支持滚动高亮联动（ScrollSpy）。
  - **文内搜索**、**热重载**（监听目录变化，兼容编辑器原子保存）、**拖放打开**、**缩放**与**亮/暗主题切换**。
- **跨平台文件关联**：附带 Windows / macOS / Linux 一键关联 `.md` 双击打开脚本。

---

## 🚀 快速开始

### 命令行与界面操作

```bash
# 直接打开指定 Markdown 文件
mdpeek path/to/file.md

# 或无参数启动后，将 .md 文件拖入窗口
mdpeek
```

也可直接用仓库内置的 [`sample.md`](sample.md) 测试公式、Mermaid 与代码高亮效果。

### 快捷键

| 快捷键 | 功能 |
| :--- | :--- |
| `Ctrl + O` / `Cmd + O` | 打开文件选择框 |
| `Ctrl + F` / `Cmd + F` | 打开文内搜索（`Enter` 下一个 / `Shift + Enter` 上一个） |
| `Ctrl + B` / `Cmd + B` | 展开 / 收起侧边大纲目录 |
| `Ctrl + =` / `Ctrl + -` / `Ctrl + 0` | 放大 / 缩小 / 重置页面缩放 |
| `Esc` | 关闭搜索栏 |

### 关联 `.md` 默认打开方式

- **Windows**（无需管理员权限）：构建 release 后运行 [`scripts/install-file-assoc.bat`](scripts/install-file-assoc.bat)
- **macOS**：运行 [`scripts/install-file-assoc-macos.sh`](scripts/install-file-assoc-macos.sh)
- **Linux**：运行 [`scripts/install-file-assoc-linux.sh`](scripts/install-file-assoc-linux.sh)

---

## 🛠️ 从源码构建

需要 Rust stable 工具链：

### Windows / macOS

```bash
cargo build --release --locked
```

Windows 下要求系统已安装 Edge WebView2 Runtime（Windows 10/11 通常已自带）。

### Linux（Ubuntu / Debian）

需先安装 WebKitGTK 与 GTK 开发依赖：

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev
cargo build --release --locked
```

运行测试：

```bash
cargo test --locked
```

---

## 🔒 安全边界

- 页面内启用严格 **CSP**（`default-src 'self'; script-src 'self'; connect-src 'none'`），拦截 Markdown 原生 HTML 中的内联脚本注入与外发网络请求。
- 自定义协议图片接口 `/img?p=...` 仅允许读取**常见图片扩展名**（`png`/`jpg`/`jpeg`/`gif`/`svg`/`webp`/`bmp`/`ico`/`avif`）且路径必须位于**当前打开文档所在目录树内**，阻止任意本地文件读取与路径穿越。

---

## 📄 License

本项目基于 [MIT License](LICENSE) 开源。内置离线前端库（KaTeX、Mermaid）的开源许可说明见 [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md)。
