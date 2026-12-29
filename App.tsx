import { effect, Image, mount, Scroll, signal, Text, token, View, windowSize } from "nsh";
import { Window } from "nsh/desktop";
import { Asr } from "tinyasr-gui-native";
import playIcon from "./src/ui/assets/play.svg";
import stopIcon from "./src/ui/assets/stop.svg";
import { Badge } from "./src/ui/badge";
import { Button } from "./src/ui/button";
import { Segmented } from "./src/ui/segmented";
import { Select } from "./src/ui/select";

const LANGUAGES = [
  { value: "zh-Hans", title: "普通话（简体）" },
  { value: "zh-Hant", title: "普通话（繁体）" },
  { value: "yue", title: "粤语" },
];

const MODES = [
  { value: "live", label: "实时转写" },
  { value: "file", label: "整段录音" },
];

// windowSize 在类型上是 Accessor（可调用），但本版本运行时导出为 Size 对象、调用会报 not a function。
// 双模读取：是函数就调（保持响应式追踪），是对象就直接读属性，避免布局代码因窗口几何 API 崩溃。
function currentWidth(): number {
  const w: unknown = windowSize;
  const size = typeof w === "function" ? (w as () => { width: number })() : (w as { width: number });
  return size.width;
}

function App() {
  const lang = signal("zh-Hans");
  const mode = signal("live");
  const recording = signal(false);
  const busy = signal(false);
  const error = signal<string | null>(null);
  const committed = signal("");
  const partial = signal("");
  const level = signal(0);
  const seconds = signal(0);
  const status = signal("就绪");
  // 响应式：窗口宽 >= 900 走双列工作区，否则单列堆叠；内容宽封顶 1240 居中。
  const wide = () => currentWidth() >= 900;

  // 录音期间每 200ms 拉一次快照：电平、秒数与流式文本都从这里进界面。
  effect(() => {
    if (!recording()) return;
    const id = setInterval(() => {
      const s = Asr.poll();
      committed.set(s.committed);
      partial.set(s.partial);
      level.set(s.level);
      seconds.set(s.seconds);
      if (!s.recording) {
        recording.set(false);
        level.set(0);
        status.set("已停止");
      }
    }, 200);
    return () => clearInterval(id);
  });

  async function startRecording() {
    busy.set(true);
    error.set(null);
    committed.set("");
    partial.set("");
    seconds.set(0);
    level.set(0);
    status.set("正在加载模型…");
    try {
      const resolved = await Asr.start(mode(), lang());
      status.set(mode() === "live" ? "录音中 · 实时" : "录音中 · 整段");
      recording.set(true);
      void resolved;
    } catch (e) {
      error.set(e instanceof Error ? e.message : String(e));
      status.set("就绪");
    }
    busy.set(false);
  }

  async function stopRecording() {
    busy.set(true);
    status.set("正在定稿…");
    try {
      const text = await Asr.stop();
      committed.set(text);
      partial.set("");
      status.set("已完成");
    } catch (e) {
      error.set(e instanceof Error ? e.message : String(e));
      status.set("就绪");
    }
    recording.set(false);
    busy.set(false);
  }

  return (
    <View class="flex-1 bg-background">
      {/* 深炭顶栏：信号黄锚点 + 状态在输出卡头 */}
      <View class="flex-row items-center gap-3 bg-foreground px-5 py-3.5">
        <View class="size-4 rounded-[1px] bg-primary" />
        <View class="gap-0.5">
          <Text class="text-lg font-extrabold uppercase tracking-wide text-background">
            TinyASR
          </Text>
          <Text class="text-xs tracking-widest text-background/50">
            {"// INDUSTRIAL VOICE CONSOLE"}
          </Text>
        </View>
      </View>
      {/* 齐平内嵌 -45° 斜纹条 */}
      <View
        class="h-2 bg-card"
        style={{
          backgroundImage: `repeating-linear-gradient(-45deg, ${token("foreground")} 0px, ${token("foreground")} 5px, transparent 5px, transparent 11px)`,
        }}
      />

      <Scroll class="flex-1">
        <View class="w-full max-w-6xl self-center">
          <View class="flex-col gap-4 px-5 py-4">
          {/* 巨型刊头 + 技术读数 */}
          <View class="flex-row flex-wrap items-end justify-between gap-2">
            <Text class="text-5xl font-extrabold uppercase leading-none tracking-tight text-foreground/15">
              Voice
            </Text>
            <View class="items-end gap-1">
              <Text class="text-xs tracking-widest text-muted-foreground">REC TIME</Text>
              <Text class="text-3xl font-bold tabular-nums text-foreground">
                {`${seconds().toFixed(1)}s`}
              </Text>
            </View>
          </View>

          {/* 工作区：窄窗单列 / 宽窗左控制列 + 右输出列 */}
          <View class="flex-col gap-4" classList={{ "flex-row": wide() }}>
            <View class="flex-col gap-4" style={{ width: wide() ? 368 : undefined }}>
              {/* 语言 + 模式 */}
              <View class="flex-col gap-4">
                <View class="gap-1.5">
                  <Text class="text-xs font-medium tracking-widest text-muted-foreground">
                    语言 LANG
                  </Text>
                  <Select
                    items={LANGUAGES}
                    value={lang()}
                    onChange={(v) => lang.set(v)}
                    disabled={recording() || busy()}
                    accessibilityLabel="语言"
                    class="w-full"
                  />
                </View>
                <View class="gap-1.5">
                  <Text class="text-xs font-medium tracking-widest text-muted-foreground">
                    模式 MODE
                  </Text>
                  <Segmented
                    options={MODES}
                    value={mode()}
                    onChange={(v) => mode.set(v)}
                    disabled={recording() || busy()}
                    accessibilityLabel="模式"
                  />
                </View>
                <Text class="text-xs text-muted-foreground">
                  {mode() === "live" ? "边说边出字（流式 Session）" : "录完点停止，整段第二遍转写"}
                </Text>
              </View>

              {/* 01 录音卡 */}
              <View class="gap-4 rounded-[4px] border border-border bg-card p-5">
                <View class="flex-row items-center gap-2">
                  <View class="size-2 rounded-[1px] bg-primary" />
                  <Text class="text-xs font-semibold tracking-widest text-muted-foreground">
                    {"01 / INPUT"}
                  </Text>
                </View>
                <View class="flex-row items-center gap-4">
                  {recording() ? (
                    <Button
                      label="停止"
                      variant="stop"
                      size="lg"
                      icon={<Image src={stopIcon} class="size-4 tint-background" />}
                      disabled={busy()}
                      onPress={() => void stopRecording()}
                    />
                  ) : (
                    <Button
                      label="开始录音"
                      variant="primary"
                      size="lg"
                      icon={<Image src={playIcon} class="size-4 tint-primary-foreground" />}
                      disabled={busy()}
                      onPress={() => void startRecording()}
                    />
                  )}
                  <Text class="text-sm tabular-nums text-muted-foreground">
                    {`${Math.round(level() * 100)}%`}
                  </Text>
                </View>
                <View class="flex-row gap-1">
                  {Array.from({ length: 16 }, (_, i) => (
                    <View
                      class={`h-3 flex-1 rounded-[1px] ${level() * 16 > i ? "bg-foreground" : "bg-muted"}`}
                    />
                  ))}
                </View>
                <Text class="text-xs text-muted-foreground">
                  使用系统默认麦克风；普通话用普通话模型，粤语请切到「粤语」再录。
                </Text>
              </View>
            </View>

            {/* 02 结果卡：宽窗下 flex-1 撑满右列高度 */}
            <View class="min-h-48 flex-1 flex-col gap-3 rounded-[4px] border border-border bg-card p-5">
              <View class="flex-row items-center gap-2">
                <View class="size-2 rounded-[1px] bg-primary" />
                <Text
                  class="text-xs font-semibold tracking-widest text-muted-foreground"
                  role="header"
                >
                  {"02 / OUTPUT"}
                </Text>
                <View class="flex-1" />
                <Badge
                  text={status()}
                  tone={recording() ? "danger" : busy() ? "primary" : "muted"}
                />
              </View>
              {committed() || partial() ? (
                <Text class="text-base leading-relaxed text-foreground">
                  {committed()}
                  {partial()}
                </Text>
              ) : (
                <Text class="text-base text-muted-foreground">
                  按下「开始录音」后对着麦克风说话，文字会显示在这里。
                </Text>
              )}
            </View>
          </View>

          {error() ? (
            <View class="rounded-[4px] border border-destructive bg-destructive/10 p-4">
              <Text class="text-sm text-destructive">{error()}</Text>
            </View>
          ) : null}

          <Text class="text-xs tracking-widest text-muted-foreground">
            {"16KHZ MONO · SILERO VAD · INT4 ZIPFORMER · MODELS ./MODELS"}
          </Text>
          </View>
        </View>
      </Scroll>
    </View>
  );
}

mount(() => (
  <Window id="main" defaultSize={{ width: 1040, height: 680 }} minSize={{ width: 600, height: 520 }}>
    {App}
  </Window>
));
