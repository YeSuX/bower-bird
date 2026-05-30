import type {
  AppError,
  CreateVaultRequest,
  CreateVaultResult,
  OpenExistingVaultRequest,
  OpenExistingVaultResult,
  PickVaultDirectoryResult,
  VaultInfo,
} from "@/lib/tauri";

export type OnboardingError = {
  title: string;
  message: string;
  detail: string | null;
  recoveryHint: string;
};

export type CreateVaultOutcome =
  | { status: "created"; vault: VaultInfo }
  | { status: "canceled" }
  | { status: "failed"; error: OnboardingError };

export type OpenVaultOutcome =
  | { status: "opened"; vault: VaultInfo }
  | { status: "canceled" }
  | { status: "failed"; error: OnboardingError };

export type OnboardingCommands = {
  pickVaultDirectory: () => Promise<PickVaultDirectoryResult | null>;
  createVault: (request: CreateVaultRequest) => Promise<CreateVaultResult>;
};

export type OpenVaultCommands = {
  pickVaultDirectory: () => Promise<PickVaultDirectoryResult | null>;
  openExistingVault: (
    request: OpenExistingVaultRequest,
  ) => Promise<OpenExistingVaultResult>;
};

export type RequestGateResult<T> =
  | { status: "completed"; value: T }
  | { status: "skipped" };

/**
 * 串行化 Onboarding 的提交动作。
 *
 * React 的 setState 是异步的，快速双击可能在 disabled 生效前触发第二次 handler。
 * 这个 gate 用同步布尔锁挡住第二次调用，确保不会并发创建 vault。
 */
export function createRequestGate() {
  let isLocked = false;

  return {
    async run<T>(task: () => Promise<T>): Promise<RequestGateResult<T>> {
      if (isLocked) {
        return { status: "skipped" };
      }

      isLocked = true;

      try {
        return {
          status: "completed",
          value: await task(),
        };
      } finally {
        isLocked = false;
      }
    },
  };
}

/**
 * 执行首次启动的「选择目录 -> 创建 vault」流程。
 *
 * 目录选择取消不是错误；只有真实 command 失败才会返回 failed，
 * 且保留 Rust 侧给出的 recovery hint，方便 UI 直接展示。
 */
export async function createVaultFromPickedDirectory(
  commands: OnboardingCommands,
): Promise<CreateVaultOutcome> {
  let pickedDirectory: PickVaultDirectoryResult | null;

  try {
    pickedDirectory = await commands.pickVaultDirectory();
  } catch (error) {
    const onboardingError = toOnboardingError(error);

    if (onboardingError === null) {
      return { status: "canceled" };
    }

    return { status: "failed", error: onboardingError };
  }

  if (pickedDirectory === null) {
    return { status: "canceled" };
  }

  try {
    const { vault } = await commands.createVault({
      path: pickedDirectory.path,
      display_name: null,
    });

    return { status: "created", vault };
  } catch (error) {
    const onboardingError = toOnboardingError(error);

    if (onboardingError === null) {
      return { status: "canceled" };
    }

    return { status: "failed", error: onboardingError };
  }
}

/**
 * 执行「选择目录 -> 打开已有 vault」流程。
 *
 * 这个流程用于 AppShell 的 vault 切换；它不创建新结构，只校验并打开已经存在的
 * Bowerbird vault。
 */
export async function openVaultFromPickedDirectory(
  commands: OpenVaultCommands,
): Promise<OpenVaultOutcome> {
  let pickedDirectory: PickVaultDirectoryResult | null;

  try {
    pickedDirectory = await commands.pickVaultDirectory();
  } catch (error) {
    const onboardingError = toOnboardingError(error);

    if (onboardingError === null) {
      return { status: "canceled" };
    }

    return { status: "failed", error: onboardingError };
  }

  if (pickedDirectory === null) {
    return { status: "canceled" };
  }

  try {
    const { vault } = await commands.openExistingVault({
      path: pickedDirectory.path,
    });

    return { status: "opened", vault };
  } catch (error) {
    const onboardingError = toOnboardingError(error);

    if (onboardingError === null) {
      return { status: "canceled" };
    }

    return { status: "failed", error: onboardingError };
  }
}

export function toOnboardingError(error: unknown): OnboardingError | null {
  if (isAppError(error)) {
    if (error.code === "DIALOG_CANCELED") {
      return null;
    }

    return {
      title: error.code,
      message: error.message,
      detail: error.detail ?? null,
      recoveryHint: error.recovery_hint ?? defaultRecoveryHint,
    };
  }

  if (error instanceof Error) {
    return {
      title: "创建失败",
      message: error.message,
      detail: null,
      recoveryHint: defaultRecoveryHint,
    };
  }

  return {
    title: "创建失败",
    message: "创建 vault 时收到无法识别的错误。",
    detail: null,
    recoveryHint: "请重新选择一个空目录后再试。",
  };
}

const defaultRecoveryHint = "请重新选择一个空目录后再试。";

function isAppError(error: unknown): error is AppError {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error
  );
}
