# FlashBox

基于 Tauri 2、TypeScript 与 Rust 的 Flash 游戏容器。Windows 是主维护平台，提供 SWF 和 ZIP 导入、播放、收藏、自动存档及数据管理。Android 手机和平板共用 Ruffle 运行时和业务代码，使用底部导航和触摸手势。发行包不内置示例游戏。

## 文档入口

- [协作规则](AGENTS.md)
- [开发记录](开发记录.md)
- [架构与接口](docs/架构与接口.md)
- [前端文件说明](src/前端文件说明.md)
- [产品构思](产品与开发构思.md)
- [内核研究](Ruffle研究.md)
- [开发启动](../启动.cmd)

## 开发环境与命令

Windows、Node.js 22.12+、npm、Rust 1.90+、Windows C++ 编译工具及 WebView2 Runtime。依赖分别由 package-lock.json 和 src-tauri/Cargo.lock 锁定。

```powershell
npm ci
npm run dev              # 仅前端预览
npm run tauri -- dev     # 原生开发，启动.cmd 调用此流程
npm run build            # 类型检查与前端构建
npm run check:backend    # Rust 原生源码检查
npm run check:contracts  # 无桌面运行时的契约检查
```

开发服务固定为 127.0.0.1:1437。启动入口不自动安装依赖；原生开发会增量编译调试程序，不生成安装包。Tauri bundle 默认关闭。浏览器预览使用内置目录，持久化和目录操作由桌面端提供。

## 开发数据

Windows 调试版默认使用项目的 `.work/development`。数据父目录下的 `user-data` 保存设置、收藏和游戏资料／存档数据库。下载父目录下的 `offical`、`uesr` 分别存放平台和玩家游戏文件。Windows 更改父目录须先确认，迁移失败回退至原地址。

## 游戏库与播放

- Windows 将 SWF 或 ZIP 拖到主窗口即可导入。ZIP 支持读取 `game.json` 中的名称、简介、封面和截图。清单未指定图片时，导入器会查找 `logo.*` 和 `screenshot-*.png`。Downloader 导出的附属资源可随 ZIP 入库，由 Ruffle 在本地读取。
- 首页展示平台游戏，本地页展示玩家导入的游戏，收藏页可以同时展示两类。已安装但缺少 SWF 的记录仍可卸载，可选择保留或删除存档。
- Android 进入游戏时请求横屏，退出时恢复进入前的系统方向设置。播放页的「映射」支持点击、方向与动作、触屏射击及第一人称射击布局。方向和动作按键可以改绑、拖动、缩放或添加字母键，布局按游戏保存。初始布局来自清单中的操作说明和已知预设。

## 平台发行

| 平台 | 成品目录 | 存储与操作 |
| --- | --- | --- |
| Windows x64 | `outputs/Windows/` | 解压文件夹 ZIP 后运行 FlashBox.exe，默认使用 `%LOCALAPPDATA%\org.flashbox.desktop`。 |
| Android ARM64 | `outputs/Android/` | 安装签名 APK，最低 Android 9（API 28）。应用私有存储地址固定，设置中的文件夹按钮调用 Android 系统文件选择器，只读浏览。 |

Android 仅从服务器下载 offical- 平台游戏，不支持本地上传。Windows 可下载平台游戏并保留本地 SWF/ZIP 导入。首页轮播、游戏网格分页和详情截图支持横滑，首页上下滑可收起或恢复轮播。系统返回键优先退出全屏、关闭对话框或返回上一级。软件支持浅色、深色和跟随系统三种外观。首日目录采用按需下载，已安装游戏可以离线运行。

```powershell
npm run tauri -- build --no-bundle
npm run tauri -- android build --apk --target aarch64 --ci
```

Android 构建需要 JDK、Android SDK、NDK 和 Rust 的 `aarch64-linux-android` target。发布 APK 对齐后使用 FlashBox 专用密钥签名，签名材料存于工程外。两端发行构建都会排除示例游戏，开发预览仍可使用样例。

如果 Windows 禁止创建符号链接，Tauri 在编译出 Android 共享库后可能停在链接步骤。将 `src-tauri/target/aarch64-linux-android/release/libflashbox_lib.so` 复制到 `src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a/`，再从 `src-tauri/gen/android` 运行 `gradlew.bat :app:assembleArm64Release -x :app:rustBuildArm64Release`。仅在共享库已由当前源码编译成功时使用此步骤。

## 参考工程

[FlashGameDownloader](FlashGameDownloader/README.md) 保留独立 Git、Python 环境、工具、素材与历史，其内部启动入口继续有效，不参与新客户端编译。根目录唯一开发启动入口为启动.cmd。

专项文档和第三方许可证原位保留。修改器操作尚未开放。Windows 本体检查更新继续使用服务平台的 Tauri 签名协议，发行时配置公钥和清单；Android 本体通过同签名 APK 覆盖安装。游戏目录每天首次打开 FlashBox 时尝试同步一次，跨日未关闭时在首次启动游戏触发。详见[服务器游戏目录](docs/架构与接口.md#服务器游戏目录)。


