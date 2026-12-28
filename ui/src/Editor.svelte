<script lang="ts">
  import { untrack } from "svelte";

  import X from "lucide-svelte/icons/x";
  import Trash2 from "lucide-svelte/icons/trash-2";
  import ExternalLink from "lucide-svelte/icons/external-link";
  import {
    status,
    priority,
    markdown,
    editTarget,
    type Todo,
    type Snapshot,
  } from "./model";
  import DateField from "./DateField.svelte";
  interface Props {
    original: Todo;
    data: Snapshot;
    widget: boolean;
    close: () => void;
    openMain: (id: string) => void;
    submit: (action: object) => Promise<boolean>;
    dirty?: boolean;
  }

  let {
    original = $bindable(),
    data,
    widget,
    close,
    openMain,
    submit,
    dirty = $bindable(false),
  }: Props = $props();
  let draft = $state({ ...original });
  let tags = $state(untrack(() => draft.tags.join(", ")));
  let preview = $state(false);
  let latest = $derived(data.todos.find((t) => t.id === original.id));
  let conflict = $derived(latest?.revision !== original.revision);
  let children = $derived(data.todos.filter((t) => t.parentId === original.id));
  function reload() {
    if (!latest || !confirm("放弃草稿并读取最新内容？")) return;
    original = latest;
    draft = { ...latest };
    tags = draft.tags.join(", ");
    dirty = false;
  }
  async function save() {
    const {
      title,
      status,
      statusNote,
      description,
      priority,
      groupId,
      scheduled,
      due,
    } = draft;
    const patch = {
      title,
      status,
      statusNote: statusNote || null,
      description: description || null,
      priority,
      groupId,
      scheduled,
      due,
      tags: tags
        .split(/[,，]/)
        .map((t) => t.trim())
        .filter(Boolean),
    };
    const ending =
      status !== original.status && ["completed", "cancelled"].includes(status);
    const needs = ending && children.some((c) => data.lists.all.includes(c.id));
    if (needs && !confirm("仍有未结束的子待办，确认只结束父项？")) return;
    if (
      await submit({
        kind: "save",
        target: editTarget(original),
        patch,
        confirm: needs,
      })
    )
      close();
  }
  let cascade = $state(false);
  async function remove() {
    if (
      confirm(
        "永久删除「" +
          original.title +
          "」" +
          (cascade ? "及全部子项" : "") +
          "？",
      ) &&
      (await submit({ kind: "delete", target: editTarget(original), cascade }))
    )
      close();
  }
</script>

<form
  class="editor"
  onsubmit={(e) => {
    e.preventDefault();
    save();
  }}
  oninput={() => (dirty = true)}
  onchange={() => (dirty = true)}
>
  <header data-tauri-drag-region={widget ? "" : undefined}>
    <strong>待办详情</strong><i data-tauri-drag-region={widget ? "" : undefined}
    ></i>
    {#if widget}<button
        type="button"
        title="在主窗口打开已保存的版本"
        disabled={dirty}
        onclick={() => openMain(original.id)}><ExternalLink /></button
      >{/if}
    <button
      type="button"
      aria-label="关闭详情"
      onclick={() => {
        if (!dirty || confirm("放弃未保存的修改？")) close();
      }}><X /></button
    >
  </header>
  <div class="fields">
    {#if conflict}<div class="warning">
        {latest
          ? "其他窗口已修改，当前草稿已保留。"
          : "待办已删除，仍可复制草稿。"}
        {#if latest}<button type="button" onclick={reload}>读取最新版本</button
          >{/if}
      </div>{/if}
    <input
      class="heading"
      required
      aria-label="标题"
      bind:value={draft.title}
    />
    <div class="line">
      <select aria-label="状态" bind:value={draft.status}
        >{#each Object.entries(status) as [v, s]}<option value={v}>{s}</option
          >{/each}</select
      >
      <select aria-label="优先级" bind:value={draft.priority}
        ><option value={null}>无优先级</option
        >{#each Object.entries(priority) as [v, s]}<option value={v}
            >{s}优先级</option
          >{/each}</select
      >
      <select aria-label="分组" bind:value={draft.groupId}
        ><option value={null}>未分组</option>{#each data.groups as g}<option
            value={g.id}>{g.name}</option
          >{/each}</select
      >
    </div>
    <input placeholder="状态说明" bind:value={draft.statusNote} />
    <DateField label="计划" bind:value={draft.scheduled} />
    <DateField label="截止" bind:value={draft.due} />
    <input placeholder="标签，用逗号分隔" bind:value={tags} />
    <div class="line">
      <span>正文</span><i></i><button
        type="button"
        onclick={() => (preview = !preview)}>{preview ? "编辑" : "预览"}</button
      >
    </div>
    {#if preview}<article>{@html markdown(draft.description || "")}</article>
    {:else}<textarea placeholder="Markdown" bind:value={draft.description}
      ></textarea>{/if}
    {#if children.length}<label
        ><input type="checkbox" bind:checked={cascade} /> 删除时一并删除 {children.length}
        个子项</label
      >{/if}
  </div>
  <footer>
    <button type="button" class="danger" disabled={conflict} onclick={remove}
      ><Trash2 />删除</button
    ><i></i><button class="primary" disabled={conflict || !draft.title.trim()}
      >保存</button
    >
  </footer>
</form>
