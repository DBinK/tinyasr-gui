import { Text, View } from "nsh";
import { Button as BaseButton } from "nsh/base";
import type { JSX } from "nsh/jsx-runtime";

export type ButtonVariant = "primary" | "secondary" | "destructive" | "ghost" | "stop";
export type ButtonSize = "sm" | "md" | "lg";

const VARIANT_CLASS: Record<ButtonVariant, string> = {
  primary: "bg-primary transition-all duration-200 hover:rounded-[6px] hover:opacity-90",
  secondary: "border border-input bg-card hover:bg-accent",
  destructive: "bg-destructive hover:opacity-90",
  ghost: "hover:bg-accent",
  // 终末地双环胶囊：炭灰胶囊主体，靠外层 wrapper 的边框形成同心外环（见下）。
  stop: "rounded-full bg-foreground hover:opacity-90",
};

const VARIANT_TEXT: Record<ButtonVariant, string> = {
  primary: "text-primary-foreground",
  secondary: "text-foreground",
  destructive: "text-destructive-foreground",
  ghost: "text-foreground",
  stop: "text-background",
};

const SIZE_CLASS: Record<ButtonSize, string> = {
  sm: "h-8 px-3 text-sm",
  md: "h-9 px-4 text-sm",
  lg: "h-11 min-w-44 px-6 text-base",
};

export function Button(props: {
  label: string;
  variant?: ButtonVariant;
  size?: ButtonSize;
  disabled?: boolean;
  busy?: boolean;
  icon?: JSX.Element;
  onPress?: () => void;
  accessibilityLabel?: string;
  class?: string;
}) {
  const variant = props.variant ?? "secondary";
  const size = props.size ?? "md";
  const inner = (
    <BaseButton
      onPress={props.onPress}
      disabled={props.disabled}
      busy={props.busy}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      class={`flex-row items-center justify-center gap-2.5 rounded-[2px] active:opacity-75 focus-visible:ring-2 focus-visible:ring-ring ${VARIANT_CLASS[variant]} ${SIZE_CLASS[size]} ${props.class ?? ""}`}
    >
      <View class="flex-row items-center gap-2.5">
        {props.icon}
        <Text class={`font-semibold tracking-wide ${VARIANT_TEXT[variant]}`}>{props.label}</Text>
      </View>
    </BaseButton>
  );
  if (variant !== "stop") return inner;
  // 双环胶囊：外层 1px 边框环 + 4px 间隙，内层完整胶囊按钮。
  return (
    <View class="rounded-full border border-foreground/40 p-1">{inner}</View>
  );
}
