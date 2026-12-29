import { Text } from "nsh";
import { Tab, Tabs } from "nsh/base";

export function Segmented(props: {
  options: { value: string; label: string }[];
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  accessibilityLabel?: string;
}) {
  return (
    <Tabs
      accessibilityLabel={props.accessibilityLabel}
      indicatorClass="inset-y-1 rounded-full bg-primary"
      class="flex-row gap-1 rounded-full border border-border bg-muted p-1"
    >
      {props.options.map((o) => (
        <Tab
          selected={props.value === o.value}
          disabled={props.disabled}
          onPress={() => props.onChange(o.value)}
          class="flex-1 flex-row items-center justify-center rounded-full px-4 py-1.5 hover:opacity-90 active:opacity-75 focus-visible:ring-2 focus-visible:ring-ring"
        >
          <Text
            class="text-sm"
            classList={{
              "font-semibold text-primary-foreground": props.value === o.value,
              "text-muted-foreground": props.value !== o.value,
            }}
          >
            {o.label}
          </Text>
        </Tab>
      ))}
    </Tabs>
  );
}
