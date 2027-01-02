# cozy-lofi-3D

[English](README.md) | **简体中文**

**悬浮在 Linux 或 Windows 桌面上的温馨 3D 小房间，里面住着一位小伙伴。**

**[在 itch.io 下载](https://gloomydog-game.itch.io/claude-chan-big-fat-fish-lofi-cozy-room)**，也可以从 [GitHub Releases](https://github.com/gloomydog/cozy-lofi-3D/releases) 下载。

小伙伴会自己看书、打字、吃零食、打瞌睡，窗外的光线也会随着你的时钟变化。你可以挪动家具、重刷墙面、放点 lo-fi 音乐，工作时就让它待在屏幕一角。

| 选择小伙伴 | 黄昏时 Claude 的房间 |
|:---:|:---:|
| <img src="docs/en/pick.webp" width="400" alt="选择界面，有 Claude 和 Deepseek 两位角色"> | <img src="docs/en/claude.webp" width="400" alt="Claude 在满是书的房间里用笔记本电脑打字"> |
| **白天时 Deepseek 的房间** | **夜晚时 Deepseek 的房间** |
| <img src="docs/en/fish.webp" width="400" alt="Deepseek 在蓝色房间的被炉旁吃饭"> | <img src="docs/en/fish-night.webp" width="400" alt="Deepseek 在串灯下的床上睡觉"> |
| **和室 (Washitsu)** | **英式庄园茶室 (Manor Tea Room)** |
| <img src="docs/washitsu.webp" width="400" alt="有榻榻米、障子和壁龛的日式房间"> | <img src="docs/manor.webp" width="400" alt="有壁炉和茶具的英式庄园房间"> |

## 特色

- **两位小伙伴，两个房间。** Claude 生活在书架之间，Deepseek 则往返于床和电饭煲之间。
- **两个主题房间。** 日式和室与英式庄园茶室已经放在 My Rooms 里，两位小伙伴都能入住。它们的墙面和地板样式可以在 **Colors** 标签页中用于任何房间。
- **自由自在地生活。** 它们会在家具间走动、坐下、看书、写字、喝茶、吃东西、打盹，眼睛还会跟着你的光标。放点音乐，说不定还会跳舞。
- **真实的时间。** 日光、灯光、窗外的景色和墙上的时钟都与你的本地时间一致。
- **房间编辑器。** 155 种家具、装饰和电脑设备，可以摆放、旋转、替换和换色。
- **窗户与房间大小。** 11 种窗户可以移动、缩放和重新上色，房间面积最多可以扩大到四倍。
- **七首内置曲目。** 全部实时合成，不含任何音频文件。
- **占用很小。** 参见[性能](#性能)。

## 打造自己的房间

按 `E` 打开编辑器。点击家具即可添加，也可以直接拖进房间，完成后保存到 **My Rooms**。编辑器界面为英文。

<img src="docs/en/edit.webp" width="820" alt="房间编辑器，右侧是家具目录">

每件家具都有可以单独上色的部分，墙面、地板和窗帘也一样。

窗户也是家具的一种：沿着任意一面墙拖动，墙上的开口和阳光都会跟着移动。**Size** 标签页可以调整所选窗户的大小，也可以把房间的边长设为 3.4 米到 6.8 米。

<img src="docs/wide.webp" width="820" alt="面积为原来四倍、装有多种窗户的房间">

| 随意换色 | 用目录中的家具搭建的房间 |
|:---:|:---:|
| <img src="docs/en/colors.webp" width="480" alt="带有色板和滑块的颜色面板"> | <img src="docs/en/custom.webp" width="350" alt="粉色条纹房间，Deepseek 睡在沙发上"> |

小伙伴会适应新的布局：绕开你摆放的东西，坐到够得着的沙发、床和椅子上。内置房间永远不会被覆盖。

## 下载

从 [Releases](https://github.com/gloomydog/cozy-lofi-3D/releases) 获取预编译的 x86_64 文件。

| 系统 | 文件 | 安装方法 |
|---|---|---|
| Debian 12 或更新、Ubuntu 22.04 或更新 | `cozy-room_0.2.0_amd64.deb` | `sudo apt install ./cozy-room_0.2.0_amd64.deb` |
| Arch Linux | `cozy-room-0.2.0-1-x86_64.pkg.tar.zst` | `sudo pacman -U cozy-room-0.2.0-1-x86_64.pkg.tar.zst` |
| 其他 Linux（glibc 2.34 或更新） | `cozy-lofi-3D-v0.2.0-x86_64-linux.tar.gz` | 解压后运行 `cozy-room` |
| Windows 10 或更新 | `cozy-lofi-3D-v0.2.0-x86_64-windows.zip` | 解压后打开 `cozy-room.exe` |

**Linux。** 安装软件包后，从应用菜单启动 **Cozy Room**，或运行 `cozy-room`。需要 Wayland 会话，不支持 X11。本程序在 KDE Plasma 6 上开发，其他合成器未经测试。

**Windows。** 需要 64 位 Windows 和支持 OpenGL 3.3 的显卡驱动。程序没有代码签名，首次运行时 SmartScreen 可能会发出警告。目前只在 Wine 下测试过，尚未在真正的 Windows 电脑上测试。

## 从源代码构建

你需要：

- 运行 Wayland 会话的 Linux
- 支持 edition 2024 的较新稳定版 Rust 工具链
- EGL、Wayland、xkbcommon 和 ALSA 库（`libEGL`、`libwayland-client`、`libwayland-egl`、`libxkbcommon`、`libasound`）

```sh
git clone https://github.com/gloomydog/cozy-lofi-3D.git
cd cozy-lofi-3D
cargo build --release
./target/release/cozy-room
```

`tools/build_linux.sh` 用于制作 Linux 软件包（需要 Podman），`tools/build_windows.sh` 用于在 Linux 上交叉编译 Windows 版本。两者都输出到 `target/dist`。

| 选项 | 含义 |
|---|---|
| `--char claude` / `--char deepseek` | 跳过选择界面 |
| `--size HEIGHT` | 窗口高度，单位为像素（默认 720） |
| `--hour 0-24` | 固定时间（默认为当前时间） |
| `--music`、`--track 1-7`、`--volume 0-1` | 启动时播放音乐、选择曲目、设置音量 |
| `--edit` | 与 `--char` 一起使用，启动后直接进入编辑器 |

## 操作

| 输入 | 动作 |
|---|---|
| 左键单击 | 打招呼，或让小伙伴走到那里 |
| 左键拖动 / 右键拖动 | 旋转房间 / 移动窗口 |
| 滚轮 | 调整大小 |
| `E` / `R` | 编辑房间 / 打开 My Rooms |
| `C` | 更换小伙伴 |
| `M` / `N` | 开关音乐 / 下一首 |
| `T` | 切换时间：当前、白天、傍晚、夜晚 |
| `Space` | 换一件事做 |
| `Esc`、`Q`、中键单击 | 退出 |

**编辑器中**

| 输入 | 动作 |
|---|---|
| 拖动家具 | 移动家具，放在上面的东西也会一起移动 |
| 滚轮或 `R` / 方向键 | 旋转 / 微调位置 |
| 选中窗户时使用滚轮 | 调整窗户大小 |
| `D` / `Delete` | 复制 / 删除 |
| `Z` / `Y` | 撤销 / 重做 |
| `S` / `Esc` | 保存到 My Rooms / 完成 |

**曲目：** Lofi Beats、Rainy Night、Morning Piano、Sleepy Ambient、Tatami Breeze、Afternoon Tea、Corner Cafe。

房间保存在 `~/.local/share/cozy-room/my-rooms.json`，Windows 上则为 `%APPDATA%\cozy-room\my-rooms.json`。

## 性能

在一台使用 AMD 显卡的 Linux 电脑上，以 720 像素高度测得：

| | CPU（单个核心） | 内存（PSS） |
|---|---|---|
| 平时 | 约 4% | 约 30 MB |
| 播放音乐 | 约 9% | 约 33 MB |
| 打开编辑器 | 约 5% | 约 44 MB |
| 最大的房间 | 约 5% | 约 30 MB |
| 在最大的房间打开编辑器 | 约 5% | 约 48 MB |

以上不包括显存。移动家具后烘焙光照时，占用会短暂升高。Windows 版本尚未测量，由于每一帧都要从 GPU 复制回来，占用会更高。光影只在布局改变时烘焙到顶点颜色中，在后台大约需要 3 秒（最大的房间约 6 秒），因此平时的画面不需要阴影渲染。画面变化较少时帧率会降到 20 fps，窗口被隐藏时会暂停绘制。

## 致谢：角色模型

**角色模型并非本项目原创，而是取自以下仓库：**

| 角色 | 来源 | 许可证 |
|---|---|---|
| Claude | [gloomydog/claude-chan-3D](https://github.com/gloomydog/claude-chan-3D) | [MIT](assets/claude-LICENSE) |
| Deepseek | [gloomydog/big-fat-fish-3D](https://github.com/gloomydog/big-fat-fish-3D) | [MIT](assets/fish-LICENSE) |

`assets/` 中的是这些模型的精简版，向后靠坐、伸手到桌面等额外姿势由程序添加。模型加载、头发物理和角色渲染的代码改编自 claude-chan-3D。房间、家具和音乐是为本项目制作的。

这是一个非官方的粉丝项目，与 Anthropic 和 DeepSeek 没有任何关联，也未获得其认可。

## 许可证

[MIT](LICENSE)
