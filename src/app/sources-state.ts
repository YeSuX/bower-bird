import type { SourceRecord, SourceStatus, SourceType } from "@/lib/tauri";

export const SOURCE_TYPE_LABELS: Record<SourceType, string> = {
  markdown: "Markdown",
  pdf: "PDF",
  url: "URL",
  git_repo: "Git repo",
};

export const SOURCE_STATUS_LABELS: Record<SourceStatus, string> = {
  registered: "已登记",
  changed: "内容已变化",
  permission_revoked: "权限已撤销",
  failed: "导入失败",
};

export function sourceTitle(source: SourceRecord): string {
  return source.title?.trim() || source.uri;
}

export function sourceSubtitle(source: SourceRecord): string {
  if (source.uri.startsWith("file://")) {
    return source.uri.replace("file://", "");
  }

  return source.uri;
}

export function summarizeSourceCount(count: number): string {
  if (count === 0) {
    return "当前 vault 还没有资料";
  }

  return `${count} 个 source`;
}
