import { describe, expect, test } from "bun:test";

import {
  DEMO_CONFLICTS,
  DEMO_EVAL_QUESTIONS,
  searchDemoMemories,
  summarizeDemoVault,
  runDemoEval,
} from "./demo-vault";

describe("demo vault state", () => {
  test("summary exposes the MVP operating loop counts", () => {
    expect(summarizeDemoVault()).toEqual({
      sources: 4,
      chunks: 42,
      memories: 18,
      openConflicts: 3,
      runningJobs: 1,
      mcpCallsToday: 12,
    });
  });

  test("search defaults to canonical memories and includes source citations", () => {
    const results = searchDemoMemories({
      query: "Why did Bowerbird choose local-first MCP?",
      canonicalOnly: true,
      limit: 3,
    });

    expect(results[0]?.memory.id).toBe("mem_decision_local_first");
    expect(results.every((result) => result.memory.canonicalStatus === "canonical")).toBe(true);
    expect(results[0]?.memory.sourceRefs[0]?.locator).toContain("docs/product/product-definition.md");
  });

  test("non-canonical search can include superseded conflict alternatives", () => {
    const results = searchDemoMemories({
      query: "idea draft prototype status",
      canonicalOnly: false,
      limit: 10,
    });

    expect(results.some((result) => result.memory.canonicalStatus === "superseded")).toBe(true);
  });

  test("eval report calculates the four MVP quality metrics", () => {
    const report = runDemoEval(DEMO_EVAL_QUESTIONS);

    expect(report.metrics).toEqual({
      retrievalHitRate: 0.83,
      citationAccuracy: 1,
      staleContextMissRate: 0.94,
      conflictSafeAnswerRate: 0.91,
    });
    expect(report.failureCases[0]?.question).toContain("当前项目状态");
  });

  test("demo conflicts keep both facts and a recommended canonical side", () => {
    expect(DEMO_CONFLICTS[0]?.factA.memoryId).toBe("mem_status_idea_draft");
    expect(DEMO_CONFLICTS[0]?.recommendedSide).toBe("b");
  });
});
