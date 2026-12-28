import DOMPurify from "dompurify";
import { marked } from "marked";
export const views = {
  today: "今天",
  all: "全部待办",
  upcoming: "即将到来",
  overdue: "已逾期",
  waiting: "等待中",
  ungrouped: "未分组",
  completed: "已完成",
  cancelled: "已取消",
};
export const status = {
  open: "待处理",
  in_progress: "进行中",
  waiting: "等待中",
  completed: "已完成",
  cancelled: "已取消",
};
export const priority = { high: "高", medium: "中", low: "低" };
export interface RecordRef {
  id: string;
  revision: number;
}
export interface Group extends RecordRef {
  name: string;
}
export interface Todo extends RecordRef {
  title: string;
  description: string | null;
  status: keyof typeof status;
  statusNote: string | null;
  priority: keyof typeof priority | null;
  scheduled: string | null;
  due: string | null;
  tags: string[];
  groupId: string | null;
  parentId: string | null;
}
export interface Snapshot {
  todos: Todo[];
  groups: Group[];
  tags: string[];
  lists: Record<string, string[]>;
}
export function editTarget(t: RecordRef) {
  return [t.id, t.revision];
}
export function local(d: string | null) {
  if (!d) return "";
  if (d.length === 10) return d;
  const date = new Date(d);
  return new Date(date.getTime() - date.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
}
export function display(d: string) {
  return local(d).replace("T", " ");
}
export function markdown(text: string) {
  // Drop raw HTML before parsing into a DOM. Images and links render as text.
  const renderer = new marked.Renderer();
  renderer.html = () => "";
  renderer.image = renderer.link = ({ text }: { text: string }) =>
    text.replaceAll("&", "&amp;").replaceAll("<", "&lt;");
  return DOMPurify.sanitize(marked.parse(text, { async: false, renderer }), {
    ALLOWED_TAGS: [
      "p",
      "br",
      "strong",
      "em",
      "del",
      "pre",
      "code",
      "ul",
      "ol",
      "li",
      "blockquote",
      "h1",
      "h2",
      "h3",
      "h4",
      "h5",
      "h6",
      "table",
      "thead",
      "tbody",
      "th",
      "tr",
      "td",
      "hr",
      "input",
    ],
    ALLOWED_ATTR: ["type", "disabled", "checked"],
  });
}
