# 需求文档

## 简介

本文档描述客户端登录体验改进的需求，涵盖两个问题：

1. **记住密码功能**：客户端目前每次启动都需要重新输入密码，缺乏记住密码的能力，影响使用便利性。
2. **密码输入框圆点字符过宽**：密码输入框使用的遮罩字符（·）在当前字体下渲染宽度过大，导致视觉上密码位数显示失真，影响 UI 美观性与可读性。

## 术语表

- **客户端应用（Client_App）**：运行在用户本地的 egui 图形界面客户端，对应 `src/client/gui.rs` 中的 `客户端应用` 结构体。
- **配置文件（Config_File）**：位于 `config/配置文件.toml` 的 TOML 格式配置文件，由 `src/common/config.rs` 负责读写。
- **客户端节配置（Client_Config）**：配置文件中 `[客户端]` 节的结构体，对应 `客户端节配置`。
- **密码遮罩字符（Password_Mask_Char）**：密码输入框中用于替代明文字符显示的单个字符，当前由 egui 的 `TextEdit::password(true)` 默认提供。
- **记住密码（Remember_Password）**：在用户明确勾选后，将密码以加密方式持久化，下次启动时自动填充密码输入框。
- **登录页面（Login_Page）**：客户端启动后显示的登录界面，包含服务器地址、邮箱、密码输入框及登录按钮。
- **加密存储（Encrypted_Storage）**：使用对称加密算法（如 AES-GCM）对密码明文进行加密后再写入配置文件，密钥由本地机器标识派生，不在配置文件中明文保存密码原文。
- **邮箱组合框（Email_ComboBox）**：兼具文本输入与下拉列表功能的复合控件，允许用户直接输入邮箱或从已保存的邮箱列表中选择。
- **已保存账号列表（Saved_Accounts）**：配置文件中存储的所有曾勾选"记住密码"并成功登录的邮箱及其对应加密密码的集合。

---

## 需求

### 需求 1：记住密码（加密存储）

**用户故事：** 作为玩家，我希望客户端能安全地记住我的密码，以便每次启动时无需重新输入，同时不以明文方式保存密码，保障账号安全。

#### 验收标准

1. THE Client_App SHALL 在登录页面显示"记住密码"复选框。
2. WHEN 用户勾选"记住密码"并成功登录，THE Client_App SHALL 使用 Encrypted_Storage 机制对密码加密后，将邮箱与加密密码持久化保存至 Config_File 的 `[客户端]` 节，不得以明文形式写入密码原文。
3. WHEN 客户端启动且 Config_File 中存在已保存的邮箱与加密密码，THE Client_App SHALL 解密后自动填充登录页面的邮箱与密码输入框。
4. WHEN 用户取消勾选"记住密码"并点击登录，THE Client_App SHALL 从 Config_File 中清除该邮箱对应的加密密码字段。
5. IF Config_File 中的加密密码字段格式不合法、解密失败或读取失败，THEN THE Client_App SHALL 忽略该字段并以空密码启动，不显示错误弹窗。
6. THE Client_Config SHALL 新增 `记住密码` 布尔字段与 `已保存密码` 字符串字段（存储加密后的密文），默认值分别为 `false` 与空字符串。
7. WHEN 用户修改邮箱输入框内容，THE Client_App SHALL 清空密码输入框并取消"记住密码"勾选状态。
8. THE Encrypted_Storage SHALL 使用对称加密算法对密码明文进行加密，加密密钥由本地机器标识派生，不在 Config_File 中存储密钥或密码明文。
9. WHEN 对同一密码明文执行加密后再解密，THE Encrypted_Storage SHALL 还原出与原始明文完全相同的字符串（round-trip 属性）。

---

### 需求 3：邮箱组合框与已保存账号列表

**用户故事：** 作为玩家，我希望登录界面的邮箱输入框能列出我曾保存过的邮箱，以便快速选择账号登录，并能直观看出哪些账号有已保存的密码。

#### 验收标准

1. WHEN Config_File 中存在至少一条已保存的邮箱记录，THE Client_App SHALL 将登录页面的邮箱输入框渲染为 Email_ComboBox，支持手动输入与下拉选择两种方式。
2. WHEN Email_ComboBox 的下拉列表展开，THE Client_App SHALL 列出 Saved_Accounts 中所有已保存的邮箱条目。
3. WHEN Saved_Accounts 中某条邮箱记录对应有已保存的加密密码，THE Client_App SHALL 在下拉列表中以斜体加星号后缀（例如：`*example@mail.com*`）显示该邮箱条目，以区别于无已保存密码的条目。
4. WHEN 用户从 Email_ComboBox 下拉列表中选择一个有已保存密码的邮箱条目，THE Client_App SHALL 自动解密并填充对应的密码输入框，并勾选"记住密码"复选框。
5. WHEN 用户从 Email_ComboBox 下拉列表中选择一个无已保存密码的邮箱条目，THE Client_App SHALL 仅填充邮箱输入框，清空密码输入框，并取消"记住密码"勾选状态。
6. IF Config_File 中不存在任何已保存的邮箱记录，THEN THE Client_App SHALL 将邮箱输入框渲染为普通单行文本输入框，不显示下拉控件。
7. THE Client_Config SHALL 支持存储多条账号记录，每条记录包含邮箱字段与可选的加密密码字段，以支持 Email_ComboBox 的多账号列表功能。

---

### 需求 2：密码输入框遮罩字符优化

**用户故事：** 作为玩家，我希望密码输入框的遮罩字符视觉上紧凑、均匀，以便准确感知已输入的密码位数。

#### 验收标准

1. THE Client_App SHALL 在密码输入框中使用视觉宽度与普通 ASCII 字符相近的遮罩字符替代默认的全角圆点（·）。
2. WHEN 密码输入框处于密码模式（`password(true)`），THE Client_App SHALL 对每个输入字符显示一个等宽遮罩字符，使显示宽度与实际字符数一致。
3. THE Client_App SHALL 对登录页面与注册页面的所有密码输入框统一应用相同的遮罩字符方案。
4. IF 所选遮罩字符在当前字体（HarmonyOS Sans SC Semibold）下不可渲染，THEN THE Client_App SHALL 回退至 ASCII 星号字符（`*`）。
