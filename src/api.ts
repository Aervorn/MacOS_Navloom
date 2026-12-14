import { invoke } from "@tauri-apps/api/core";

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

export interface BrowserTabs {
  id: string;
  name: string;
  status: "ok" | "permissionDenied" | "notRunning" | "failed";
  detail: string | null;
  ms: number;
  windows: BrowserWindow[];
}

export const readTabs = () => invoke<BrowserTabs[]>("ferry_read");
