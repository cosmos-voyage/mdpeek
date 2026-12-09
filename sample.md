# mdpeek 功能验证文档

这个文档覆盖 mdpeek 支持的所有渲染特性，用于人工验收。

## GFM 基础语法

**加粗**、*斜体*、~~删除线~~、`行内代码`，以及自动链接 https://tauri.app 。

> 引用块：极轻量 Markdown 阅读器。
> 第二行引用。

### 列表

1. 有序一
2. 有序二
   - 无序嵌套
   - 再来一条

### 任务列表

- [x] GFM 基础语法
- [x] 代码高亮
- [x] 数学公式
- [x] Mermaid 图表
- [ ] 发布 v1.0

### 表格

| 特性 | 方案 | 体积代价 |
| ---- | ---- | -------- |
| 渲染 | 系统 WebView | ~0 |
| 公式 | KaTeX 内嵌 | ~0.6 MB |
| 图表 | Mermaid 内嵌 | ~2.5 MB |

## 代码高亮

```rust
fn main() {
    let v: Vec<i32> = (0..10).filter(|x| x % 2 == 0).collect();
    println!("{v:?}"); // 偶数
}
```

```python
def fib(n):
    a, b = 0, 1
    for _ in range(n):
        a, b = b, a + b
    return a
```

## 数学公式

行内公式：质能方程 $E = mc^2$，以及欧拉恒等式 $e^{i\pi} + 1 = 0$。

块级公式（注意下划线不能被 Markdown 吃掉）：

$$
\int_{-\infty}^{+\infty} e^{-x^2} \, dx = \sqrt{\pi}, \qquad
\sum_{k=1}^{n} a_k b_k \le \|a\|_2 \, \|b\|_2
$$

## Mermaid 图表

```mermaid
flowchart LR
    A[打开 .md] --> B{包含图表?}
    B -- 是 --> C[懒加载 mermaid.js]
    B -- 否 --> D[直接渲染]
    C --> E[渲染 SVG]
    D --> F[完成]
    E --> F
```

```mermaid
sequenceDiagram
    participant U as 用户
    participant R as Rust
    participant W as WebView
    U->>R: 保存文件
    R->>R: notify 监听 (200ms 防抖)
    R->>W: setContent(html)
    W->>U: 自动刷新
```

## 层级标题（供大纲导航测试）

### 三级标题 A

内容 A。

#### 四级标题 A.1

内容 A.1。

### 三级标题 B

内容 B。

## 搜索测试

the quick brown fox jumps over the lazy dog。
The Quick Brown Fox 再次出现一次，供大小写不敏感搜索验证。

---

*文档结束。*
