// 开发服务使用独立固定端口，避免与其他桌面项目冲突。
import { defineConfig } from "vite";
export default defineConfig({
  clearScreen: false,
  publicDir: "assets/runtime",
  preview: { headers: { 'Access-Control-Allow-Origin': '*' } },
  server: {
    headers: { 'Access-Control-Allow-Origin': '*' },
    host: "127.0.0.1",
    port: 1437,
    strictPort: true,
    // 原生编译由 Tauri 监听，避免 Vite 触碰编译中的 DLL 及大型参考工程。
    watch: { ignored: ["**/src-tauri/**", "**/reference/**", "**/.work/**"] },
  },
  envPrefix: ["VITE_"],
  build: { target: "es2022" },
});

