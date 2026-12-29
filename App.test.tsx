import { expect, open, test } from "nsh/test";

// 麦克风与模型加载走真实 Rust/系统设备，headless 测试用模块替身覆盖交互链路：
// 选语言（Select popup）→ 切模式（Tabs）→ 开始录音（轮询出字）→ 停止定稿。
test("录音开关、语言与模式切换", async () => {
  const app = await open("./App.tsx", {
    modules: {
      "tinyasr-gui-native": {
        "Asr.start": async () => "zh-Hans",
        "Asr.poll": {
          recording: true,
          level: 0.5,
          seconds: 1.2,
          committed: "你好",
          partial: "世界",
        },
        "Asr.stop": async () => "你好世界",
        "Asr.languages": () => ["zh-Hans", "zh-Hant", "yue"],
      },
    },
  });

  await app.waitFor("开始录音");
  expect(app.texts()).toContain("普通话（简体）");

  // 语言选择：打开 Select popup，选粤语
  await app.press("普通话（简体）");
  await app.waitFor("粤语");
  await app.press("粤语");
  expect(app.texts()).toContain("粤语");

  // 切到整段录音模式再切回实时
  await app.press("整段录音");
  expect(app.texts()).toContain("录完点停止，整段第二遍转写");

  // 开始录音 → 轮询显示流式文本
  await app.press("开始录音");
  await app.waitFor("停止");
  await app.waitFor("你好世界");

  // 停止 → 定稿全文
  await app.press("停止");
  await app.waitFor("已完成");
  await app.waitFor("开始录音");
});
