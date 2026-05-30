import { describe, expect, test } from "bun:test";

import {
  sourceSubtitle,
  sourceTitle,
  summarizeSourceCount,
  SOURCE_STATUS_LABELS,
  SOURCE_TYPE_LABELS,
} from "./sources-state";
import type { SourceRecord } from "@/lib/tauri";

const source: SourceRecord = {
  id: "src_test",
  source_type: "markdown",
  uri: "file:///tmp/project.md",
  title: "project.md",
  content_hash: "hash",
  imported_at: "2026-05-30T00:00:00Z",
  updated_at: "2026-05-30T00:00:00Z",
  status: "registered",
  metadata_json: "{}",
};

describe("sources-state", () => {
  test("source 类型和状态有面向用户的中文标签", () => {
    expect(SOURCE_TYPE_LABELS.markdown).toBe("Markdown");
    expect(SOURCE_TYPE_LABELS.git_repo).toBe("Git repo");
    expect(SOURCE_STATUS_LABELS.registered).toBe("已登记");
    expect(SOURCE_STATUS_LABELS.permission_revoked).toBe("权限已撤销");
  });

  test("source title 优先使用 title，缺失时回退到 uri", () => {
    expect(sourceTitle(source)).toBe("project.md");
    expect(sourceTitle({ ...source, title: null })).toBe("file:///tmp/project.md");
  });

  test("本地文件 subtitle 隐藏 file 协议前缀", () => {
    expect(sourceSubtitle(source)).toBe("/tmp/project.md");
    expect(sourceSubtitle({ ...source, uri: "https://example.com" })).toBe(
      "https://example.com",
    );
  });

  test("source 数量摘要区分空状态", () => {
    expect(summarizeSourceCount(0)).toBe("当前 vault 还没有资料");
    expect(summarizeSourceCount(2)).toBe("2 个 source");
  });
});
