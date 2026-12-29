import { Text, View } from "nsh";

export function Badge(props: {
  text: string;
  tone?: "muted" | "primary" | "danger";
}) {
  const tone = props.tone ?? "muted";
  return (
    <View
      classList={{
        "border border-border bg-muted": tone === "muted",
        "bg-primary": tone === "primary",
        "bg-destructive": tone === "danger",
      }}
      class="flex-row items-center rounded-full px-2.5 py-1"
    >
      <Text
        classList={{
          "text-muted-foreground": tone === "muted",
          "text-primary-foreground": tone === "primary",
          "text-destructive-foreground": tone === "danger",
        }}
        class="text-xs font-medium"
      >
        {props.text}
      </Text>
    </View>
  );
}
