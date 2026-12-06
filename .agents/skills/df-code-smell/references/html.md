# HTML 代码规范与安全

## 规范

- 用语义化标签：`header` / `nav` / `main` / `section` / `footer`，不用一堆 `div`
- 每个 `img` 有 `alt`；装饰图用 `alt=""`
- 表单控件配 `label`（`for` 或包裹）
- 标题层级连续，不跳级
- 交互元素用 `button` 而不是给 `div` 绑点击
- 语言与字符集声明齐全：`lang`、`<meta charset>`
- 内联样式与内联事件不写，样式走 CSS、行为走脚本

## 安全

- **XSS**：服务端模板默认转义；不用 `innerHTML` 拼用户输入
- **CSP**：加 Content-Security-Policy，禁 `unsafe-inline` 与 `unsafe-eval`
- **外链**：`target="_blank"` 必须配 `rel="noopener noreferrer"`
- **iframe**：加 `sandbox`，只给必要权限
- **表单**：敏感字段关自动补全；提交走 HTTPS
- **第三方脚本**：用 SRI（`integrity`）或自托管

## 坏味道

| 坏味道 | 识别信号 | 改法 |
|---|---|---|
| div 汤 | 满屏 `div` 无语义 | 换语义标签 |
| 内联事件 | `onclick="..."` | 抽到脚本里绑定 |
| 缺失 alt | `<img src=...>` | 补 `alt` |
| 表单无 label | 只有 `placeholder` | 加 `label` |
| 重复结构 | 同一卡片复制多份 | 组件化 |
