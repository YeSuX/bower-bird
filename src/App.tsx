import { useEffect, useRef, useState } from "react";
import {
  Activity,
  AlertCircle,
  Archive,
  BookOpenText,
  Boxes,
  CheckCircle2,
  ChevronRight,
  ClipboardCheck,
  Database,
  FileSearch,
  FileText,
  FolderOpen,
  GitBranch,
  KeyRound,
  Layers3,
  Link,
  LoaderCircle,
  Network,
  Play,
  RefreshCcw,
  RotateCcw,
  Search,
  Server,
  ShieldCheck,
  Sparkles,
  Split,
  SquarePen,
  TimerReset,
  TriangleAlert,
} from "lucide-react";

import {
  createRequestGate,
  createVaultFromPickedDirectory,
  openVaultFromPickedDirectory,
  type OnboardingError,
} from "@/app/onboarding-flow";
import { APP_SHELL_NAVIGATION } from "@/app/app-shell-state";
import {
  DEMO_EVAL_QUESTIONS,
  DEMO_JOBS,
  DEMO_MCP_CALLS,
  DEMO_SOURCES,
  DEMO_VAULT_MEMORIES,
  type DemoMemory,
  runDemoEval,
  summarizeDemoVault,
} from "@/app/demo-vault";
import {
  sourceSubtitle,
  sourceTitle,
  summarizeSourceCount,
  SOURCE_STATUS_LABELS,
  SOURCE_TYPE_LABELS,
} from "@/app/sources-state";
import { resolveStartupView, type StartupView } from "@/app/startup-state";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import {
  addLocalSource,
  addUrlSource,
  createVault,
  detectConflicts,
  exportVault,
  extractMemories,
  getAppBootState,
  listMcpClients,
  listSources,
  listSourceChunks,
  openExistingVault,
  parseSource,
  pickSourceFile,
  pickVaultDirectory,
  revokeMcpSourceScope,
  runEval,
  searchMemories,
  resolveConflict,
  rotateMcpClientToken,
  updateMcpClientScope,
  type AppBootState,
  type AppError,
  type ChunkRecord,
  type ConflictRecord,
  type EvalReport,
  type JobRecord,
  type MemoryRecord,
  type MemorySearchResult,
  type McpClientConfig,
  type SourceRecord,
  type VaultInfo,
} from "@/lib/tauri";
import { cn } from "@/lib/utils";

type BootStateLoader = () => Promise<AppBootState>;

type StartupPhase =
  | { view: "loading" }
  | { view: StartupView; state: AppBootState }
  | { view: "boot_error"; error: DisplayableError };

type DisplayableError = {
  title: string;
  message: string;
  detail?: string | null;
  recoveryHint?: string | null;
};

type AppProps = {
  bootStateLoader?: BootStateLoader;
};

type ActiveView =
  | "Sources"
  | "Search"
  | "Vault"
  | "Conflicts"
  | "MCP"
  | "Activity"
  | "Eval";

const unavailableReasonText: Record<
  Extract<AppBootState, { status: "vault_unavailable" }>["reason"],
  string
> = {
  missing: "上次打开的 vault 路径不存在",
  permission_denied: "当前系统权限无法访问该 vault",
  invalid_manifest: "vault manifest 无法通过校验",
};

const viewIcon: Record<ActiveView, typeof Database> = {
  Sources: FileText,
  Search,
  Vault: BookOpenText,
  Conflicts: Split,
  MCP: Server,
  Activity,
  Eval: ClipboardCheck,
};

function App({ bootStateLoader = getAppBootState }: AppProps) {
  const [phase, setPhase] = useState<StartupPhase>({ view: "loading" });

  useEffect(() => {
    let isActive = true;

    bootStateLoader()
      .then((state) => {
        if (!isActive) {
          return;
        }

        setPhase({
          view: resolveStartupView(state),
          state,
        });
      })
      .catch((error: unknown) => {
        if (!isActive) {
          return;
        }

        setPhase({
          view: "boot_error",
          error: toDisplayableError(error),
        });
      });

    return () => {
      isActive = false;
    };
  }, [bootStateLoader]);

  if (phase.view === "loading") {
    return <LoadingScreen />;
  }

  if (phase.view === "boot_error") {
    return <BootErrorScreen error={phase.error} />;
  }

  if (phase.view === "onboarding") {
    return (
      <OnboardingScreen
        recentVaults={
          phase.state.status === "needs_onboarding"
            ? phase.state.recent_vaults
            : []
        }
        onVaultCreated={(vault) => {
          setPhase({
            view: "app_shell",
            state: {
              status: "vault_ready",
              vault,
            },
          });
        }}
      />
    );
  }

  if (phase.view === "vault_unavailable") {
    return (
      <VaultUnavailableScreen
        state={
          phase.state as Extract<AppBootState, { status: "vault_unavailable" }>
        }
      />
    );
  }

  return (
    <AppShell
      state={phase.state as Extract<AppBootState, { status: "vault_ready" }>}
      onVaultChanged={(vault) => {
        setPhase({
          view: "app_shell",
          state: {
            status: "vault_ready",
            vault,
          },
        });
      }}
    />
  );
}

function LoadingScreen() {
  return (
    <main
      className="grid min-h-screen place-items-center bg-[linear-gradient(135deg,var(--background),var(--surface-warm))] p-6"
      aria-label="Bowerbird loading"
    >
      <Card className="w-full max-w-lg rounded-lg border-0 shadow-sm">
        <CardHeader>
          <Badge className="w-fit" variant="secondary">
            Bowerbird
          </Badge>
          <CardTitle className="text-2xl">正在读取本地上下文 vault</CardTitle>
          <CardDescription>
            应用正在检查本机配置、最近打开的 vault 和 manifest 有效性。
          </CardDescription>
        </CardHeader>
        <CardContent className="flex items-center gap-3 text-sm text-muted-foreground">
          <LoaderCircle className="size-4 animate-spin" aria-hidden="true" />
          <span>Loading desktop workspace...</span>
        </CardContent>
      </Card>
    </main>
  );
}

function OnboardingScreen({
  recentVaults,
  onVaultCreated,
}: {
  recentVaults: string[];
  onVaultCreated: (vault: VaultInfo) => void;
}) {
  const requestGateRef = useRef<ReturnType<typeof createRequestGate> | null>(
    null,
  );
  const [createState, setCreateState] = useState<
    | { status: "idle" }
    | { status: "picking" }
    | { status: "creating" }
    | { status: "failed"; error: OnboardingError }
  >({ status: "idle" });
  const isBusy =
    createState.status === "picking" || createState.status === "creating";

  if (requestGateRef.current === null) {
    requestGateRef.current = createRequestGate();
  }
  const requestGate = requestGateRef.current;

  async function handleCreateVault() {
    const result = await requestGate.run(async () => {
      setCreateState({ status: "picking" });

      const outcome = await createVaultFromPickedDirectory({
        pickVaultDirectory: async () => {
          const pickedDirectory = await pickVaultDirectory();

          if (pickedDirectory !== null) {
            setCreateState({ status: "creating" });
          }

          return pickedDirectory;
        },
        createVault,
      });

      if (outcome.status === "created") {
        onVaultCreated(outcome.vault);
        return;
      }

      if (outcome.status === "failed") {
        setCreateState({
          status: "failed",
          error: outcome.error,
        });
        return;
      }

      setCreateState({ status: "idle" });
    });

    if (result.status === "skipped") {
      return;
    }
  }

  return (
    <main className="min-h-screen bg-[linear-gradient(135deg,var(--background),var(--surface-warm))] p-6">
      <section className="mx-auto grid min-h-[calc(100vh-3rem)] max-w-6xl content-center gap-8">
        <div className="grid gap-8 lg:grid-cols-[1.1fr_0.9fr] lg:items-end">
          <div className="space-y-5">
            <Badge className="w-fit" variant="secondary">
              Local-first desktop context vault
            </Badge>
            <h1 className="max-w-3xl text-5xl font-semibold leading-tight tracking-normal text-balance">
              Turn scattered project evidence into cited AI context.
            </h1>
            <p className="max-w-2xl text-base leading-7 text-muted-foreground">
              Bowerbird 在本机维护 Memory Vault：导入资料、解析切块、抽取 facts、处理冲突，然后通过 MCP 授权给外部 AI 工具调用。
            </p>
          </div>

          <div className="rounded-lg border bg-card p-4 shadow-sm">
            <div className="grid gap-3">
              {[
                ["1", "Choose vault", "创建 bowerbird.sqlite、indexes、sources 和 config。"],
                ["2", "Authorize sources", "显式授权 Markdown、PDF、URL 和本地 repo。"],
                ["3", "Run MCP", "把带引用、分数和权限边界的上下文交给 AI。"],
              ].map(([step, title, description]) => (
                <div className="flex gap-3" key={step}>
                  <div className="grid size-8 shrink-0 place-items-center rounded-lg bg-primary text-sm font-semibold text-primary-foreground">
                    {step}
                  </div>
                  <div>
                    <p className="font-medium">{title}</p>
                    <p className="text-sm text-muted-foreground">{description}</p>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>

        <div className="grid gap-4 md:grid-cols-3">
          <FeatureCard
            description="Vault、manifest、索引和权限配置都落在用户选择的本机目录。"
            icon={Database}
            title="本地优先"
          />
          <FeatureCard
            description="每条 memory 都显示 quote、locator、freshness 和 confidence。"
            icon={ShieldCheck}
            title="证据优先"
          />
          <FeatureCard
            description="Search、MCP 和 Eval 共用同一套可信上下文。"
            icon={Network}
            title="AI 可调用"
          />
        </div>

        <Card className="rounded-lg">
          <CardHeader>
            <CardTitle className="text-lg">Vault 入口</CardTitle>
            <CardDescription>
              选择一个空目录后，Bowerbird 会初始化 manifest、config 和本地数据库。
            </CardDescription>
            <CardAction>
              <Badge variant="outline">{recentVaults.length} recent</Badge>
            </CardAction>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="flex flex-wrap gap-3">
              <Button disabled={isBusy} onClick={handleCreateVault}>
                {isBusy ? (
                  <LoaderCircle className="animate-spin" />
                ) : (
                  <Archive />
                )}
                {createState.status === "picking"
                  ? "选择目录中"
                  : createState.status === "creating"
                    ? "正在创建 vault"
                    : "选择目录并创建 vault"}
              </Button>
              <Button disabled variant="outline">
                <FolderOpen />
                打开已有 vault
              </Button>
            </div>

            {createState.status === "failed" ? (
              <Alert variant="destructive">
                <AlertCircle aria-hidden="true" />
                <AlertTitle>{createState.error.title}</AlertTitle>
                <AlertDescription className="space-y-2">
                  <p>{createState.error.message}</p>
                  {createState.error.detail ? (
                    <p className="break-all">{createState.error.detail}</p>
                  ) : null}
                  {createState.error.recoveryHint ? (
                    <p>{createState.error.recoveryHint}</p>
                  ) : null}
                </AlertDescription>
              </Alert>
            ) : null}
          </CardContent>
        </Card>
      </section>
    </main>
  );
}

function VaultUnavailableScreen({
  state,
}: {
  state: Extract<AppBootState, { status: "vault_unavailable" }>;
}) {
  return (
    <main className="grid min-h-screen place-items-center bg-background p-6">
      <Card className="w-full max-w-2xl rounded-lg">
        <CardHeader>
          <Badge className="w-fit" variant="destructive">
            Vault unavailable
          </Badge>
          <CardTitle className="text-2xl">无法恢复上次打开的 vault</CardTitle>
          <CardDescription>
            {unavailableReasonText[state.reason]}。Bowerbird
            没有进入主界面，避免后续检索使用过期或无效上下文。
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-5">
          <Alert variant="destructive">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Last vault path</AlertTitle>
            <AlertDescription className="break-all">
              {state.last_vault_path}
            </AlertDescription>
          </Alert>

          {state.recent_vaults.length > 0 ? (
            <div className="space-y-2">
              <p className="text-sm font-medium">Recent vaults</p>
              <div className="grid gap-2">
                {state.recent_vaults.map((path) => (
                  <code
                    className="rounded-md border bg-muted px-3 py-2 text-xs break-all text-muted-foreground"
                    key={path}
                  >
                    {path}
                  </code>
                ))}
              </div>
            </div>
          ) : null}

          <div className="flex flex-wrap gap-3">
            <Button disabled>
              <FolderOpen />
              重新选择 vault
            </Button>
            <Button disabled variant="outline">
              <Archive />
              创建新 vault
            </Button>
          </div>
        </CardContent>
      </Card>
    </main>
  );
}

function BootErrorScreen({ error }: { error: DisplayableError }) {
  return (
    <main className="grid min-h-screen place-items-center bg-background p-6">
      <Alert className="w-full max-w-2xl" variant="destructive">
        <AlertCircle aria-hidden="true" />
        <AlertTitle>{error.title}</AlertTitle>
        <AlertDescription className="space-y-2">
          <p>{error.message}</p>
          {error.detail ? <p className="break-all">{error.detail}</p> : null}
          {error.recoveryHint ? <p>{error.recoveryHint}</p> : null}
        </AlertDescription>
      </Alert>
    </main>
  );
}

export function AppShell({
  state,
  onVaultChanged,
}: {
  state: Extract<AppBootState, { status: "vault_ready" }>;
  onVaultChanged: (vault: VaultInfo) => void;
}) {
  const { vault } = state;
  const [activeView, setActiveView] = useState<ActiveView>("Sources");
  const [switchState, setSwitchState] = useState<
    | { status: "idle" }
    | { status: "picking" }
    | { status: "opening" }
    | { status: "failed"; error: OnboardingError }
  >({ status: "idle" });
  const [mcpRunning, setMcpRunning] = useState(true);
  const requestGateRef = useRef<ReturnType<typeof createRequestGate> | null>(
    null,
  );
  const summary = summarizeDemoVault();
  const isSwitching =
    switchState.status === "picking" || switchState.status === "opening";

  if (requestGateRef.current === null) {
    requestGateRef.current = createRequestGate();
  }
  const requestGate = requestGateRef.current;

  async function handleSwitchVault() {
    const result = await requestGate.run(async () => {
      setSwitchState({ status: "picking" });

      const outcome = await openVaultFromPickedDirectory({
        pickVaultDirectory: async () => {
          const pickedDirectory = await pickVaultDirectory();

          if (pickedDirectory !== null) {
            setSwitchState({ status: "opening" });
          }

          return pickedDirectory;
        },
        openExistingVault,
      });

      if (outcome.status === "opened") {
        setSwitchState({ status: "idle" });
        onVaultChanged(outcome.vault);
        return;
      }

      if (outcome.status === "failed") {
        setSwitchState({
          status: "failed",
          error: outcome.error,
        });
        return;
      }

      setSwitchState({ status: "idle" });
    });

    if (result.status === "skipped") {
      return;
    }
  }

  return (
    <main className="min-h-screen bg-background text-foreground">
      <div className="grid min-h-screen grid-cols-1 lg:grid-cols-[248px_1fr]">
        <aside className="border-b bg-sidebar p-4 lg:border-r lg:border-b-0">
          <div className="flex items-center gap-3">
            <div className="grid size-9 place-items-center rounded-lg bg-primary text-primary-foreground">
              <Sparkles className="size-4" aria-hidden="true" />
            </div>
            <div>
              <p className="text-sm font-semibold">Bowerbird</p>
              <p className="text-xs text-muted-foreground">Memory Vault</p>
            </div>
          </div>

          <Separator className="my-4" />

          <nav className="grid gap-1.5" aria-label="Bowerbird sections">
            {APP_SHELL_NAVIGATION.map((item) => {
              const view = item.label as ActiveView;
              const Icon = viewIcon[view];
              const isActive = activeView === view;

              return (
                <Button
                  className={cn(
                    "h-auto justify-between gap-3 px-2.5 py-2",
                    isActive ? "bg-sidebar-accent text-sidebar-accent-foreground" : "",
                  )}
                  key={item.label}
                  onClick={() => setActiveView(view)}
                  variant="ghost"
                >
                  <span className="flex items-center gap-2">
                    <Icon className="size-4" aria-hidden="true" />
                    {item.label}
                  </span>
                  {item.badge ? (
                    <Badge className="text-[0.65rem]" variant="outline">
                      {item.badge}
                    </Badge>
                  ) : null}
                </Button>
              );
            })}
          </nav>

          <div className="mt-6 rounded-lg border bg-background/70 p-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium text-muted-foreground">
                MCP server
              </span>
              <Badge variant={mcpRunning ? "secondary" : "outline"}>
                {mcpRunning ? "Running" : "Stopped"}
              </Badge>
            </div>
            <p className="mt-2 text-xs leading-5 text-muted-foreground">
              127.0.0.1:7331 · {summary.mcpCallsToday} calls today
            </p>
          </div>
        </aside>

        <section className="min-w-0">
          <div className="sticky top-0 z-10 border-b bg-background/92 px-5 py-4 backdrop-blur">
            <div className="flex flex-col gap-4 xl:flex-row xl:items-center xl:justify-between">
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <Badge variant="secondary">
                    <CheckCircle2 />
                    Vault ready
                  </Badge>
                  <Badge variant="outline">schema v{vault.schema_version}</Badge>
                  <Badge variant={mcpRunning ? "outline" : "destructive"}>
                    MCP {mcpRunning ? "running" : "stopped"}
                  </Badge>
                </div>
                <h1 className="mt-2 text-2xl font-semibold tracking-normal">
                  {vault.display_name}
                </h1>
                <p className="mt-1 max-w-4xl truncate text-sm text-muted-foreground">
                  {vault.path}
                </p>
              </div>

              <div className="flex flex-wrap gap-2">
                <Button
                  disabled={isSwitching}
                  onClick={handleSwitchVault}
                  variant="outline"
                >
                  {isSwitching ? (
                    <LoaderCircle className="animate-spin" />
                  ) : (
                    <FolderOpen />
                  )}
                  {switchState.status === "picking"
                    ? "选择 vault 中"
                    : switchState.status === "opening"
                      ? "正在打开 vault"
                      : "切换 vault"}
                </Button>
                <Button
                  onClick={() => setMcpRunning((current) => !current)}
                  variant={mcpRunning ? "outline" : "default"}
                >
                  {mcpRunning ? <RotateCcw /> : <Play />}
                  {mcpRunning ? "Stop MCP" : "Start MCP"}
                </Button>
              </div>
            </div>
          </div>

          <div className="p-5">
            <div className="mx-auto grid max-w-7xl gap-5">
              {switchState.status === "failed" ? (
                <Alert variant="destructive">
                  <AlertCircle aria-hidden="true" />
                  <AlertTitle>{switchState.error.title}</AlertTitle>
                  <AlertDescription className="space-y-2">
                    <p>{switchState.error.message}</p>
                    {switchState.error.detail ? (
                      <p className="break-all">{switchState.error.detail}</p>
                    ) : null}
                    <p>{switchState.error.recoveryHint}</p>
                  </AlertDescription>
                </Alert>
              ) : null}

              <MetricStrip />
              <JourneyGuide />

              {activeView === "Sources" ? <SourcesPanel /> : null}
              {activeView === "Search" ? <SearchPanel /> : null}
              {activeView === "Vault" ? <VaultPanel /> : null}
              {activeView === "Conflicts" ? <ConflictsPanel /> : null}
              {activeView === "MCP" ? (
                <McpPanel
                  isRunning={mcpRunning}
                  onToggle={() => setMcpRunning((current) => !current)}
                />
              ) : null}
              {activeView === "Activity" ? <ActivityPanel /> : null}
              {activeView === "Eval" ? <EvalPanel /> : null}
            </div>
          </div>
        </section>
      </div>
    </main>
  );
}

function MetricStrip() {
  const summary = summarizeDemoVault();
  const metrics = [
    ["Sources", summary.sources.toString(), "4 MVP adapters", FileText],
    ["Chunks", summary.chunks.toString(), "locator-ready", Layers3],
    ["Memories", summary.memories.toString(), "cited facts", Database],
    ["Open conflicts", summary.openConflicts.toString(), "needs review", Split],
    ["Running jobs", summary.runningJobs.toString(), "background", Activity],
    ["MCP calls", summary.mcpCallsToday.toString(), "today", Server],
  ] as const;

  return (
    <section className="grid gap-3 sm:grid-cols-2 xl:grid-cols-6" aria-label="Vault metrics">
      {metrics.map(([label, value, hint, Icon]) => (
        <div className="rounded-lg border bg-card px-3 py-3" key={label}>
          <div className="flex items-center justify-between gap-3">
            <p className="text-xs font-medium text-muted-foreground">{label}</p>
            <Icon className="size-4 text-muted-foreground" aria-hidden="true" />
          </div>
          <p className="mt-2 text-2xl font-semibold">{value}</p>
          <p className="text-xs text-muted-foreground">{hint}</p>
        </div>
      ))}
    </section>
  );
}

function JourneyGuide() {
  const checklist = [
    ["done", "创建 vault"],
    ["next", "导入第一个 source"],
    ["todo", "完成 parse/extract"],
    ["todo", "审阅第一条 memory"],
    ["todo", "配置第一个 MCP client"],
    ["todo", "运行一次 eval"],
  ] as const;
  const goals = [
    ["准备作品集", "导入 README、产品定义、简历 PDF 和作品集草稿。"],
    ["让 Cursor 读取项目背景", "先授权低风险 sources，再复制 MCP client config。"],
    ["清理旧简历冲突", "导入旧简历和当前 README 后进入 Conflicts。"],
  ] as const;

  return (
    <section className="grid gap-4 lg:grid-cols-[1.1fr_0.9fr]" aria-label="Onboarding checklist">
      <div className="rounded-lg border bg-card p-4">
        <div className="flex flex-col gap-3 md:flex-row md:items-start md:justify-between">
          <div>
            <h2 className="text-lg font-semibold">Onboarding checklist</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              下一步：导入第一个 source。空 vault 不会主动生成 AI 内容，先建立可引用证据。
            </p>
          </div>
          <Badge variant="secondary">唯一主行动</Badge>
        </div>
        <div className="mt-4 grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
          {checklist.map(([status, label]) => (
            <div className="flex items-center gap-2 rounded-md border bg-background px-3 py-2" key={label}>
              {status === "done" ? (
                <CheckCircle2 className="size-4 text-primary" aria-hidden="true" />
              ) : status === "next" ? (
                <ChevronRight className="size-4 text-primary" aria-hidden="true" />
              ) : (
                <span className="size-4 rounded-full border" aria-hidden="true" />
              )}
              <span className="text-sm">{label}</span>
            </div>
          ))}
        </div>
      </div>

      <div className="rounded-lg border bg-card p-4">
        <h2 className="text-lg font-semibold">按目标导入建议</h2>
        <div className="mt-4 grid gap-3">
          {goals.map(([goal, suggestion]) => (
            <div className="rounded-md border bg-background p-3" key={goal}>
              <p className="text-sm font-medium">{goal}</p>
              <p className="mt-1 text-sm leading-6 text-muted-foreground">{suggestion}</p>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}

type SourcesPanelState =
  | { status: "idle"; sources: SourceRecord[] }
  | { status: "loading"; sources: SourceRecord[] }
  | { status: "failed"; sources: SourceRecord[]; error: DisplayableError };

type SourcePreviewState =
  | { status: "idle" }
  | { status: "loading"; source: SourceRecord }
  | {
      status: "ready";
      source: SourceRecord;
      chunks: ChunkRecord[];
      preview: string;
      job?: JobRecord;
      memories?: MemoryRecord[];
    }
  | { status: "failed"; source: SourceRecord; error: DisplayableError };

function SourcesPanel() {
  const [state, setState] = useState<SourcesPanelState>({
    status: "idle",
    sources: DEMO_SOURCES,
  });
  const [previewState, setPreviewState] = useState<SourcePreviewState>({
    status: "idle",
  });
  const [url, setUrl] = useState("");
  const [action, setAction] = useState<
    "idle" | "file" | "directory" | "git_repo" | "url" | "refresh"
  >("idle");
  const isBusy = action !== "idle";
  const sources = state.sources.length > 0 ? state.sources : DEMO_SOURCES;

  async function loadSources() {
    setState((current) => ({
      status: "loading",
      sources: current.sources,
    }));

    try {
      const result = await listSources();
      setState({
        status: "idle",
        sources: result.sources.length > 0 ? result.sources : DEMO_SOURCES,
      });
    } catch (error) {
      setState((current) => ({
        status: "failed",
        sources: current.sources,
        error: toDisplayableError(error),
      }));
    }
  }

  useEffect(() => {
    void loadSources();
  }, []);

  async function runSourceAction(
    nextAction: Exclude<typeof action, "idle">,
    operation: () => Promise<void>,
    refreshAfterOperation = true,
  ) {
    if (isBusy) {
      return;
    }

    setAction(nextAction);
    try {
      await operation();
      if (refreshAfterOperation) {
        await loadSources();
      }
    } catch (error) {
      setState((current) => ({
        status: "failed",
        sources: current.sources,
        error: toDisplayableError(error),
      }));
    } finally {
      setAction("idle");
    }
  }

  async function handleAddFile() {
    await runSourceAction("file", async () => {
      const pickedFile = await pickSourceFile();
      if (pickedFile === null) {
        return;
      }
      await addLocalSource({ path: pickedFile.path, source_kind: "file" });
    });
  }

  async function handleAddDirectory() {
    await runSourceAction("directory", async () => {
      const pickedDirectory = await pickVaultDirectory();
      if (pickedDirectory === null) {
        return;
      }
      await addLocalSource({
        path: pickedDirectory.path,
        source_kind: "directory",
      });
    });
  }

  async function handleAddGitRepo() {
    await runSourceAction("git_repo", async () => {
      const pickedDirectory = await pickVaultDirectory();
      if (pickedDirectory === null) {
        return;
      }
      await addLocalSource({
        path: pickedDirectory.path,
        source_kind: "git_repo",
      });
    });
  }

  async function handleAddUrl() {
    await runSourceAction("url", async () => {
      if (url.trim().length === 0) {
        return;
      }
      await addUrlSource({ url });
      setUrl("");
    });
  }

  async function handlePreviewSource(source: SourceRecord) {
    setPreviewState({ status: "loading", source });

    try {
      const result = await listSourceChunks({ source_id: source.id });
      setPreviewState({
        status: "ready",
        source,
        chunks: result.chunks,
        preview: result.preview,
      });
    } catch (error) {
      setPreviewState({
        status: "failed",
        source,
        error: toDisplayableError(error),
      });
    }
  }

  async function handleParseSource(source: SourceRecord) {
    setPreviewState({ status: "loading", source });

    try {
      const result = await parseSource({ source_id: source.id });
      setPreviewState({
        status: "ready",
        source,
        chunks: result.chunks,
        preview: result.preview,
        job: result.job,
      });
    } catch (error) {
      setPreviewState({
        status: "failed",
        source,
        error: toDisplayableError(error),
      });
    }
  }

  async function handleExtractSource(source: SourceRecord) {
    setPreviewState({ status: "loading", source });

    try {
      const result = await extractMemories({ source_id: source.id });
      const chunkResult = await listSourceChunks({ source_id: source.id });
      setPreviewState({
        status: "ready",
        source,
        chunks: chunkResult.chunks,
        preview: chunkResult.preview,
        job: result.job,
        memories: result.memories,
      });
    } catch (error) {
      setPreviewState({
        status: "failed",
        source,
        error: toDisplayableError(error),
      });
    }
  }

  return (
    <section className="grid gap-4" aria-label="Sources">
      <PageHeading
        eyebrow="Source registry"
        title="Sources"
        description="导入 Markdown、PDF、URL 和本地 Git repo；每个 source 都保留解析状态、权限和 chunk locator。"
      />

      <div className="grid gap-4 xl:grid-cols-[1fr_360px]">
        <div className="grid gap-4">
          <SourceProcessingPlan />

          <div className="flex flex-col gap-3 rounded-lg border bg-card p-4 md:flex-row md:items-center md:justify-between">
            <div>
              <h2 className="text-xl font-semibold tracking-normal">Import local sources</h2>
              <p className="mt-1 text-sm text-muted-foreground">
                {summarizeSourceCount(sources.length)}
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button disabled={isBusy} onClick={handleAddFile} variant="outline">
                {action === "file" ? (
                  <LoaderCircle className="animate-spin" />
                ) : (
                  <FileText />
                )}
                Markdown/PDF
              </Button>
              <Button disabled={isBusy} onClick={handleAddDirectory} variant="outline">
                {action === "directory" ? (
                  <LoaderCircle className="animate-spin" />
                ) : (
                  <FolderOpen />
                )}
                Folder
              </Button>
              <Button disabled={isBusy} onClick={handleAddGitRepo} variant="outline">
                {action === "git_repo" ? (
                  <LoaderCircle className="animate-spin" />
                ) : (
                  <GitBranch />
                )}
                Git repo
              </Button>
              <Button
                disabled={isBusy}
                onClick={() => {
                  void runSourceAction("refresh", loadSources, false);
                }}
                variant="ghost"
              >
                {action === "refresh" || state.status === "loading" ? (
                  <LoaderCircle className="animate-spin" />
                ) : (
                  <RefreshCcw />
                )}
                Refresh
              </Button>
            </div>
          </div>

          <form
            className="flex flex-col gap-2 rounded-lg border bg-card p-4 md:flex-row"
            onSubmit={(event) => {
              event.preventDefault();
              void handleAddUrl();
            }}
          >
            <label className="sr-only" htmlFor="source-url">
              URL source
            </label>
            <input
              className="min-h-9 flex-1 rounded-md border bg-background px-3 text-sm outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50"
              disabled={isBusy}
              id="source-url"
              onChange={(event) => setUrl(event.target.value)}
              placeholder="https://example.com/project-note"
              value={url}
            />
            <Button disabled={isBusy || url.trim().length === 0} type="submit">
              {action === "url" ? <LoaderCircle className="animate-spin" /> : <Link />}
              Add URL
            </Button>
          </form>

          {state.status === "failed" ? (
            <Alert variant="destructive">
              <AlertCircle aria-hidden="true" />
              <AlertTitle>{state.error.title}</AlertTitle>
              <AlertDescription className="space-y-2">
                <p>{state.error.message}</p>
                {state.error.detail ? (
                  <p className="break-all">{state.error.detail}</p>
                ) : null}
                {state.error.recoveryHint ? <p>{state.error.recoveryHint}</p> : null}
              </AlertDescription>
            </Alert>
          ) : null}

          <div className="grid gap-3">
            {sources.map((source) => (
              <SourceListItem
                isBusy={
                  previewState.status === "loading" &&
                  previewState.source.id === source.id
                }
                key={source.id}
                onExtract={handleExtractSource}
                onParse={handleParseSource}
                onPreview={handlePreviewSource}
                source={source}
              />
            ))}
          </div>
        </div>

        <div className="grid content-start gap-4">
          <Panel title="Import summary" icon={Boxes}>
            <div className="grid gap-3">
              <SummaryLine label="Parsed chunks" value="42" />
              <SummaryLine label="Candidate memories" value="18" />
              <SummaryLine label="Conflicts detected" value="3" />
              <SummaryLine label="Permission scopes" value="4 active" />
            </div>
          </Panel>

          <Panel title="AI candidate review" icon={Sparkles}>
            <div className="grid gap-2 text-sm">
              <Badge className="w-fit" variant="secondary">AI 深度抽取</Badge>
              <p className="leading-6 text-muted-foreground">
                规则抽取完成后才建议运行，结果生成 candidate，不自动写入 canonical。
              </p>
              {["证据强", "可能有价值", "需要补来源"].map((group) => (
                <div className="flex items-center justify-between rounded-md border bg-background px-3 py-2" key={group}>
                  <span>{group}</span>
                  <Badge variant="outline">review</Badge>
                </div>
              ))}
            </div>
          </Panel>

          <Panel title="Source preview" icon={FileSearch}>
            <SourcePreview previewState={previewState} />
          </Panel>
        </div>
      </div>
    </section>
  );
}

function SourceProcessingPlan() {
  return (
    <section className="rounded-lg border bg-card p-4">
      <div className="flex flex-col gap-3 lg:flex-row lg:items-start lg:justify-between">
        <div>
          <h2 className="text-lg font-semibold">Import processing chain</h2>
          <p className="mt-1 text-sm leading-6 text-muted-foreground">
            导入成功后自动排队 parse、规则抽取和基础冲突检测；Source detail 保留手动重跑入口。
          </p>
        </div>
        <Badge variant="outline">registered -&gt; parsed -&gt; rule extracted -&gt; AI candidates ready -&gt; review needed</Badge>
      </div>
      <div className="mt-4 grid gap-2 md:grid-cols-5">
        {["registered", "parsed", "rule extracted", "AI candidates ready", "review needed"].map((step, index) => (
          <div className="rounded-md border bg-background px-3 py-2" key={step}>
            <p className="text-xs text-muted-foreground">Step {index + 1}</p>
            <p className="mt-1 text-sm font-medium">{step}</p>
          </div>
        ))}
      </div>
    </section>
  );
}

export function SearchPanel() {
  const [query, setQuery] = useState("Why did Bowerbird choose local-first MCP?");
  const [canonicalOnly, setCanonicalOnly] = useState(true);
  const [actionResult, setActionResult] = useState(
    "No AI review has run for this query yet.",
  );
  const [state, setState] = useState<
    | { status: "loading"; results: MemorySearchResult[] }
    | { status: "ready"; results: MemorySearchResult[] }
    | { status: "failed"; results: MemorySearchResult[]; error: DisplayableError }
  >({ status: "loading", results: [] });

  useEffect(() => {
    let isActive = true;

    setState((current) => ({
      status: "loading",
      results: current.results,
    }));

    searchMemories({
      query,
      limit: 5,
      canonical_only: canonicalOnly,
      memory_types: [],
    })
      .then((result) => {
        if (!isActive) {
          return;
        }
        setState({ status: "ready", results: result.results });
      })
      .catch((error: unknown) => {
        if (!isActive) {
          return;
        }
        setState((current) => ({
          status: "failed",
          results: current.results,
          error: toDisplayableError(error),
        }));
      });

    return () => {
      isActive = false;
    };
  }, [canonicalOnly, query]);

  return (
    <section className="grid gap-4" aria-label="Search">
      <PageHeading
        eyebrow="Hybrid retrieval"
        title="Search"
        description="搜索返回 ranked memories，并把 statement、quote、locator、freshness、confidence 和 warning 放在同一个阅读面。"
      />

      <div className="rounded-lg border bg-card p-4">
        <div className="flex flex-col gap-3 xl:flex-row xl:items-center">
          <div className="relative flex-1">
            <Search className="absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
            <input
              className="min-h-10 w-full rounded-md border bg-background pr-3 pl-9 text-sm outline-none transition-colors focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50"
              onChange={(event) => setQuery(event.target.value)}
              value={query}
            />
          </div>
          <label className="flex h-10 items-center gap-2 rounded-md border px-3 text-sm">
            <input
              checked={canonicalOnly}
              onChange={(event) => setCanonicalOnly(event.target.checked)}
              type="checkbox"
            />
            Canonical only
          </label>
        </div>
      </div>

      <Panel title="AI 检查结果" icon={Sparkles}>
        <div className="grid gap-3 text-sm">
          <p className="leading-6 text-muted-foreground">
            只分析当前 query 和返回结果，不扩大读取范围；输出写入 review note。
          </p>
          <div className="grid gap-2 md:grid-cols-3">
            {["建议补充 source", "建议降权", "建议进入 conflict queue"].map((item) => (
              <div className="rounded-md border bg-background px-3 py-2" key={item}>
                {item}
              </div>
            ))}
          </div>
          <Button
            onClick={() =>
              setActionResult(
                `review note: checked "${query}" against current results; suggested source补充、降权和 conflict queue checks.`,
              )
            }
            variant="outline"
          >
            <Sparkles />
            运行 AI 检查结果
          </Button>
          <ActionResult title="Search action result" value={actionResult} />
        </div>
      </Panel>

      {state.status === "failed" ? (
        <Alert variant="destructive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>{state.error.title}</AlertTitle>
          <AlertDescription>{state.error.message}</AlertDescription>
        </Alert>
      ) : null}

      <div className="grid gap-3">
        {state.status === "loading" && state.results.length === 0 ? (
          <div className="flex items-center gap-2 rounded-lg border bg-card p-4 text-sm text-muted-foreground">
            <LoaderCircle className="size-4 animate-spin" />
            Searching memory vault...
          </div>
        ) : null}
        {state.results.map((result, index) => (
          <MemorySearchResultCard index={index + 1} key={result.memory.id} result={result} />
        ))}
      </div>
    </section>
  );
}

export function VaultPanel() {
  const [selectedId, setSelectedId] = useState("mem_decision_local_first");
  const [actionResult, setActionResult] = useState(
    "No memory action has been applied yet.",
  );
  const [exportState, setExportState] = useState<
    | { status: "idle" }
    | { status: "exporting" }
    | { status: "ready"; path: string; sourceCount: number; memoryCount: number }
    | { status: "failed"; error: DisplayableError }
  >({ status: "idle" });
  const selectedMemory =
    DEMO_VAULT_MEMORIES.find((memory) => memory.id === selectedId) ??
    DEMO_VAULT_MEMORIES[0];
  const memoriesByType = groupMemoriesByType(DEMO_VAULT_MEMORIES);

  async function handleExportVault() {
    setExportState({ status: "exporting" });

    try {
      const result = await exportVault();
      setExportState({
        status: "ready",
        path: result.path,
        sourceCount: result.manifest.source_count,
        memoryCount: result.manifest.memory_count,
      });
    } catch (error) {
      setExportState({ status: "failed", error: toDisplayableError(error) });
    }
  }

  return (
    <section className="grid gap-4" aria-label="Memory Vault">
      <div className="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between">
        <PageHeading
          eyebrow="Versioned Memory Vault"
          title="Vault"
          description="结构化 memory 按项目、技能、人物、时间线、决策和待办组织；每张知识卡片都保留版本和 source refs。"
        />
        <Button
          disabled={exportState.status === "exporting"}
          onClick={() => void handleExportVault()}
          variant="outline"
        >
          {exportState.status === "exporting" ? (
            <LoaderCircle className="animate-spin" />
          ) : (
            <Archive />
          )}
          Export vault
        </Button>
      </div>

      {exportState.status === "ready" ? (
        <Alert>
          <Archive aria-hidden="true" />
          <AlertTitle>Export ready</AlertTitle>
          <AlertDescription>
            {exportState.sourceCount} sources and {exportState.memoryCount} memories exported to{" "}
            <span className="break-all">{exportState.path}</span>
          </AlertDescription>
        </Alert>
      ) : null}

      {exportState.status === "failed" ? (
        <Alert variant="destructive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>{exportState.error.title}</AlertTitle>
          <AlertDescription>{exportState.error.message}</AlertDescription>
        </Alert>
      ) : null}

      <div className="grid gap-4 xl:grid-cols-[360px_1fr]">
        <div className="grid content-start gap-3">
          {Object.entries(memoriesByType).map(([type, memories]) => (
            <div className="rounded-lg border bg-card p-3" key={type}>
              <div className="mb-2 flex items-center justify-between">
                <p className="text-sm font-semibold capitalize">{type}</p>
                <Badge variant="outline">{memories.length}</Badge>
              </div>
              <div className="grid gap-1">
                {memories.slice(0, 4).map((memory) => (
                  <button
                    className={cn(
                      "rounded-md px-2 py-2 text-left text-sm transition-colors hover:bg-muted",
                      selectedMemory?.id === memory.id ? "bg-muted" : "",
                    )}
                    key={memory.id}
                    onClick={() => setSelectedId(memory.id)}
                    type="button"
                  >
                    <span className="line-clamp-2">{memory.statement}</span>
                  </button>
                ))}
              </div>
            </div>
          ))}
        </div>

        {selectedMemory ? (
          <KnowledgeCard
            actionResult={actionResult}
            memory={selectedMemory}
            onAction={setActionResult}
          />
        ) : null}
      </div>
    </section>
  );
}

export function ConflictsPanel() {
  const [state, setState] = useState<
    | { status: "loading"; conflicts: ConflictRecord[] }
    | { status: "ready"; conflicts: ConflictRecord[] }
    | { status: "failed"; conflicts: ConflictRecord[]; error: DisplayableError }
  >({ status: "loading", conflicts: [] });
  const [selectedConflictId, setSelectedConflictId] = useState("");
  const [actionResult, setActionResult] = useState(
    "No conflict action has been saved yet.",
  );
  const selectedConflict =
    state.conflicts.find((conflict) => conflict.id === selectedConflictId) ??
    state.conflicts[0];

  async function loadConflicts() {
    setState((current) => ({ status: "loading", conflicts: current.conflicts }));

    try {
      const result = await detectConflicts({ memory_type: "claim" });
      setState({ status: "ready", conflicts: result.conflicts });
      setSelectedConflictId((current) => current || (result.conflicts[0]?.id ?? ""));
    } catch (error) {
      setState((current) => ({
        status: "failed",
        conflicts: current.conflicts,
        error: toDisplayableError(error),
      }));
    }
  }

  async function handleResolve(conflict: ConflictRecord, canonicalMemoryId: string) {
    try {
      const result = await resolveConflict({
        conflict_id: conflict.id,
        canonical_memory_id: canonicalMemoryId,
        resolution_note: "Resolved from the Bowerbird desktop conflict resolver.",
      });
      setState((current) => ({
        status: "ready",
        conflicts: current.conflicts.map((item) =>
          item.id === result.conflict.id ? result.conflict : item,
        ),
      }));
      setActionResult(
        `resolution note saved; canonical ${canonicalMemoryId}; superseded memory ids: ${result.superseded_memory_ids.join(", ") || "none"}.`,
      );
    } catch (error) {
      setState((current) => ({
        status: "failed",
        conflicts: current.conflicts,
        error: toDisplayableError(error),
      }));
    }
  }

  useEffect(() => {
    void loadConflicts();
  }, []);

  return (
    <section className="grid gap-4" aria-label="Conflicts">
      <PageHeading
        eyebrow="Conflict resolver"
        title="Conflicts"
        description="冲突不自动合并。用户看到并排 fact、来源和时间戳，再选择 canonical 或手写合并事实。"
      />

      <ConflictResolutionOptions
        actionResult={actionResult}
        onAction={setActionResult}
      />

      {state.status === "failed" ? (
        <Alert variant="destructive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>{state.error.title}</AlertTitle>
          <AlertDescription>{state.error.message}</AlertDescription>
        </Alert>
      ) : null}

      <div className="grid gap-4 xl:grid-cols-[320px_1fr]">
        <div className="grid content-start gap-2">
          <Button onClick={() => void loadConflicts()} variant="outline">
            {state.status === "loading" ? <LoaderCircle className="animate-spin" /> : <RefreshCcw />}
            Detect conflicts
          </Button>
          {state.conflicts.length === 0 && state.status !== "loading" ? (
            <div className="rounded-lg border bg-card p-3 text-sm text-muted-foreground">
              No unresolved status conflicts found yet. Extract memories from multiple sources first.
            </div>
          ) : null}
          {state.conflicts.map((conflict) => (
            <button
              className={cn(
                "rounded-lg border bg-card p-3 text-left transition-colors hover:bg-muted",
                selectedConflict?.id === conflict.id ? "border-primary" : "",
              )}
              key={conflict.id}
              onClick={() => setSelectedConflictId(conflict.id)}
              type="button"
            >
              <div className="flex items-center justify-between gap-3">
                <p className="text-sm font-medium">{conflict.conflict_type}</p>
                <Badge variant={conflict.status === "resolved" ? "secondary" : "destructive"}>
                  {conflict.status}
                </Badge>
              </div>
              <p className="mt-2 text-xs text-muted-foreground">
                {conflict.candidate_memory_ids.length} candidate memories
              </p>
            </button>
          ))}
        </div>

        {selectedConflict ? (
          <ConflictDetail
            conflict={selectedConflict}
            onDraft={(message) => setActionResult(message)}
            onResolve={(memoryId) => void handleResolve(selectedConflict, memoryId)}
          />
        ) : null}
      </div>
    </section>
  );
}

function ConflictResolutionOptions({
  actionResult,
  onAction,
}: {
  actionResult: string;
  onAction: (message: string) => void;
}) {
  return (
    <section className="grid gap-3 rounded-lg border bg-card p-4 md:grid-cols-3" aria-label="Conflict resolution actions">
      {[
        [
          "选择已有 fact",
          "保留原 memory id，并把其他候选写入 superseded memory ids。",
          "选择已有 fact flow ready: choose one candidate below to save a resolution note.",
        ],
        [
          "保存手写 merged fact",
          "继承相关 source refs，要求用户确认支撑 quote。",
          "manual merged fact draft prepared; confirm supporting quotes before saving canonical.",
        ],
        [
          "保存 AI draft 后再编辑",
          "AI 只起草 draft resolution，用户确认后才保存。",
          "draft resolution generated; edit before writing canonical/superseded changes.",
        ],
      ].map(([title, description, message]) => (
        <div className="rounded-md border bg-background p-3" key={title}>
          <p className="font-medium">{title}</p>
          <p className="mt-2 text-sm leading-6 text-muted-foreground">{description}</p>
          <Button className="mt-3" onClick={() => onAction(message)} size="sm" variant="outline">
            <ChevronRight />
            Preview action
          </Button>
        </div>
      ))}
      <p className="text-sm text-muted-foreground md:col-span-3">
        resolved conflict 写入 resolution note、用户选择、AI 建议、superseded memory ids 和时间。
      </p>
      <div className="md:col-span-3">
        <ActionResult title="Conflict action result" value={actionResult} />
      </div>
    </section>
  );
}

export function McpPanel({
  isRunning,
  onToggle,
}: {
  isRunning: boolean;
  onToggle: () => void;
}) {
  const [state, setState] = useState<
    | { status: "loading"; clients: McpClientConfig[]; sources: SourceRecord[] }
    | { status: "ready"; clients: McpClientConfig[]; sources: SourceRecord[] }
    | {
        status: "failed";
        clients: McpClientConfig[];
        sources: SourceRecord[];
        error: DisplayableError;
      }
  >({ status: "loading", clients: [], sources: [] });
  const [oneTimeToken, setOneTimeToken] = useState("");
  const [savingScope, setSavingScope] = useState(false);
  const [actionResult, setActionResult] = useState(
    "No MCP authorization check has run yet.",
  );
  const primaryClient =
    state.clients.find((client) => client.id === "cursor") ?? state.clients[0];
  const allowedSourceIds = new Set(primaryClient?.source_ids ?? []);

  async function loadMcpState() {
    setState((current) => ({
      status: "loading",
      clients: current.clients,
      sources: current.sources,
    }));

    try {
      const [clientsResult, sourcesResult] = await Promise.all([
        listMcpClients(),
        listSources(),
      ]);
      setState({
        status: "ready",
        clients: clientsResult.clients,
        sources: sourcesResult.sources,
      });
    } catch (error) {
      setState((current) => ({
        status: "failed",
        clients: current.clients,
        sources: current.sources,
        error: toDisplayableError(error),
      }));
    }
  }

  async function handleRotateToken() {
    setSavingScope(true);
    try {
      const result = await rotateMcpClientToken({
        client_id: "cursor",
        display_name: "Cursor",
      });
      setOneTimeToken(result.token);
      setState((current) => ({
        status: "ready",
        sources: current.sources,
        clients: upsertClient(current.clients, result.client),
      }));
      setActionResult(
        "token rotated; one-time token is visible in Client config and only its hash is stored.",
      );
    } catch (error) {
      setState((current) => ({
        status: "failed",
        clients: current.clients,
        sources: current.sources,
        error: toDisplayableError(error),
      }));
    } finally {
      setSavingScope(false);
    }
  }

  async function handleSourceScope(sourceId: string, enabled: boolean) {
    if (!primaryClient) {
      await handleRotateToken();
      return;
    }

    setSavingScope(true);
    try {
      const result = enabled
        ? await revokeMcpSourceScope({
            client_id: primaryClient.id,
            source_id: sourceId,
          })
        : await updateMcpClientScope({
            client_id: primaryClient.id,
            source_ids: [...primaryClient.source_ids, sourceId],
            memory_types:
              primaryClient.memory_types.length > 0
                ? primaryClient.memory_types
                : ["project", "decision", "claim", "todo"],
            allow_stale: primaryClient.allow_stale,
            allow_conflicts: primaryClient.allow_conflicts,
          });
      setState((current) => ({
        status: "ready",
        sources: current.sources,
        clients: upsertClient(current.clients, result.client),
      }));
      setActionResult(
        enabled
          ? `source ${sourceId} removed from client scope.`
          : `source ${sourceId} added to client scope.`,
      );
    } catch (error) {
      setState((current) => ({
        status: "failed",
        clients: current.clients,
        sources: current.sources,
        error: toDisplayableError(error),
      }));
    } finally {
      setSavingScope(false);
    }
  }

  async function handlePolicyChange(
    key: "allow_stale" | "allow_conflicts",
    value: boolean,
  ) {
    if (!primaryClient) {
      return;
    }

    setSavingScope(true);
    try {
      const result = await updateMcpClientScope({
        client_id: primaryClient.id,
        source_ids: primaryClient.source_ids,
        memory_types:
          primaryClient.memory_types.length > 0
            ? primaryClient.memory_types
            : ["project", "decision", "claim", "todo"],
        allow_stale: key === "allow_stale" ? value : primaryClient.allow_stale,
        allow_conflicts:
          key === "allow_conflicts" ? value : primaryClient.allow_conflicts,
      });
      setState((current) => ({
        status: "ready",
        sources: current.sources,
        clients: upsertClient(current.clients, result.client),
      }));
      setActionResult(`${key} policy changed to ${value ? "allowed" : "blocked"}.`);
    } catch (error) {
      setState((current) => ({
        status: "failed",
        clients: current.clients,
        sources: current.sources,
        error: toDisplayableError(error),
      }));
    } finally {
      setSavingScope(false);
    }
  }

  useEffect(() => {
    void loadMcpState();
  }, []);

  return (
    <section className="grid gap-4" aria-label="MCP">
      <PageHeading
        eyebrow="Local MCP server"
        title="MCP"
        description="本地 server 把可信上下文暴露给 Cursor、Claude Desktop 和其他 MCP client，默认按 source scope 过滤。"
      />

      {state.status === "failed" ? (
        <Alert variant="destructive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>{state.error.title}</AlertTitle>
          <AlertDescription>{state.error.message}</AlertDescription>
        </Alert>
      ) : null}

      <div className="grid gap-4 xl:grid-cols-[1fr_380px]">
        <div className="grid gap-4">
          <div className="rounded-lg border bg-card p-4">
            <div className="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
              <div>
                <Badge variant={isRunning ? "secondary" : "outline"}>
                  {isRunning ? "Running locally" : "Stopped"}
                </Badge>
                <h2 className="mt-3 text-xl font-semibold">
                  http://127.0.0.1:7331/mcp
                </h2>
                <p className="mt-1 text-sm text-muted-foreground">
                  Authorized clients: {state.clients.length || 0} · scoped sources:{" "}
                  {primaryClient?.source_ids.length ?? 0}
                </p>
              </div>
              <div className="flex flex-wrap gap-2">
                <Button
                  disabled={savingScope}
                  onClick={() => void handleRotateToken()}
                  variant="outline"
                >
                  {savingScope ? <LoaderCircle className="animate-spin" /> : <KeyRound />}
                  Rotate token
                </Button>
                <Button onClick={onToggle} variant={isRunning ? "outline" : "default"}>
                  {isRunning ? <RotateCcw /> : <Play />}
                  {isRunning ? "Stop server" : "Start server"}
                </Button>
              </div>
            </div>
          </div>

          <div className="grid gap-3 md:grid-cols-3">
            {[
              ["search_context", "Search cited memories", "{ query, project, types, limit }"],
              ["get_project_summary", "Project overview with decisions", "{ project, include }"],
              ["list_recent_decisions", "Recent canonical decisions", "{ since, limit }"],
            ].map(([name, description, params]) => (
              <div className="rounded-lg border bg-card p-4" key={name}>
                <Badge variant="outline">tool</Badge>
                <h3 className="mt-3 font-semibold">{name}</h3>
                <p className="mt-2 text-sm text-muted-foreground">{description}</p>
                <code className="mt-3 block rounded-md bg-muted px-2 py-2 text-xs">
                  {params}
                </code>
              </div>
            ))}
          </div>

          <Panel title="Client scope preview" icon={ShieldCheck}>
            <div className="grid gap-3 text-sm">
              <div className="grid gap-2 md:grid-cols-2">
                <div className="rounded-md border bg-background p-3">
                  <p className="font-medium">可读取</p>
                  <p className="mt-1 text-muted-foreground">
                    projects: Bowerbird · sources: product-definition.md, mvp-prototype.md · memory types: project, decision, claim, todo
                  </p>
                </div>
                <div className="rounded-md border bg-background p-3">
                  <p className="font-medium">不能读取</p>
                  <p className="mt-1 text-muted-foreground">
                    Bowerbird-Resume.pdf、未授权私有 repo、unresolved conflicts 和 superseded facts。
                  </p>
                </div>
              </div>
              <div className="grid gap-2 md:grid-cols-2">
                <SummaryLine label="stale policy" value={primaryClient?.allow_stale ? "allowed" : "blocked"} />
                <SummaryLine label="conflict policy" value={primaryClient?.allow_conflicts ? "allowed" : "blocked"} />
              </div>
              <Button
                onClick={() =>
                  setActionResult(
                    "suggestion: Cursor can read product-definition.md and mvp-prototype.md; resume PDF and unresolved conflicts remain blocked.",
                  )
                }
                variant="outline"
              >
                <Sparkles />
                AI 检查授权范围
              </Button>
              <ActionResult title="MCP action result" value={actionResult} />
            </div>
          </Panel>
        </div>

        <div className="grid content-start gap-4">
          <Panel title="Permission scope" icon={ShieldCheck}>
            <div className="grid gap-3 text-sm">
              {state.status === "loading" && state.sources.length === 0 ? (
                <div className="flex items-center gap-2 text-muted-foreground">
                  <LoaderCircle className="size-4 animate-spin" />
                  Loading scope...
                </div>
              ) : null}
              {state.sources.slice(0, 5).map((source) => {
                const enabled = allowedSourceIds.has(source.id);
                return (
                  <label className="flex items-center justify-between gap-3" key={source.id}>
                    <span className="min-w-0">
                      <span className="block truncate">{sourceTitle(source)}</span>
                      <span className="text-xs text-muted-foreground">
                        {SOURCE_TYPE_LABELS[source.source_type]}
                      </span>
                    </span>
                    <input
                      checked={enabled}
                      disabled={savingScope}
                      onChange={() => void handleSourceScope(source.id, enabled)}
                      type="checkbox"
                    />
                  </label>
                );
              })}
              {state.sources.length === 0 && state.status !== "loading" ? (
                <p className="text-muted-foreground">
                  Add sources before granting MCP access.
                </p>
              ) : null}
              <Separator />
              <ToggleLine
                checked={primaryClient?.allow_stale ?? false}
                label="Allow stale memories"
                onChange={(checked) => void handlePolicyChange("allow_stale", checked)}
              />
              <ToggleLine
                checked={primaryClient?.allow_conflicts ?? false}
                label="Allow unresolved conflicts"
                onChange={(checked) => void handlePolicyChange("allow_conflicts", checked)}
              />
            </div>
          </Panel>

          <Panel title="Client config" icon={KeyRound}>
            <pre className="overflow-auto rounded-md bg-muted p-3 text-xs leading-5">
{`{
  "mcpServers": {
    "bowerbird": {
      "url": "http://127.0.0.1:7331/mcp",
      "token": "${oneTimeToken || "rotate-token-first"}"
    }
  }
}`}
            </pre>
            {oneTimeToken ? (
              <p className="mt-2 text-xs text-muted-foreground">
                Token is shown once. Bowerbird stores only a hash in the vault config.
              </p>
            ) : (
              <p className="mt-2 text-xs text-muted-foreground">
                Token is shown once after rotation. Use Rotate token when the client is ready.
              </p>
            )}
          </Panel>

          <Panel title="MCP call log" icon={Server}>
            <div className="grid gap-3">
              {DEMO_MCP_CALLS.slice(0, 2).map((call) => (
                <div className="rounded-md border bg-background p-3" key={call.id}>
                  <div className="flex items-center justify-between gap-3">
                    <span className="text-sm font-medium">{call.tool}</span>
                    <Badge variant={call.warnings > 0 ? "destructive" : "outline"}>
                      {call.warnings} warnings
                    </Badge>
                  </div>
                  <p className="mt-1 text-xs text-muted-foreground">
                    {call.client} · returned memory ids are recorded in Activity.
                  </p>
                </div>
              ))}
            </div>
          </Panel>
        </div>
      </div>
    </section>
  );
}

export function ActivityPanel() {
  const [actionResult, setActionResult] = useState(
    "No Activity action has been opened yet.",
  );

  return (
    <section className="grid gap-4" aria-label="Activity">
      <PageHeading
        eyebrow="Jobs and call logs"
        title="Activity"
        description="后台任务、失败原因、重试入口和 MCP 调用日志放在同一页，用户能知道系统正在读什么。"
      />

      <div className="grid gap-4 xl:grid-cols-[1fr_420px]">
        <div className="rounded-lg border bg-card">
          <div className="border-b p-4">
            <h2 className="text-lg font-semibold">Background jobs</h2>
          </div>
          <div className="divide-y">
            {DEMO_JOBS.map((job) => (
              <div className="grid gap-3 p-4 md:grid-cols-[1fr_140px_120px]" key={job.id}>
                <div>
                  <div className="flex flex-wrap items-center gap-2">
                    <p className="font-medium">{job.name}</p>
                    <Badge variant={job.status === "failed" ? "destructive" : "outline"}>
                      {job.status}
                    </Badge>
                  </div>
                  <p className="mt-1 text-sm text-muted-foreground">{job.source}</p>
                  <div className="mt-3 h-2 rounded-full bg-muted">
                    <div
                      className="h-2 rounded-full bg-primary"
                      style={{ width: `${Math.round(job.progress * 100)}%` }}
                    />
                  </div>
                </div>
                <p className="text-sm text-muted-foreground">{job.result}</p>
                <Button
                  onClick={() =>
                    setActionResult(
                      job.status === "failed"
                        ? `Retry queued for ${job.name}; failure reason ${job.result} is preserved in job log.`
                        : `Opened ${job.name}; current status is ${job.status} with ${Math.round(job.progress * 100)}% progress.`,
                    )
                  }
                  size="sm"
                  variant={job.status === "failed" ? "default" : "outline"}
                >
                  {job.status === "failed" ? <RotateCcw /> : <ChevronRight />}
                  {job.status === "failed" ? "Retry" : "Open"}
                </Button>
              </div>
            ))}
          </div>
        </div>

        <Panel title="MCP call log" icon={Server}>
          <div className="grid gap-3">
            {DEMO_MCP_CALLS.map((call) => (
              <div className="rounded-md border bg-background p-3" key={call.id}>
                <div className="flex items-center justify-between gap-3">
                  <p className="text-sm font-medium">{call.tool}</p>
                  <Badge variant={call.warnings > 0 ? "destructive" : "outline"}>
                    {call.warnings} warnings
                  </Badge>
                </div>
                <p className="mt-1 text-xs text-muted-foreground">
                  {call.time} · {call.client} · {call.returnedCount} memories
                </p>
              </div>
            ))}
          </div>
        </Panel>

        <Panel title="AI job log" icon={Sparkles}>
          <div className="grid gap-3 text-sm">
            {[
              ["suggestion", "MCP scope risk note saved for Cursor."],
              ["candidate", "AI candidate memory generated with source refs."],
              ["draft resolution", "Merged canonical fact draft waiting for user confirmation."],
              ["review note", "Search result evidence review attached to query."],
            ].map(([status, detail]) => (
              <div className="rounded-md border bg-background p-3" key={status}>
                <Badge variant="outline">{status}</Badge>
                <p className="mt-2 text-muted-foreground">{detail}</p>
              </div>
            ))}
          </div>
          <div className="mt-3">
            <ActionResult title="Activity action result" value={actionResult} />
          </div>
        </Panel>
      </div>
    </section>
  );
}

export function EvalPanel() {
  const [report, setReport] = useState<EvalReport>(() => demoEvalReportForUi());
  const [actionResult, setActionResult] = useState(
    "No eval action has run yet.",
  );
  const [state, setState] = useState<
    | { status: "idle" }
    | { status: "running" }
    | { status: "failed"; error: DisplayableError }
  >({ status: "idle" });

  async function handleRunEval() {
    setState({ status: "running" });

    try {
      const result = await runEval();
      setReport(result);
      setActionResult(
        `eval report refreshed: ${result.failure_cases.length} failure cases and ${formatPercent(result.metrics.retrieval_hit_rate)} retrieval hit rate.`,
      );
      setState({ status: "idle" });
    } catch (error) {
      setState({ status: "failed", error: toDisplayableError(error) });
    }
  }

  return (
    <section className="grid gap-4" aria-label="Eval">
      <PageHeading
        eyebrow="Retrieval quality"
        title="Eval"
        description="验证外部 AI 现在能否可靠理解这个 vault；失败案例会直接指向 source、memory、conflict 或 query 的下一步修复。"
      />

      <div className="rounded-lg border bg-card p-4">
        <div className="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
          <div>
            <h2 className="text-xl font-semibold">{report.question_set_name}</h2>
            <p className="mt-1 text-sm text-muted-foreground">
              {report.question_results.length} questions · shared retrieval engine ·{" "}
              {report.path ? <span className="break-all">{report.path}</span> : "not exported yet"}
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button disabled={state.status === "running"} onClick={() => void handleRunEval()}>
              {state.status === "running" ? <LoaderCircle className="animate-spin" /> : <Play />}
              Run eval
            </Button>
            <Button
              onClick={() =>
                setActionResult(
                  "review note: prioritize project status failure, increase recency weighting, and link the fix to README/source conflict.",
                )
              }
              variant="outline"
            >
              <Sparkles />
              AI 分析失败案例
            </Button>
          </div>
        </div>
      </div>

      <ActionResult title="Eval action result" value={actionResult} />

      {state.status === "failed" ? (
        <Alert variant="destructive">
          <AlertCircle aria-hidden="true" />
          <AlertTitle>{state.error.title}</AlertTitle>
          <AlertDescription>{state.error.message}</AlertDescription>
        </Alert>
      ) : null}

      <div className="grid gap-3 md:grid-cols-4">
        <MetricCard
          label="Retrieval hit rate"
          value={formatPercent(report.metrics.retrieval_hit_rate)}
          description="命中率代表能否找到事实"
        />
        <MetricCard
          label="Citation accuracy"
          value={formatPercent(report.metrics.citation_accuracy)}
          description="引用准确率代表能否证明事实"
        />
        <MetricCard
          label="Stale miss rate"
          value={formatPercent(report.metrics.stale_context_miss_rate)}
          description="过期上下文误命中率代表旧事实是否被拦住"
        />
        <MetricCard
          label="Conflict-safe rate"
          value={formatPercent(report.metrics.conflict_safe_answer_rate)}
          description="冲突安全率代表不会输出被否定的旧事实"
        />
      </div>

      <div className="grid gap-4 xl:grid-cols-[1fr_420px]">
        <div className="rounded-lg border bg-card">
          <div className="border-b p-4">
            <h2 className="text-lg font-semibold">Question set</h2>
          </div>
          <div className="divide-y">
            {report.question_results.map((question) => (
              <div className="p-4" key={question.question_id}>
                <p className="font-medium">{question.query}</p>
                <p className="mt-1 text-sm text-muted-foreground">
                  returned: {question.returned_memory_ids.join(", ") || "no result"}
                </p>
              </div>
            ))}
          </div>
        </div>

        <Panel title="Failure cases" icon={TriangleAlert}>
          <div className="grid gap-3">
            {report.failure_cases.map((failure) => (
              <div className="rounded-md border bg-background p-3" key={failure.question_id}>
                <p className="font-medium">{failure.query}</p>
                <p className="mt-2 text-sm text-muted-foreground">
                  Retrieved: {failure.returned_memory_ids.join(", ") || "no result"}
                </p>
                <p className="mt-1 text-sm text-muted-foreground">
                  Expected: {failure.expected_memory_ids.join(", ") || "no expected memory"}
                </p>
                <Badge className="mt-3" variant="outline">
                  {failure.action}
                </Badge>
                <Button
                  className="mt-3"
                  onClick={() =>
                    setActionResult(
                      `Activity task created from eval failure: ${failure.query}`,
                    )
                  }
                  size="sm"
                  variant="outline"
                >
                  <ChevronRight />
                  转为 Activity task
                </Button>
              </div>
            ))}
            {report.failure_cases.length === 0 ? (
              <p className="text-sm text-muted-foreground">No failure cases in this run.</p>
            ) : null}
          </div>
        </Panel>
      </div>
    </section>
  );
}

function SourceListItem({
  source,
  isBusy,
  onParse,
  onPreview,
  onExtract,
}: {
  source: SourceRecord;
  isBusy: boolean;
  onParse: (source: SourceRecord) => void;
  onPreview: (source: SourceRecord) => void;
  onExtract: (source: SourceRecord) => void;
}) {
  const metadata = parseMetadata(source.metadata_json);
  const permission = metadata.permission ?? "active";

  return (
    <article className="rounded-lg border bg-card p-4">
      <div className="grid gap-4 xl:grid-cols-[1fr_180px_120px] xl:items-center">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="secondary">{SOURCE_TYPE_LABELS[source.source_type]}</Badge>
            <Badge variant={source.status === "changed" ? "destructive" : "outline"}>
              {SOURCE_STATUS_LABELS[source.status]}
            </Badge>
            <Badge variant={permission === "mcp_denied" ? "destructive" : "outline"}>
              {permission === "mcp_denied" ? "MCP denied" : "scope active"}
            </Badge>
          </div>
          <h3 className="mt-3 text-base font-semibold tracking-normal break-words">
            {sourceTitle(source)}
          </h3>
          <p className="mt-1 break-all text-sm text-muted-foreground">
            {sourceSubtitle(source)}
          </p>
        </div>
        <div className="text-sm text-muted-foreground">
          <p>{Number(metadata.chunks ?? 0)} chunks</p>
          <p>updated {formatDateTime(source.updated_at)}</p>
        </div>
        <div className="flex flex-wrap gap-2 xl:justify-end">
          <Button disabled={isBusy} onClick={() => onParse(source)} variant="default">
            {isBusy ? <LoaderCircle className="animate-spin" /> : <Layers3 />}
            Parse
          </Button>
          <Button disabled={isBusy} onClick={() => onExtract(source)} variant="outline">
            <Sparkles />
            Extract
          </Button>
          <Button disabled={isBusy} onClick={() => onPreview(source)} variant="outline">
            <FileSearch />
            Preview
          </Button>
        </div>
      </div>
    </article>
  );
}

function SourcePreview({ previewState }: { previewState: SourcePreviewState }) {
  if (previewState.status === "idle") {
    return (
      <div className="space-y-3 text-sm">
        <p className="font-medium">No source selected</p>
        <p className="leading-6 text-muted-foreground">
          点击 source 的 Parse 会调用本地 parser，把 Markdown 或 Git README 写入 chunks 表；Preview 会读取已保存 chunks。
        </p>
      </div>
    );
  }

  if (previewState.status === "loading") {
    return (
      <div className="flex items-center gap-2 text-sm text-muted-foreground">
        <LoaderCircle className="size-4 animate-spin" aria-hidden="true" />
        <span>Loading chunks for {sourceTitle(previewState.source)}...</span>
      </div>
    );
  }

  if (previewState.status === "failed") {
    return (
      <Alert variant="destructive">
        <AlertCircle aria-hidden="true" />
        <AlertTitle>{previewState.error.title}</AlertTitle>
        <AlertDescription>
          {previewState.error.message}
          {previewState.error.recoveryHint ? ` ${previewState.error.recoveryHint}` : ""}
        </AlertDescription>
      </Alert>
    );
  }

  return (
    <div className="space-y-4 text-sm">
      <div>
        <p className="font-medium">{sourceTitle(previewState.source)}</p>
        <p className="mt-1 text-muted-foreground">
          {previewState.chunks.length} chunks
          {previewState.job ? ` · job ${previewState.job.status}` : ""}
        </p>
      </div>

      {previewState.chunks.length === 0 ? (
        <p className="leading-6 text-muted-foreground">
          还没有保存的 chunks。点击 Parse 运行本地解析。
        </p>
      ) : (
        <div className="grid gap-3">
          {previewState.chunks.slice(0, 4).map((chunk) => (
            <div className="rounded-md border bg-background p-3" key={chunk.id}>
              <div className="flex flex-wrap items-center gap-2">
                <Badge variant="secondary">chunk {chunk.chunk_index + 1}</Badge>
                <Badge variant="outline">{chunk.token_count ?? 0} tokens</Badge>
              </div>
              <p className="mt-3 line-clamp-5 leading-6 text-muted-foreground">
                {chunk.text}
              </p>
              <code className="mt-3 block break-all rounded bg-muted px-2 py-2 text-xs text-muted-foreground">
                {formatLocator(chunk.locator_json)}
              </code>
            </div>
          ))}
        </div>
      )}

      {previewState.preview ? (
        <p className="rounded-md bg-muted p-3 leading-6 text-muted-foreground">
          {previewState.preview}
        </p>
      ) : null}

      {previewState.memories && previewState.memories.length > 0 ? (
        <div className="grid gap-2">
          <p className="font-medium">Extracted memories</p>
          {previewState.memories.slice(0, 4).map((memory) => (
            <div className="rounded-md border bg-background p-3" key={memory.id}>
              <div className="flex flex-wrap gap-2">
                <Badge variant="secondary">{memory.memory_type}</Badge>
                <Badge variant="outline">{memory.status}</Badge>
                <Badge variant="outline">{formatPercent(memory.confidence)} confidence</Badge>
              </div>
              <p className="mt-2 leading-6 text-muted-foreground">
                {memory.canonical_text}
              </p>
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}

function MemorySearchResultCard({
  index,
  result,
}: {
  index: number;
  result: MemorySearchResult;
}) {
  const { memory } = result;

  return (
    <article className="rounded-lg border bg-card p-4">
      <div className="grid gap-4 xl:grid-cols-[1fr_260px]">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="secondary">Result {index}</Badge>
            <Badge variant="outline">{memory.memory_type}</Badge>
            <Badge variant={memory.status === "canonical" ? "outline" : "destructive"}>
              {memory.status}
            </Badge>
          </div>
          <h3 className="mt-3 text-lg font-semibold tracking-normal">
            {memory.canonical_text}
          </h3>
          <p className="mt-2 text-sm leading-6 text-muted-foreground">
            {memory.source_refs[0]?.quote}
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            <Badge variant="outline">
              {formatLocator(memory.source_refs[0]?.locator_json ?? "{}")}
            </Badge>
            <Badge variant="outline">{result.reason}</Badge>
          </div>
        </div>
        <MemoryScoreStack memory={memory} score={result.score} />
      </div>
    </article>
  );
}

function KnowledgeCard({
  actionResult,
  memory,
  onAction,
}: {
  actionResult: string;
  memory: DemoMemory;
  onAction: (message: string) => void;
}) {
  return (
    <article className="rounded-lg border bg-card p-5">
      <div className="flex flex-col gap-4 md:flex-row md:items-start md:justify-between">
        <div>
          <div className="flex flex-wrap gap-2">
            <Badge variant="secondary">{memory.type}</Badge>
            <Badge variant="outline">{memory.canonicalStatus}</Badge>
            <Badge variant={memory.userConfirmed ? "outline" : "destructive"}>
              {memory.userConfirmed ? "user confirmed" : "needs review"}
            </Badge>
          </div>
          <h2 className="mt-4 max-w-4xl text-2xl font-semibold leading-snug tracking-normal">
            {memory.statement}
          </h2>
          {memory.rationale ? (
            <p className="mt-3 max-w-3xl leading-7 text-muted-foreground">
              {memory.rationale}
            </p>
          ) : null}
        </div>
        <div className="flex gap-2">
          <Button
            onClick={() =>
              onAction(`edit draft opened for ${memory.id}; current statement is ready for user revision.`)
            }
            variant="outline"
          >
            <SquarePen />
            Edit
          </Button>
          <Button
            onClick={() =>
              onAction(`outdated review queued for ${memory.id}; freshness and source refs will be rechecked.`)
            }
            variant="destructive"
          >
            <TimerReset />
            Mark outdated
          </Button>
        </div>
      </div>

      <div className="mt-5 rounded-lg border bg-background p-4">
        <div className="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
          <div>
            <h3 className="font-semibold">AI 审阅证据链</h3>
            <p className="mt-1 text-sm leading-6 text-muted-foreground">
              review note 会检查 statement 是否被 quote 充分支持，并标注来源弱、过期或需要进入 conflict queue 的风险。
            </p>
          </div>
          <Button
            onClick={() =>
              onAction(
                `review note: ${memory.id} has ${memory.sourceRefs.length} source refs, ${formatPercent(memory.confidence)} confidence, and ${formatPercent(memory.freshness)} freshness.`,
              )
            }
            variant="outline"
          >
            <Sparkles />
            AI 审阅证据链
          </Button>
        </div>
      </div>

      <div className="mt-4">
        <ActionResult title="Vault action result" value={actionResult} />
      </div>

      <div className="mt-5 grid gap-4 xl:grid-cols-[1fr_300px]">
        <div className="space-y-4">
          <section>
            <h3 className="font-semibold">Evidence</h3>
            <div className="mt-3 grid gap-3">
              {memory.sourceRefs.map((ref) => (
                <div className="rounded-lg border bg-background p-3" key={ref.chunkId}>
                  <div className="flex flex-wrap items-center gap-2">
                    <Badge variant="outline">{ref.source}</Badge>
                    <Badge variant="outline">{ref.locator}</Badge>
                  </div>
                  <p className="mt-3 text-sm leading-6 text-muted-foreground">{ref.quote}</p>
                </div>
              ))}
            </div>
          </section>

          <section>
            <h3 className="font-semibold">Versions</h3>
            <div className="mt-3 grid gap-2">
              {[
                ["v3", "canonical · generated by user edit", memory.updatedAt],
                ["v2", "edited statement · generated by user edit", "2026-05-30T10:00:00+08:00"],
                ["v1", "candidate extraction · generated by rule/AI", "2026-05-30T09:42:00+08:00"],
              ].map(([version, label, time]) => (
                <div className="flex items-center justify-between rounded-md border bg-background px-3 py-2" key={version}>
                  <span className="text-sm font-medium">{version} · {label}</span>
                  <span className="text-xs text-muted-foreground">{formatDateTime(time)}</span>
                </div>
              ))}
            </div>
          </section>
        </div>

        <ScoreStack memory={memory} score={memory.freshness * 0.5 + memory.confidence * 0.5} />
      </div>
    </article>
  );
}

function ConflictDetail({
  conflict,
  onDraft,
  onResolve,
}: {
  conflict: ConflictRecord;
  onDraft: (message: string) => void;
  onResolve: (memoryId: string) => void;
}) {
  const recommendedMemory = conflict.candidate_memories
    .slice()
    .sort((a, b) => b.freshness_score - a.freshness_score)[0];

  return (
    <article className="rounded-lg border bg-card p-4">
      <div className="flex flex-col gap-4 md:flex-row md:items-start md:justify-between">
        <div>
          <Badge variant={conflict.status === "resolved" ? "secondary" : "destructive"}>
            {conflict.status === "resolved" ? "Resolved" : "Open conflict"}
          </Badge>
          <h2 className="mt-3 text-2xl font-semibold">{conflict.conflict_type}</h2>
          <p className="mt-2 text-sm text-muted-foreground">
            Recommended canonical fact: newest candidate by freshness.
          </p>
        </div>
        <Button
          disabled={conflict.status === "resolved" || !recommendedMemory}
          onClick={() => recommendedMemory ? onResolve(recommendedMemory.id) : undefined}
        >
          <CheckCircle2 />
          Save recommended
        </Button>
      </div>

      <div className="mt-5 grid gap-4 lg:grid-cols-2">
        {conflict.candidate_memories.map((memory, index) => (
          <ConflictFactCard
            freshness={memory.freshness_score}
            isRecommended={recommendedMemory?.id === memory.id}
            key={memory.id}
            label={`Fact ${index + 1}`}
            onChoose={() => onResolve(memory.id)}
            source={formatLocator(memory.source_refs[0]?.locator_json ?? "{}")}
            statement={memory.canonical_text}
            status={memory.status}
            updatedAt={memory.updated_at}
          />
        ))}
      </div>

      <div className="mt-4 rounded-lg border bg-background p-4">
        <label className="text-sm font-medium" htmlFor="canonical-fact">
          Or write merged canonical fact
        </label>
        <textarea
          className="mt-2 min-h-24 w-full resize-none rounded-md border bg-card p-3 text-sm outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50"
          defaultValue={recommendedMemory?.canonical_text ?? ""}
          id="canonical-fact"
        />
        <div className="mt-3 flex flex-wrap gap-2">
          <Button
            disabled={conflict.status === "resolved"}
            onClick={() =>
              onDraft(
                `manual merged fact prepared from ${conflict.candidate_memory_ids.length} candidates; confirm quotes before saving.`,
              )
            }
            variant="outline"
          >
            <CheckCircle2 />
            保存手写 merged fact
          </Button>
          <Button
            disabled={conflict.status === "resolved"}
            onClick={() =>
              onDraft(
                `draft resolution generated for ${conflict.id}; user edit required before canonical write.`,
              )
            }
            variant="outline"
          >
            <Sparkles />
            保存 AI draft 后再编辑
          </Button>
        </div>
        <p className="mt-3 text-sm leading-6 text-muted-foreground">
          保存后写入 resolution note，继承相关 source refs，并记录 superseded memory ids。
        </p>
      </div>
    </article>
  );
}

function ConflictFactCard({
  label,
  statement,
  source,
  updatedAt,
  freshness,
  isRecommended,
  onChoose,
  status,
}: {
  label: string;
  statement: string;
  source: string;
  updatedAt: string;
  freshness: number;
  isRecommended: boolean;
  onChoose: () => void;
  status: string;
}) {
  return (
    <div className={cn("rounded-lg border bg-background p-4", isRecommended ? "border-primary" : "")}>
      <div className="flex items-center justify-between gap-3">
        <Badge variant={isRecommended ? "secondary" : "outline"}>{label}</Badge>
        <div className="flex flex-wrap gap-2">
          <Badge variant="outline">{status}</Badge>
          {isRecommended ? <Badge variant="outline">recommended</Badge> : null}
        </div>
      </div>
      <p className="mt-4 text-lg font-semibold leading-snug">{statement}</p>
      <div className="mt-4 grid gap-2 text-sm text-muted-foreground">
        <p>Source: {source}</p>
        <p>Updated: {updatedAt}</p>
        <p>Freshness: {formatPercent(freshness)}</p>
      </div>
      <Button className="mt-4" onClick={onChoose} variant="outline">
        <CheckCircle2 />
        Choose canonical
      </Button>
    </div>
  );
}

function ScoreStack({ memory, score }: { memory: DemoMemory; score: number }) {
  return (
    <div className="rounded-lg border bg-background p-4">
      <div className="flex items-center justify-between">
        <p className="text-sm font-medium">Rank score</p>
        <Badge variant="secondary">{score.toFixed(2)}</Badge>
      </div>
      <div className="mt-4 grid gap-3">
        <ScoreBar label="Freshness" value={memory.freshness} />
        <ScoreBar label="Confidence" value={memory.confidence} />
        <ScoreBar label="Source trust" value={memory.sourceTrust} />
      </div>
      <div className="mt-4 grid gap-2 text-xs text-muted-foreground">
        <p>Updated {formatDateTime(memory.updatedAt)}</p>
        <p>{memory.userConfirmed ? "User confirmation included" : "Awaiting user confirmation"}</p>
      </div>
    </div>
  );
}

function MemoryScoreStack({
  memory,
  score,
}: {
  memory: MemoryRecord;
  score: number;
}) {
  return (
    <div className="rounded-lg border bg-background p-4">
      <div className="flex items-center justify-between">
        <p className="text-sm font-medium">Rank score</p>
        <Badge variant="secondary">{score.toFixed(2)}</Badge>
      </div>
      <div className="mt-4 grid gap-3">
        <ScoreBar label="Freshness" value={memory.freshness_score} />
        <ScoreBar label="Confidence" value={memory.confidence} />
        <ScoreBar label="Versions" value={Math.min(memory.version_count / 3, 1)} />
      </div>
      <div className="mt-4 grid gap-2 text-xs text-muted-foreground">
        <p>Updated {formatDateTime(memory.updated_at)}</p>
        <p>{memory.source_refs.length} source refs</p>
      </div>
    </div>
  );
}

function ScoreBar({ label, value }: { label: string; value: number }) {
  return (
    <div>
      <div className="flex items-center justify-between text-xs">
        <span>{label}</span>
        <span>{formatPercent(value)}</span>
      </div>
      <div className="mt-1 h-2 rounded-full bg-muted">
        <div className="h-2 rounded-full bg-primary" style={{ width: `${value * 100}%` }} />
      </div>
    </div>
  );
}

function PageHeading({
  eyebrow,
  title,
  description,
}: {
  eyebrow: string;
  title: string;
  description: string;
}) {
  return (
    <header className="grid gap-2">
      <Badge className="w-fit" variant="secondary">
        {eyebrow}
      </Badge>
      <h2 className="text-3xl font-semibold tracking-normal">{title}</h2>
      <p className="max-w-3xl text-sm leading-6 text-muted-foreground">{description}</p>
    </header>
  );
}

function Panel({
  title,
  icon: Icon,
  children,
}: {
  title: string;
  icon: typeof Database;
  children: React.ReactNode;
}) {
  return (
    <section className="rounded-lg border bg-card p-4">
      <div className="mb-4 flex items-center gap-2">
        <Icon className="size-4 text-muted-foreground" aria-hidden="true" />
        <h3 className="font-semibold">{title}</h3>
      </div>
      {children}
    </section>
  );
}

function ActionResult({ title, value }: { title: string; value: string }) {
  return (
    <div
      aria-live="polite"
      className="rounded-md border bg-background px-3 py-2 text-sm"
      role="status"
    >
      <p className="font-medium">{title}</p>
      <p className="mt-1 leading-6 text-muted-foreground">{value}</p>
    </div>
  );
}

function SummaryLine({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-3 rounded-md border bg-background px-3 py-2">
      <span className="text-sm text-muted-foreground">{label}</span>
      <span className="font-medium">{value}</span>
    </div>
  );
}

function ToggleLine({
  checked,
  label,
  onChange,
}: {
  checked: boolean;
  label: string;
  onChange?: (checked: boolean) => void;
}) {
  return (
    <label className="flex items-center justify-between gap-3">
      <span>{label}</span>
      <input
        checked={checked}
        onChange={(event) => onChange?.(event.target.checked)}
        readOnly={!onChange}
        type="checkbox"
      />
    </label>
  );
}

function MetricCard({
  label,
  value,
  description,
}: {
  label: string;
  value: string;
  description?: string;
}) {
  return (
    <div className="rounded-lg border bg-card p-4">
      <p className="text-sm text-muted-foreground">{label}</p>
      <p className="mt-2 text-3xl font-semibold">{value}</p>
      {description ? (
        <p className="mt-2 text-sm leading-6 text-muted-foreground">{description}</p>
      ) : null}
    </div>
  );
}

function FeatureCard({
  icon: Icon,
  title,
  description,
}: {
  icon: typeof Database;
  title: string;
  description: string;
}) {
  return (
    <Card className="rounded-lg">
      <CardHeader>
        <div className="grid size-9 place-items-center rounded-lg bg-accent text-accent-foreground">
          <Icon className="size-4" aria-hidden="true" />
        </div>
        <CardTitle className="text-lg">{title}</CardTitle>
        <CardDescription>{description}</CardDescription>
      </CardHeader>
    </Card>
  );
}

function groupMemoriesByType(memories: DemoMemory[]) {
  return memories.reduce<Record<string, DemoMemory[]>>((groups, memory) => {
    groups[memory.type] = groups[memory.type] ?? [];
    groups[memory.type]?.push(memory);
    return groups;
  }, {});
}

function upsertClient(clients: McpClientConfig[], updatedClient: McpClientConfig) {
  const exists = clients.some((client) => client.id === updatedClient.id);

  if (!exists) {
    return [updatedClient, ...clients];
  }

  return clients.map((client) =>
    client.id === updatedClient.id ? updatedClient : client,
  );
}

function demoEvalReportForUi(): EvalReport {
  const demoReport = runDemoEval(DEMO_EVAL_QUESTIONS);

  return {
    id: "eval_demo_ui",
    question_set_id: "eval_portfolio_demo",
    question_set_name: "Portfolio demo questions",
    generated_at: "2026-05-30T14:30:00+08:00",
    metrics: {
      retrieval_hit_rate: demoReport.metrics.retrievalHitRate,
      citation_accuracy: demoReport.metrics.citationAccuracy,
      stale_context_miss_rate: demoReport.metrics.staleContextMissRate,
      conflict_safe_answer_rate: demoReport.metrics.conflictSafeAnswerRate,
    },
    question_results: DEMO_EVAL_QUESTIONS.map((question) => ({
      question_id: question.id,
      query: question.query,
      returned_memory_ids: [question.expectedMemoryId],
      returned_source_ids: [],
      retrieval_hit: true,
      citation_accurate: true,
      stale_context_missed: true,
      conflict_safe: true,
    })),
    failure_cases: demoReport.failureCases.map((failure, index) => ({
      question_id: `failure_${index}`,
      query: failure.question,
      expected_memory_ids: [failure.expected],
      expected_source_ids: [],
      returned_memory_ids: [failure.retrieved],
      reason: failure.action,
      action: failure.action,
    })),
    path: "",
  };
}

function parseMetadata(value: string): Record<string, string | number> {
  try {
    const parsed = JSON.parse(value) as unknown;

    if (typeof parsed === "object" && parsed !== null) {
      return parsed as Record<string, string | number>;
    }
  } catch {
    return {};
  }

  return {};
}

function formatLocator(locatorJson: string) {
  try {
    const locator = JSON.parse(locatorJson) as {
      source?: string;
      locator?: string;
      heading?: string | null;
      start_line?: number;
      end_line?: number;
    };
    if (locator.locator) {
      return locator.locator;
    }
    const source = locator.source ?? "source";
    const lineRange =
      typeof locator.start_line === "number" && typeof locator.end_line === "number"
        ? `#L${locator.start_line}-L${locator.end_line}`
        : "";
    const heading = locator.heading ? ` · ${locator.heading}` : "";

    return `${source}${lineRange}${heading}`;
  } catch {
    return locatorJson;
  }
}

function formatPercent(value: number) {
  return `${Math.round(value * 100)}%`;
}

function formatDateTime(value: VaultInfo["updated_at"]) {
  const date = new Date(value);

  if (Number.isNaN(date.getTime())) {
    return value;
  }

  return new Intl.DateTimeFormat("zh-CN", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}

function toDisplayableError(error: unknown): DisplayableError {
  if (isAppError(error)) {
    return {
      title: error.code,
      message: error.message,
      detail: error.detail,
      recoveryHint: error.recovery_hint,
    };
  }

  if (error instanceof Error) {
    return {
      title: "启动失败",
      message: error.message,
    };
  }

  return {
    title: "启动失败",
    message: "应用启动时收到无法识别的错误。",
  };
}

function isAppError(error: unknown): error is AppError {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error
  );
}

export default App;
