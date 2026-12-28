<script lang="ts">
  import ArrowLeft from "lucide-svelte/icons/arrow-left";
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Plus from "lucide-svelte/icons/plus";
  import Search from "lucide-svelte/icons/search";
  import Pin from "lucide-svelte/icons/pin";
  import Settings2 from "lucide-svelte/icons/settings-2";
  import ExternalLink from "lucide-svelte/icons/external-link";
  import X from "lucide-svelte/icons/x";
  import ChevronRight from "lucide-svelte/icons/chevron-right";
  import ChevronDown from "lucide-svelte/icons/chevron-down";
  import MoreHorizontal from "lucide-svelte/icons/ellipsis";
  import Check from "lucide-svelte/icons/check";
  import CalendarDays from "lucide-svelte/icons/calendar-days";
  import Inbox from "lucide-svelte/icons/inbox";
  import CalendarClock from "lucide-svelte/icons/calendar-clock";
  import Clock from "lucide-svelte/icons/clock";
  import Folder from "lucide-svelte/icons/folder";
  import Archive from "lucide-svelte/icons/archive";
  import Slash from "lucide-svelte/icons/slash";
  import AlertCircle from "lucide-svelte/icons/alert-circle";
  import Tag from "lucide-svelte/icons/tag";
  import {
    views,
    status,
    editTarget,
    display,
    type Snapshot,
    type Group,
    type Todo,
  } from "./model";
  import Editor from "./Editor.svelte";
  const win = getCurrentWindow();
  const widget = win.label === "widget";
  const icons = [
    CalendarDays,
    Inbox,
    CalendarClock,
    AlertCircle,
    Clock,
    Folder,
    Archive,
    Slash,
  ];
  let data: Snapshot = $state({ todos: [], groups: [], tags: [], lists: {} });
  let view = $state(localStorage.getItem(win.label + "-view") || "today");
  let pinned = $state(localStorage.getItem("pinned") === "true");
  let opacity = $state(Number(localStorage.getItem("opacity") || 100));
  let theme = $state(localStorage.getItem("theme") || "system");
  let backButton = $state<HTMLButtonElement>();
  let settingsButton = $state<HTMLButtonElement>();
  async function setSettings(open: boolean) {
    settings = open;
    await tick();
    (open ? backButton : settingsButton)?.focus();
  }
  let settings = $state(false),
    query = $state(""),
    tag = $state(""),
    sort = $state("manual"),
    title = $state(""),
    error = $state(""),
    dirty = $state(false),
    busy = $state(false);
  let selected: Todo | null = $state(null);
  let parent: Todo | null = $state(null);
  let input: HTMLInputElement;
  let collapsed = $state(new Set<string>());
  let generation = 0;
  let dragged: Todo | Group | null = $state(null);
  function arrange(tasks: Todo[], sort: string, hidden: Set<string>) {
    const rank = { high: 0, medium: 1, low: 2 };
    if (sort === "priority")
      return tasks.sort(
        (a, b) =>
          (a.priority ? rank[a.priority] : 3) -
          (b.priority ? rank[b.priority] : 3),
      );
    if (sort === "due") return tasks.sort((a, b) => deadline(a) - deadline(b));
    const included = new Set(tasks.map((t) => t.id));
    return tasks
      .filter((t) => !t.parentId || !included.has(t.parentId))
      .flatMap((t) =>
        hidden.has(t.id)
          ? [t]
          : [t, ...tasks.filter((c) => c.parentId === t.id)],
      );
  }
  function deadline(t: Todo) {
    return t.due
      ? Date.parse(t.due.length === 10 ? t.due + "T23:59:59.999" : t.due)
      : Infinity;
  }
  async function refresh() {
    const n = ++generation;
    try {
      const next = await invoke<Snapshot>("snapshot");
      if (n !== generation) return;
      data = next;
      if (selected && !dirty) {
        const current = next.todos.find((t) => t.id === selected?.id);
        if (current?.revision !== selected.revision) selected = current ?? null;
      }
      if (
        !Object.hasOwn(views, view) &&
        !data.groups.some((g) => g.id === view)
      )
        view = "today";
      if (!data.tags.includes(tag)) tag = "";
    } catch (e) {
      error = String(e);
    }
  }
  function choose(t: Todo | null) {
    if (selected?.id === t?.id) return;
    if (dirty && !confirm("放弃未保存的修改？")) return;
    selected = t;
    dirty = false;
  }
  function switchView(key: string) {
    view = key;
    query = "";
    tag = "";
    parent = null;
    settings = false;
    localStorage.setItem(win.label + "-view", view);
  }
  async function submit(action: object) {
    if (busy) return false;
    busy = true;
    error = "";
    try {
      await invoke("edit", { action });
      await refresh();
      return true;
    } catch (e) {
      error = String(e);
      await refresh();
      return false;
    } finally {
      busy = false;
    }
  }
  function openMain(id?: string) {
    invoke("open_main", { id: id ?? null }).catch((e) => (error = String(e)));
  }
  onMount(() => {
    const listeners = [
      listen("changed", refresh),
      listen<string>("select-todo", async (e) => {
        await refresh();
        choose(data.todos.find((t) => t.id === e.payload) || null);
      }),
    ];
    if (widget) win.setAlwaysOnTop(pinned).catch((e) => (error = String(e)));
    const interval = setInterval(refresh, 60000);
    const sync = () => (theme = localStorage.getItem("theme") || "system");
    window.addEventListener("storage", sync);
    refresh();
    return () => {
      listeners.forEach((p) => p.then((stop) => stop()));
      clearInterval(interval);
      window.removeEventListener("storage", sync);
    };
  });
  async function add() {
    if (!title.trim() || busy) return;
    const patch = parent
      ? { title, parentId: parent.id }
      : { title, groupId: group?.id ?? null };
    if (await submit({ kind: "save", patch })) {
      title = "";
      parent = null;
      input.focus();
    }
  }
  async function toggle(t: Todo) {
    const ended = !data.lists.all.includes(t.id);
    const needs =
      !ended &&
      data.todos.some(
        (c) => c.parentId === t.id && data.lists.all.includes(c.id),
      );
    if (needs && !confirm("仍有未结束的子项，确认只完成父项？")) return;
    if (
      (await submit({
        kind: "save",
        target: editTarget(t),
        patch: { status: ended ? "open" : "completed" },
        confirm: needs,
      })) &&
      t.parentId &&
      !ended
    ) {
      const p = data.todos.find((p) => p.id === t.parentId);
      if (
        p &&
        data.lists.all.includes(p.id) &&
        !data.todos.some(
          (c) => c.parentId === p.id && data.lists.all.includes(c.id),
        ) &&
        confirm("子项均已结束。完成「" + p.title + "」？")
      )
        await toggle(p);
    }
  }
  function editGroup(g?: Group) {
    const name = prompt("分组名称", g?.name || "");
    if (name?.trim())
      submit({ kind: "group", name, target: g ? editTarget(g) : null });
  }
  function drop(dest: Group | Todo) {
    const src = dragged;
    dragged = null;
    if (!src || src.id === dest.id) return;
    // Moving down inserts after the destination. Moving up inserts before it.
    const position = (peers: (Group | Todo)[]) => {
      const from = peers.findIndex((p) => p.id === src.id);
      const to = peers.findIndex((p) => p.id === dest.id);
      return from < to ? (peers[to + 1]?.id ?? null) : dest.id;
    };
    if ("name" in src && "name" in dest)
      submit({
        kind: "group",
        target: editTarget(src),
        before: position(data.groups),
      });
    if ("title" in src && "title" in dest && sort === "manual") {
      const peers = data.todos.filter(
        (t) =>
          t.parentId === src.parentId &&
          (t.parentId || t.groupId === src.groupId),
      );
      if (!peers.some((t) => t.id === dest.id)) {
        error = "请在同一分组或同一父项下排序";
        return;
      }
      submit({
        kind: "move",
        target: editTarget(src),
        before: position(peers),
      });
    }
  }
  function pin() {
    win
      .setAlwaysOnTop(!pinned)
      .then(() => {
        pinned = !pinned;
        localStorage.setItem("pinned", String(pinned));
      })
      .catch((e) => (error = String(e)));
  }
  let group = $derived(data.groups.find((g) => g.id === view));
  let ids = $derived(new Set(data.lists[group ? "all" : view] || []));
  let index = $derived(new Map(data.todos.map((t) => [t.id, t])));
  let items = $derived(
    arrange(
      data.todos.filter(
        (t) =>
          ids.has(t.id) &&
          (!group || t.groupId === view) &&
          (!tag || t.tags.includes(tag)) &&
          [t.title, t.description, t.statusNote].some((s) =>
            s?.toLowerCase().includes(query.trim().toLowerCase()),
          ),
      ),
      sort,
      collapsed,
    ),
  );
</script>

<svelte:window
  onfocus={refresh}
  onkeydown={(e) => {
    if (settings && e.key === "Escape" && !e.defaultPrevented)
      setSettings(false);
  }}
/>
<div
  class={["shell", { widget, settings }]}
  data-theme={theme}
  style:--alpha={widget ? opacity + "%" : "100%"}
>
  {#if settings}
    <main class="preferences">
      <header data-tauri-drag-region={widget ? "" : undefined}>
        <button
          aria-label="返回"
          bind:this={backButton}
          onclick={() => setSettings(false)}><ArrowLeft /></button
        >
        <strong>设置</strong>
        <i data-tauri-drag-region={widget ? "" : undefined}></i>
        {#if widget}<button title="隐藏" onclick={() => win.hide()}
            ><X /></button
          >{/if}
      </header>
      <div class="options">
        <label
          >外观
          <select
            bind:value={theme}
            onchange={(e) =>
              localStorage.setItem("theme", e.currentTarget.value)}
          >
            <option value="system">跟随系统</option>
            <option value="light">浅色</option>
            <option value="dark">深色</option>
          </select>
        </label>
        {#if widget}
          <label for="opacity"
            >背景浓度<output for="opacity">{opacity}%</output></label
          >
          <input
            id="opacity"
            type="range"
            min="0"
            max="100"
            bind:value={opacity}
            style:--fill={opacity + "%"}
            oninput={(e) =>
              localStorage.setItem("opacity", e.currentTarget.value)}
          />
        {/if}
      </div>
    </main>
  {/if}
  {#if !widget}
    <aside>
      <div class="brand"><b><Check /></b>Garona</div>
      {#each Object.entries(views).map( ([key, label], i) => ({ key, label, Icon: icons[i] }) ) as { key, label, Icon }}
        <button class={{ active: view === key }} onclick={() => switchView(key)}
          ><Icon />{label}<i></i><small>{data.lists[key]?.length || ""}</small
          ></button
        >
      {/each}
      <div class="section">
        分组<i></i><button aria-label="新建分组" onclick={() => editGroup()}
          ><Plus /></button
        >
      </div>
      {#each data.groups as g}
        <div
          class="line"
          role="group"
          draggable="true"
          ondragstart={() => (dragged = g)}
          ondragend={() => (dragged = null)}
          ondragover={(e) => e.preventDefault()}
          ondrop={() => drop(g)}
        >
          <button
            class={["grow", { active: view === g.id }]}
            onclick={() => switchView(g.id)}
            ><Folder /><span>{g.name}</span></button
          >
          <button title="重命名" onclick={() => editGroup(g)}
            ><MoreHorizontal /></button
          >
        </div>
      {/each}
      <i></i><button
        bind:this={settingsButton}
        onclick={() => setSettings(true)}><Settings2 />设置</button
      >
    </aside>
  {/if}
  <main>
    <header data-tauri-drag-region={widget ? "" : undefined}>
      {#if widget}
        <select
          aria-label="切换视图"
          value={view}
          onchange={(e) => switchView(e.currentTarget.value)}
        >
          {#each Object.entries(views) as [key, label]}<option value={key}
              >{label}</option
            >{/each}
          {#each data.groups as g}<option value={g.id}>{g.name}</option>{/each}
        </select>
        <i data-tauri-drag-region></i>
        <button class={{ active: pinned }} title="置顶" onclick={pin}
          ><Pin /></button
        >
        <button
          title="设置"
          bind:this={settingsButton}
          onclick={() => setSettings(true)}><Settings2 /></button
        >
        <button title="打开主窗口" onclick={() => openMain()}
          ><ExternalLink /></button
        >
        <button title="隐藏" onclick={() => win.hide()}><X /></button>
      {:else}
        <h1>{group?.name || views[view as keyof typeof views]}</h1>
        <i></i>
        {#if group}<button
            class="danger"
            onclick={() => {
              if (group && confirm("删除分组并保留待办？"))
                submit({ kind: "removeGroup", target: editTarget(group) });
            }}>删除分组</button
          >{/if}
        <select aria-label="排序" bind:value={sort}
          ><option value="manual">手动排序</option><option value="due"
            >截止时间</option
          ><option value="priority">优先级</option></select
        >
      {/if}
    </header>
    {#if !widget}
      <div class="tools">
        <Search /><input
          type="search"
          placeholder="搜索当前列表"
          bind:value={query}
        />
        {#if data.tags.length}<Tag /><select
            aria-label="筛选标签"
            bind:value={tag}
            ><option value="">全部标签</option>{#each data.tags as s}<option
                value={s}>{s}</option
              >{/each}</select
          >{/if}
        {#if tag}<button
            onclick={() => {
              const s = prompt("标签名称", tag);
              if (s) submit({ kind: "tag", old: tag, new: s });
            }}>改名</button
          ><button
            onclick={() => {
              if (confirm("删除此标签及其关联？"))
                submit({ kind: "tag", old: tag });
            }}>删除</button
          >{/if}
      </div>
    {/if}
    <div class="rows">
      {#each items.map( (t) => ({ t, children: data.todos.filter((c) => c.parentId === t.id), ended: !data.lists.all.includes(t.id), late: data.lists.overdue.includes(t.id) }) ) as { t, children, ended, late } (t.id)}
        <div
          role="group"
          class={[
            "row",
            {
              child: t.parentId && items.some((p) => p.id === t.parentId),
              active: selected?.id === t.id,
            },
          ]}
          draggable={sort === "manual"}
          ondragstart={() => (dragged = t)}
          ondragend={() => (dragged = null)}
          ondragover={(e) => e.preventDefault()}
          ondrop={() => drop(t)}
        >
          <button
            class={["check", { ended }]}
            data-priority={t.priority}
            aria-label={(ended ? "重新打开" : "完成") + t.title}
            onclick={() => toggle(t)}
            >{#if ended}<Check />{/if}</button
          >
          <button class="task" onclick={() => choose(t)}>
            <span>{t.title}</span>
            {#if t.parentId || t.status !== "open" || t.statusNote || t.tags.length || t.scheduled}
              <small
                >{[
                  t.parentId && index.get(t.parentId)?.title,
                  t.status !== "open" && status[t.status],
                  t.statusNote,
                  ...t.tags.map((s) => "#" + s),
                  t.scheduled && "计划 " + display(t.scheduled),
                ]
                  .filter(Boolean)
                  .join(" · ")}</small
              >
            {/if}
          </button>
          {#if t.due}<small class={{ late }} title="截止时间"
              >{display(t.due)}</small
            >{/if}
          {#if children.length}<button
              title="展开或折叠"
              onclick={() => {
                if (collapsed.has(t.id)) collapsed.delete(t.id);
                else collapsed.add(t.id);
                collapsed = new Set(collapsed);
              }}
              >{children.filter((c) => !data.lists.all.includes(c.id))
                .length}/{children.length}{#if collapsed.has(t.id)}<ChevronRight
                />{:else}<ChevronDown />{/if}</button
            >{/if}
          {#if !t.parentId}<button
              class="sub"
              title="添加子待办"
              onclick={() => {
                parent = t;
                input.focus();
              }}><Plus /></button
            >{/if}
        </div>
      {:else}<div class="empty">暂无待办</div>{/each}
    </div>
    {#if parent}<button onclick={() => (parent = null)}
        >子项 · {parent.title}<X /></button
      >{/if}
    <footer>
      <button
        aria-label="添加待办"
        disabled={busy || !title.trim()}
        onclick={add}><Plus /></button
      >
      <input
        placeholder={parent ? "添加子待办" : "添加待办"}
        bind:this={input}
        bind:value={title}
        readonly={busy}
        onkeydown={(e) => {
          if (e.key === "Enter" && !e.isComposing && e.keyCode !== 229) add();
        }}
      />
    </footer>
  </main>
  {#if selected}{#key selected.id + ":" + selected.revision}
      <Editor
        original={selected}
        {data}
        {widget}
        {openMain}
        {submit}
        bind:dirty
        close={() => {
          dirty = false;
          selected = null;
        }}
      />
    {/key}{/if}
  {#if error}<button class="error" onclick={() => (error = "")}
      >{error}<X /></button
    >{/if}
</div>
