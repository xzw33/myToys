export type ActionRunStatus =
  | "pending"
  | "waiting"
  | "running"
  | "success"
  | "focused"
  | "skipped"
  | "failed"
  | "cancelled";

export type SkipReason = "disabled" | "alreadyRunning" | "afterError" | "unknownType";

export interface RunActionPayload {
  runId: string;
  actionId: string;
  index: number;
  status: ActionRunStatus;
  reason?: SkipReason | "userCancel";
  message?: string | null;
  pid?: number | null;
  elapsedMs: number;
}

export interface RunAccepted {
  runId: string;
  workspaceId: string;
  total: number;
  startedAt: number;
}

export interface RunSummary {
  runId: string;
  workspaceId: string;
  startedAt: number;
  finishedAt: number;
  total: number;
  succeeded: number;
  failed: number;
  skipped: number;
  cancelled: number;
  isCancelled: boolean;
}

export interface ActiveActionStatus {
  actionId: string;
  status: string;
  message?: string | null;
}

export interface RunSnapshot {
  runId: string;
  workspaceId: string;
  startedAt: number;
  total: number;
  statuses: ActiveActionStatus[];
}

export type DetectResult =
  | { state: "notRunning" }
  | { state: "running"; pid: number; windowTitle: string | null; hasWindow: boolean }
  | { state: "notApplicable"; reason: string }
  | { state: "invalid"; code: string; message: string };

export interface ApiError {
  code: string;
  message: string;
  detail?: string | null;
}
