<script lang="ts">
  import { local } from "./model";
  interface Props {
    label: string;
    value: string | null;
  }

  let { label, value = $bindable() }: Props = $props();
  let parts = $derived(local(value).split("T"));
  function update(day: string, time: string) {
    value =
      day && time ? new Date(day + "T" + time).toISOString() : day || null;
  }
</script>

<div class="date">
  <span>{label}</span>
  <input
    aria-label={label + "日期"}
    type="date"
    value={parts[0]}
    onchange={(e) => update(e.currentTarget.value, parts[1])}
  />
  <input
    aria-label={label + "时刻"}
    type="time"
    disabled={!value}
    value={parts[1] || ""}
    onchange={(e) => update(parts[0], e.currentTarget.value)}
  />
</div>
