import { Image, Text, View } from "nsh";
import { Select as BaseSelect } from "nsh/base";
import chevronDown from "./assets/chevron-down.svg";

export function Select(props: {
  items: { value: string; title: string }[];
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  accessibilityLabel?: string;
  class?: string;
}) {
  return (
    <BaseSelect
      items={props.items}
      value={props.value}
      onChange={({ value }) => {
        if (value) props.onChange(value);
      }}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      offset={4}
      popupClass="rounded-[4px] border border-border bg-popover p-1 text-popover-foreground shadow-md"
      backdropClass="bg-black/40"
      itemClass="rounded-[2px] px-2 py-1.5 text-sm focus:bg-accent focus:text-accent-foreground disabled:opacity-50"
      trigger={
        <View
          class={`h-9 flex-row items-center justify-between gap-2 rounded-[2px] border border-input bg-card px-3 hover:bg-accent active:opacity-90 focus-visible:ring-2 focus-visible:ring-ring ${props.class ?? ""}`}
        >
          <View class="h-4 w-1 rounded-[1px] bg-primary" />
          <Text class="text-sm text-foreground">{props.items.find((i) => i.value === props.value)?.title ?? props.value}</Text>
          <Image src={chevronDown} class="size-4 tint-muted-foreground" />
        </View>
      }
    />
  );
}
