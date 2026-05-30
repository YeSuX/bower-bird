import { useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  Archive,
  CheckCircle2,
  Database,
  FileSearch,
  FileText,
  FolderOpen,
  GitBranch,
  Link,
  LoaderCircle,
  Plus,
  RefreshCcw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";

import {
  createRequestGate,
  createVaultFromPickedDirectory,
  openVaultFromPickedDirectory,
  type OnboardingError,
} from "@/app/onboarding-flow";
import { APP_SHELL_NAVIGATION } from "@/app/app-shell-state";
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
  getAppBootState,
  listSources,
  openExistingVault,
  pickSourceFile,
  pickVaultDirectory,
  type AppBootState,
  type AppError,
  type SourceRecord,
  type VaultInfo,
} from "@/lib/tauri";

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

const unavailableReasonText: Record<
  Extract<AppBootState, { status: "vault_unavailable" }>["reason"],
  string
> = {
  missing: "上次打开的 vault 路径不存在",
  permission_denied: "当前系统权限无法访问该 vault",
  invalid_manifest: "vault manifest 无法通过校验",
};

/**
 * Bowerbird 的前端根组件。
 *
 * M0.6 的职责是在应用打开后立即调用 Rust command，
 * 再根据 boot state 切换到首次使用、主界面或 vault 恢复页面。
 */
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

    /*
     * React StrictMode 在开发阶段会重复挂载组件。
     * 这个标记能避免已经卸载的那次异步返回继续写入 state。
     */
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
      className="grid min-h-screen place-items-center bg-[radial-gradient(circle_at_top_left,var(--accent),transparent_38%),var(--background)] p-6"
      aria-label="Bowerbird loading"
    >
      <Card className="w-full max-w-lg gap-5 rounded-lg">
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
    /*
     * requestGateRef 是同步 guard。它和 disabled 状态一起防止快速双击触发多个
     * pick/create command。
     */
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
    <main className="min-h-screen bg-background p-6">
      <section className="mx-auto grid min-h-[calc(100vh-3rem)] max-w-5xl content-center gap-6">
        <div className="max-w-2xl space-y-4">
          <Badge variant="secondary">首次启动</Badge>
          <h1 className="text-4xl font-semibold tracking-normal text-balance">
            创建或打开一个本地 vault
          </h1>
          <p className="max-w-xl text-base leading-7 text-muted-foreground">
            Bowerbird 会把个人项目、笔记、issue 和网页资料整理成可检索、可引用、可授权给 AI 工具调用的本地上下文系统。
          </p>
        </div>

        <div className="grid gap-4 md:grid-cols-3">
          <FeatureCard
            description="vault、manifest 和索引都落在用户选择的本机目录。"
            icon={Database}
            title="本地优先"
          />
          <FeatureCard
            description="每条记忆都需要来源、更新时间和可信度。"
            icon={ShieldCheck}
            title="可追溯"
          />
          <FeatureCard
            description="启动后优先进入资料列表、搜索和知识卡片。"
            icon={FileSearch}
            title="面向检索"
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
  const requestGateRef = useRef<ReturnType<typeof createRequestGate> | null>(
    null,
  );
  const [switchState, setSwitchState] = useState<
    | { status: "idle" }
    | { status: "picking" }
    | { status: "opening" }
    | { status: "failed"; error: OnboardingError }
  >({ status: "idle" });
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
    <main className="grid min-h-screen grid-cols-1 bg-background md:grid-cols-[240px_1fr]">
      <aside className="border-b bg-sidebar p-4 md:border-r md:border-b-0">
        <div className="flex items-center gap-2">
          <div className="grid size-8 place-items-center rounded-lg bg-primary text-primary-foreground">
            <Sparkles className="size-4" aria-hidden="true" />
          </div>
          <div>
            <p className="text-sm font-semibold">Bowerbird</p>
            <p className="text-xs text-muted-foreground">Memory Vault</p>
          </div>
        </div>

        <Separator className="my-4" />

        <nav className="grid gap-1.5" aria-label="Bowerbird sections">
          {APP_SHELL_NAVIGATION.map((item) => (
            <Button
              aria-disabled={item.disabled}
              className="h-auto justify-between gap-3 px-2.5 py-2"
              disabled={item.disabled}
              key={item.label}
              variant="ghost"
            >
              <span>{item.label}</span>
              {item.badge ? (
                <Badge className="text-[0.65rem]" variant="outline">
                  {item.badge}
                </Badge>
              ) : null}
            </Button>
          ))}
        </nav>
      </aside>

      <section className="p-6">
        <div className="mx-auto grid max-w-6xl gap-5">
          <header className="flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
            <div>
              <Badge variant="secondary">
                <CheckCircle2 />
                Vault ready
              </Badge>
              <h1 className="mt-3 text-3xl font-semibold tracking-normal">
                {vault.display_name}
              </h1>
              <p className="mt-2 break-all text-sm text-muted-foreground">
                {vault.path}
              </p>
            </div>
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
          </header>

          <div className="flex flex-wrap gap-2">
            <Badge variant="outline">schema v{vault.schema_version}</Badge>
            <Badge variant="outline">created {formatDateTime(vault.created_at)}</Badge>
            <Badge variant="outline">updated {formatDateTime(vault.updated_at)}</Badge>
          </div>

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

          <SourcesPanel />
        </div>
      </section>
    </main>
  );
}

type SourcesPanelState =
  | { status: "idle"; sources: SourceRecord[] }
  | { status: "loading"; sources: SourceRecord[] }
  | { status: "failed"; sources: SourceRecord[]; error: DisplayableError };

function SourcesPanel() {
  const [state, setState] = useState<SourcesPanelState>({
    status: "idle",
    sources: [],
  });
  const [url, setUrl] = useState("");
  const [action, setAction] = useState<
    "idle" | "file" | "directory" | "git_repo" | "url" | "refresh"
  >("idle");
  const isBusy = action !== "idle";

  async function loadSources() {
    setState((current) => ({
      status: "loading",
      sources: current.sources,
    }));

    try {
      const result = await listSources();
      setState({
        status: "idle",
        sources: result.sources,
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

  return (
    <section className="grid gap-4" aria-label="Sources">
      <div className="flex flex-col gap-3 rounded-lg border bg-card p-4 md:flex-row md:items-center md:justify-between">
        <div>
          <h2 className="text-xl font-semibold tracking-normal">资料</h2>
          <p className="mt-1 text-sm text-muted-foreground">
            {summarizeSourceCount(state.sources.length)}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button disabled={isBusy} onClick={handleAddFile} variant="outline">
            {action === "file" ? (
              <LoaderCircle className="animate-spin" />
            ) : (
              <FileText />
            )}
            添加文件
          </Button>
          <Button disabled={isBusy} onClick={handleAddDirectory} variant="outline">
            {action === "directory" ? (
              <LoaderCircle className="animate-spin" />
            ) : (
              <FolderOpen />
            )}
            添加目录
          </Button>
          <Button disabled={isBusy} onClick={handleAddGitRepo} variant="outline">
            {action === "git_repo" ? (
              <LoaderCircle className="animate-spin" />
            ) : (
              <GitBranch />
            )}
            添加 repo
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
            刷新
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
          添加 URL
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

      {state.sources.length === 0 ? (
        <section className="grid min-h-[300px] place-items-center rounded-lg border border-dashed bg-muted/20 p-8">
          <div className="max-w-md text-center">
            <div className="mx-auto grid size-10 place-items-center rounded-lg border bg-background text-muted-foreground">
              <FileSearch className="size-5" aria-hidden="true" />
            </div>
            <h3 className="mt-5 text-xl font-semibold tracking-normal">
              当前 vault 还没有资料
            </h3>
            <p className="mt-2 text-sm leading-6 text-muted-foreground">
              添加 Markdown、PDF、URL 或本地 Git repo 后，Bowerbird 会把它们登记到 source registry。
            </p>
            <Button className="mt-5" disabled={isBusy} onClick={handleAddFile}>
              <Plus />
              添加第一份资料
            </Button>
          </div>
        </section>
      ) : (
        <div className="grid gap-3">
          {state.sources.map((source) => (
            <SourceListItem key={source.id} source={source} />
          ))}
        </div>
      )}
    </section>
  );
}

function SourceListItem({ source }: { source: SourceRecord }) {
  return (
    <article className="rounded-lg border bg-card p-4">
      <div className="flex flex-col gap-3 md:flex-row md:items-start md:justify-between">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant="secondary">{SOURCE_TYPE_LABELS[source.source_type]}</Badge>
            <Badge variant="outline">{SOURCE_STATUS_LABELS[source.status]}</Badge>
          </div>
          <h3 className="mt-3 text-base font-semibold tracking-normal break-words">
            {sourceTitle(source)}
          </h3>
          <p className="mt-1 break-all text-sm text-muted-foreground">
            {sourceSubtitle(source)}
          </p>
        </div>
        <div className="text-left text-xs text-muted-foreground md:text-right">
          <p>imported {formatDateTime(source.imported_at)}</p>
          <p>updated {formatDateTime(source.updated_at)}</p>
        </div>
      </div>
    </article>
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
