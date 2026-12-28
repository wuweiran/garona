import { beforeEach, afterEach, test, expect, vi } from "vitest";
import {
  cleanup,
  render,
  screen,
  fireEvent,
  waitFor,
} from "@testing-library/svelte";
import App from "./App.svelte";
import { markdown } from "./model";
const mock = vi.hoisted(() => ({
  invoke: vi.fn(),
  label: "main",
  changed: () => {},
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: mock.invoke }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: mock.label,
    setAlwaysOnTop: async () => {},
  }),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, cb: () => void) => {
    if (name === "changed") mock.changed = cb;
    return () => {};
  },
}));
const todo = {
  title: "准备材料",
  revision: 1,
  id: "one",
  description: "内容",
  status: "open",
  tags: [],
  scheduled: null,
  due: null,
  priority: null,
  statusNote: null,
  groupId: null,
  parentId: null,
};
function snapshot(revision = 1) {
  return {
    todos: [{ ...todo, revision }],
    groups: [],
    tags: [],
    lists: { today: ["one"], all: ["one"], overdue: [] },
  };
}
beforeEach(() => {
  localStorage.clear();
  mock.label = "main";
  mock.invoke.mockReset().mockResolvedValue(snapshot());
});
afterEach(cleanup);
test("小窗口输入法选词不提交，回车创建待办", async () => {
  mock.label = "widget";
  render(App);
  await screen.findByText(todo.title);
  const input = screen.getByPlaceholderText("添加待办");
  await fireEvent.input(input, { target: { value: "确认" } });
  await fireEvent.keyDown(input, { key: "Enter", isComposing: true });
  expect(mock.invoke.mock.calls.some((c) => c[0] === "edit")).toBe(false);
  await fireEvent.keyDown(input, { key: "Enter" });
  await waitFor(() =>
    expect(mock.invoke).toHaveBeenCalledWith("edit", {
      action: { kind: "save", patch: { title: "确认", groupId: null } },
    }),
  );
});
test("外部修改保留草稿，拒绝覆盖", async () => {
  render(App);
  await fireEvent.click(await screen.findByText(todo.title));
  const input = screen.getByLabelText("标题") as HTMLInputElement;
  await fireEvent.input(input, { target: { value: "未保存" } });
  mock.invoke.mockResolvedValue(snapshot(2));
  mock.changed();
  await screen.findByText(/当前草稿已保留/);
  expect(input.value).toBe("未保存");
  expect((screen.getByText("保存") as HTMLButtonElement).disabled).toBe(true);
});
test("编辑后带原始版本号保存", async () => {
  render(App);
  await fireEvent.click(await screen.findByText(todo.title));
  await fireEvent.input(screen.getByLabelText("标题"), {
    target: { value: "修改标题" },
  });
  await fireEvent.click(screen.getByText("保存"));
  await waitFor(() =>
    expect(mock.invoke).toHaveBeenCalledWith("edit", {
      action: expect.objectContaining({
        target: ["one", 1],
        patch: expect.objectContaining({ title: "修改标题" }),
      }),
    }),
  );
});
test("预览仅保留本地格式", () => {
  const out = markdown(
    "**正文** ![图片](https://example.org/p.png) <script>alert(1)</script>",
  );
  expect(out).toContain("<strong>正文</strong>");
  expect(out).not.toMatch(/script|https:|<img/);
});

test.each(["main", "widget"])("%s 空标题禁用添加", async (label) => {
  mock.label = label;
  render(App);
  await screen.findByText(todo.title);
  const button = screen.getByRole("button", {
    name: "添加待办",
  }) as HTMLButtonElement;
  const input = screen.getByPlaceholderText("添加待办");
  expect(button.disabled).toBe(true);
  for (const value of ["  ", "新任务", ""]) {
    await fireEvent.input(input, { target: { value } });
    expect(button.disabled).toBe(!value.trim());
  }
});
test("小窗口设置可调到两端，返回保留输入", async () => {
  mock.label = "widget";
  render(App);
  await screen.findByText(todo.title);
  const input = screen.getByPlaceholderText("添加待办") as HTMLInputElement;
  await fireEvent.input(input, { target: { value: "草稿" } });
  await fireEvent.click(screen.getByTitle("设置"));
  const slider = screen.getByRole("slider");
  for (const value of ["0", "100", "44"]) {
    await fireEvent.input(slider, { target: { value } });
    expect(localStorage.getItem("opacity")).toBe(value);
    expect(screen.getByText(value + "%")).toBeTruthy();
  }
  await fireEvent.click(screen.getByRole("button", { name: "返回" }));
  expect(screen.queryByRole("slider")).toBeNull();
  expect(input.value).toBe("草稿");
});
