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

export const readFontFamilies = () => invoke<string[]>("font_families");
export const readBrowserIcons = () => invoke<Record<string, string>>("browser_icons");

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
export const readFavicons = (browserId: string, urls: string[]) =>
  invoke<Record<string, string>>("page_icons", { browserId, urls });
export const openTab = (browserId: string, url: string) => invoke<void>("ferry_open", { browserId, url });
export const openAutomationSettings = () => invoke<void>("open_automation_settings");
export const saveReport = (name: string, text: string) => invoke<void>("save_report", { name, text });

export interface ProfileRef {
  id: string;
  browserId: string;
  browserName: string;
  profileName: string;
}

export interface Entry {
  name: string;
  url: string;
  folder: string;
  nodeId: string;
  source: "local" | "account";
  web: boolean;
  hasIcon: boolean | null;
  copies: number;
}

export interface Library {
  entries: Entry[];
  sync: "enabled" | "disabled" | "unknown";
  accountHidden: boolean;
}

export const readSources = () => invoke<{ profiles: ProfileRef[]; blocked: string[] }>("library_sources");
export const readLibrary = (profileId: string) => invoke<Library>("library_read", { profileId });
export interface Reason {
  code: string;
  value: string | null;
}

export interface Finding {
  url: string;
  category: "dead" | "uncertain" | "moved";
  reason: Reason;
}

export interface LinkProgress {
  pass: number;
  done: number;
  total: number;
  url: string;
}

export function checkLinks(profileId: string, progress: (p: LinkProgress) => void) {
  const onProgress = new Channel<LinkProgress>();
  onProgress.onmessage = progress;
  return invoke<{ checked: number; findings: Finding[]; cancelled: boolean }>("links_check", { profileId, onProgress });
}

export const cancelLinks = () => invoke<void>("links_cancel");
export type Why = "duplicate" | "dead" | "checked";

export interface Removal {
  nodeId: string;
  url: string;
  why: Why;
}

export interface WriteStatus {
  running: boolean;
  sync: "enabled" | "disabled" | "unknown";
}

export interface Backup {
  id: string;
  category: "bookmarks" | "favicons";
  tool: string | null;
  beforeRestore: boolean;
  date: number;
  size: number;
  count: number | null;
}

export const readWriteStatus = (profileId: string) => invoke<WriteStatus>("write_status", { profileId });
export const removeBookmarks = (profileId: string, removals: Removal[]) =>
  invoke<string>("bookmarks_remove", { profileId, removals });
export const listBackups = (profileId: string) => invoke<Backup[]>("backups_list", { profileId });
export const restoreBackup = (profileId: string, backupId: string) => invoke<void>("backup_restore", { profileId, backupId });
export const revealBackup = (profileId: string, backupId: string) => invoke<void>("backup_reveal", { profileId, backupId });
export interface IconResult {
  url: string;
  status: "found" | "none" | "failed";
  preview: string | null;
  reason: Reason | null;
}

/** `null` : la recherche a été arrêtée. */
export function searchIcons(profileId: string, progress: (p: LinkProgress) => void) {
  const onProgress = new Channel<LinkProgress>();
  onProgress.onmessage = progress;
  return invoke<IconResult[] | null>("icons_search", { profileId, onProgress });
}

export const cancelIcons = () => invoke<void>("icons_cancel");
export const writeIcons = (profileId: string) => invoke<number>("icons_write", { profileId });
export interface EchoItem {
  root: string;
  path: string[];
  name: string;
  url: string;
}

export interface UrlOptions {
  ignoreScheme: boolean;
  ignoreWww: boolean;
  ignoreQuery: boolean;
}

export interface Comparison {
  sourceCount: number;
  ignored: number;
  merge: { toAdd: EchoItem[]; alreadyPresent: number; sourceDuplicates: number; newFolders: number };
  mirror: {
    toAdd: EchoItem[];
    toRemove: EchoItem[];
    nonWebToRemove: number;
    unchanged: number;
    foldersToAdd: number;
    foldersToRemove: number;
    identical: boolean;
  };
  targetSync: WriteStatus["sync"];
}

export const compareProfiles = (sourceId: string, targetId: string, mode: "anywhere" | "sameFolder", options: UrlOptions) =>
  invoke<Comparison>("echo_compare", { sourceId, targetId, mode, options });
export const openDiskAccessSettings = () => invoke<void>("open_disk_access_settings");
export const relaunch = () => invoke<void>("relaunch");

export interface EchoRequest {
  mode: "anywhere" | "sameFolder";
  options: UrlOptions;
  /** La comparaison que l'utilisateur a vue : le moteur refuse si elle a changé. */
  expected: { kind: "merge"; toAdd: EchoItem[] } | { kind: "mirror"; plan: Comparison["mirror"] };
  copyIcons: boolean;
}
export interface EchoSummary {
  added: number;
  removed: number;
  iconsCopied: number;
  iconsMissing: number;
  iconsNote: "noDatabase" | "sourceUnreadable" | "writeFailed" | null;
}
export const applyEcho = (sourceId: string, targetId: string, request: EchoRequest) =>
  invoke<EchoSummary>("echo_apply", { sourceId, targetId, request });

export interface SettingsState {
  settings: { backupDirectory: string; autoPrune: boolean; keepBeforeWrite: number; keepBeforeRestore: number };
  folder: string;
}
export const readSettings = () => invoke<SettingsState>("settings_get");
export const setPruning = ({ autoPrune, keepBeforeWrite, keepBeforeRestore }: SettingsState["settings"]) =>
  invoke<SettingsState>("settings_set_pruning", { autoPrune, keepBeforeWrite, keepBeforeRestore });
export const changeBackupFolder = (useDefault: boolean) => invoke<number>("backup_folder_change", { useDefault });
export const moveBackups = () => invoke<number>("backup_folder_move");
export const openBackupFolder = () => invoke<void>("backup_folder_open");
export const cleanBackups = () => invoke<number>("backups_clean");
export const deleteBackup = (profileId: string, backupId: string) => invoke<void>("backup_delete", { profileId, backupId });

export const updatesEnabled = () => invoke<boolean>("updates_enabled");
export interface UpdateInfo {
  version: string;
  /** Notes de version, dans les deux langues (sections `<!-- lang:xx -->`). */
  notes: string;
}
export const checkUpdate = () => invoke<UpdateInfo | null>("update_check");
export const installUpdate = () => invoke<void>("update_install");

export const supportedBrowsers = () => invoke<string[]>("supported_browsers");
export const openRepository = () => invoke<void>("open_repository");
export const setMenuLanguage = (language: string) => invoke<void>("set_menu_language", { language });
