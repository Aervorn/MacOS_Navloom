import { Channel, invoke } from "@tauri-apps/api/core";

export interface Tab {
  id: string | null;
  title: string;
  url: string;
  active: boolean;
  canClose: boolean;
  workspaceId: string | null;
}

export interface Workspace {
  id: string;
  name: string | null;
  emoji: string | null;
  position: number;
}

export interface BrowserWindow {
  id: string;
  isPrivate: boolean;
  tabs: Tab[];
  profileName: string | null;
  workspaces: Workspace[];
  activeWorkspaceId: string | null;
}

export type Status = "ok" | "permissionDenied" | "notRunning" | "failed";

export interface BrowserTabs {
  id: string;
  name: string;
  status: Status;
  detail: string | null;
  ms: number;
  windows: BrowserWindow[];
}

export interface Target {
  id: string;
  name: string;
}

export interface TransferOptions {
  singleWindow: boolean;
  windowPerWorkspace: boolean;
  keepPrivate: boolean;
  closeOriginals: boolean;
}

export interface TransferRequest extends TransferOptions {
  /** Les onglets cochés, fenêtre par fenêtre. */
  sources: { browserId: string; window: BrowserWindow }[];
  targetId: string;
}

export interface Plan {
  windows: { isPrivate: boolean; tabs: { browserId: string; canClose: boolean }[] }[];
  skippedInternal: number;
  skippedSameBrowser: number;
}

export interface Summary {
  browserName: string;
  openedTabs: number;
  openedWindows: number;
  skipped: number;
  errors: { status: Status; detail: string | null }[];
  closing: {
    closed: number;
    changed: number;
    failed: number;
    unconfirmed: number;
    otherSpace: number;
  } | null;
}

export const readTabs = () => invoke<BrowserTabs[]>("ferry_read");
export const readTargets = () => invoke<Target[]>("ferry_targets");
export const planTransfer = (request: TransferRequest) => invoke<Plan>("ferry_plan", { request });

export function runTransfer(request: TransferRequest, progress: (done: number) => void) {
  const onProgress = new Channel<number>();
  onProgress.onmessage = progress;
  return invoke<Summary>("ferry_transfer", { request, onProgress });
}
