import { create } from "zustand";

import {
  checkApiKeyStatus,
  compressImages,
  loadSettings as loadSettingsFromTauri,
  onCompressionDone,
  onCompressionProgress,
  pickImageFiles,
  pickImageFolder,
  saveSettings,
  scanFolder,
} from "../api/tauri";
import {
  defaultSettings,
  type ApiKeyCheckResult,
  type ApiKeyEntry,
  type AppSettings,
  type CompressionMode,
  type CompressionResult,
  type CompressionSummary,
  type FileItem,
  type SelectionItem,
} from "../types/compressor";
import { getErrorMessage } from "../utils/error";
import { isSupportedImagePath } from "../utils/imagePath";
import { basename } from "../utils/path";
import { buildFileTree } from "../utils/tree";

type CompressorStore = {
  settings: AppSettings;
  fileList: FileItem[];
  result: CompressionSummary | null;
  loading: boolean;
  saving: boolean;
  compressing: boolean;
  checkingKeyId: string | null;
  apiKeyChecks: Record<string, ApiKeyCheckResult>;
  message: string;
  error: string | null;
  hasLoaded: boolean;
  loadSettings: () => Promise<void>;
  updateSettings: (updater: (settings: AppSettings) => AppSettings) => void;
  setDefaultMode: (mode: CompressionMode) => void;
  updateApiKey: (id: string, patch: Partial<ApiKeyEntry>) => void;
  clearApiKeyCheck: (id: string) => void;
  addApiKey: (name: string, key: string) => Promise<boolean>;
  saveCurrentSettings: () => Promise<void>;
  setActiveApiKey: (id: string) => Promise<void>;
  removeApiKey: (id: string) => Promise<void>;
  checkApiKey: (id: string, key: string) => Promise<void>;
  pickFiles: () => Promise<void>;
  pickFolder: () => Promise<void>;
  addPathsFromDrop: (paths: string[]) => Promise<void>;
  clearFileList: () => void;
  removeFileItem: (id: string) => void;
  compress: () => Promise<void>;
  totalFileCount: () => number;
};

async function persistSettings(nextSettings: AppSettings) {
  return saveSettings(nextSettings);
}

function createFileItems(paths: string[], kind: "file" | "folder"): FileItem[] {
  return paths.map((path) => ({
    id: crypto.randomUUID(),
    path,
    name: basename(path),
    kind,
    status: "pending" as const,
  }));
}

function countFilesRecursive(items: FileItem[]): number {
  let count = 0;
  for (const item of items) {
    if (item.kind === "file") {
      count += 1;
    } else if (item.children) {
      count += countFilesRecursive(item.children);
    } else {
      count += 1;
    }
  }
  return count;
}

function aggregateStatus(items: FileItem[]): FileItem["status"] {
  if (items.length === 0) return "pending";
  const statuses = collectLeafStatuses(items);
  if (statuses.has("compressing")) return "compressing";
  if (statuses.size === 1 && statuses.has("success")) return "success";
  if (statuses.has("error")) return "error";
  return "pending";
}

function collectLeafStatuses(items: FileItem[]): Set<FileItem["status"]> {
  const statuses = new Set<FileItem["status"]>();
  for (const item of items) {
    if (item.kind === "file") {
      statuses.add(item.status);
    } else if (item.children) {
      for (const s of collectLeafStatuses(item.children)) {
        statuses.add(s);
      }
    }
  }
  return statuses;
}

function resetPendingToCompressing(items: FileItem[]): FileItem[] {
  return items.map((item) => {
    if (item.kind === "file") {
      if (item.status !== "pending") return item;
      return {
        ...item,
        status: "compressing" as const,
        originalSize: undefined,
        compressedSize: undefined,
        outputPath: undefined,
        errorMessage: undefined,
        compressionCount: undefined,
      };
    }

    const updatedChildren = item.children
      ? resetPendingToCompressing(item.children)
      : undefined;

    return {
      ...item,
      children: updatedChildren,
      status: updatedChildren ? aggregateStatus(updatedChildren) : item.status,
    };
  });
}

function collectPendingFiles(items: FileItem[]): SelectionItem[] {
  const result: SelectionItem[] = [];
  for (const item of items) {
    if (item.kind === "file" && item.status === "pending") {
      result.push({ path: item.path, kind: "file" });
    } else if (item.children) {
      result.push(...collectPendingFiles(item.children));
    }
  }
  return result;
}

function applySingleResultToTree(
  items: FileItem[],
  result: CompressionResult,
): FileItem[] {
  return items.map((item) => {
    if (item.kind === "file") {
      if (item.path !== result.sourcePath) return item;
      return {
        ...item,
        status: (result.status === "success" ? "success" : "error") as FileItem["status"],
        originalSize: result.originalSize,
        compressedSize: result.compressedSize,
        outputPath: result.outputPath,
        errorMessage: result.errorMessage ?? undefined,
        compressionCount: result.compressionCount,
      };
    }

    if (!item.children) return item;

    const updatedChildren = applySingleResultToTree(item.children, result);
    return {
      ...item,
      children: updatedChildren,
      status: aggregateStatus(updatedChildren),
    };
  });
}

function applyErrorToTree(items: FileItem[], errMsg: string): FileItem[] {
  return items.map((item) => ({
    ...item,
    status: "error" as const,
    errorMessage: item.status === "compressing" ? errMsg : item.errorMessage,
    children: item.children ? applyErrorToTree(item.children, errMsg) : undefined,
  }));
}

export const useCompressorStore = create<CompressorStore>((set, get) => ({
  settings: defaultSettings,
  fileList: [],
  result: null,
  loading: true,
  saving: false,
  compressing: false,
  checkingKeyId: null,
  apiKeyChecks: {},
  message: "正在加载配置...",
  error: null,
  hasLoaded: false,

  async loadSettings() {
    if (get().hasLoaded) {
      return;
    }

    try {
      set({ loading: true });
      const loaded = await loadSettingsFromTauri();
      set({
        settings: loaded,
        error: null,
        message: "配置已加载",
        loading: false,
        hasLoaded: true,
      });
    } catch (error) {
      set({
        error: getErrorMessage(error),
        message: "加载配置失败",
        loading: false,
        hasLoaded: true,
      });
    }
  },

  updateSettings(updater) {
    set((state) => ({
      settings: updater(state.settings),
    }));
  },

  setDefaultMode(mode) {
    set((state) => ({
      settings: {
        ...state.settings,
        defaultMode: mode,
      },
    }));
  },

  updateApiKey(id, patch) {
    set((state) => ({
      settings: {
        ...state.settings,
        apiKeys: state.settings.apiKeys.map((entry) =>
          entry.id === id ? { ...entry, ...patch } : entry,
        ),
      },
      apiKeyChecks: state.apiKeyChecks[id]
        ? Object.fromEntries(
            Object.entries(state.apiKeyChecks).filter(([entryId]) => entryId !== id),
          )
        : state.apiKeyChecks,
    }));
  },

  clearApiKeyCheck(id) {
    set((state) => {
      if (!(id in state.apiKeyChecks)) {
        return state;
      }

      const next = { ...state.apiKeyChecks };
      delete next[id];
      return { apiKeyChecks: next };
    });
  },

  async addApiKey(name, key) {
    const trimmedKey = key.trim();
    const trimmedName = name.trim();

    if (!trimmedKey) {
      set({ error: "请输入 TinyPNG API Key" });
      return false;
    }

    const { settings } = get();

    const duplicate = settings.apiKeys.find((entry) => entry.key === trimmedKey);
    if (duplicate) {
      set({ error: `该 API Key 已存在（${duplicate.name}），无需重复添加` });
      return false;
    }
    const newId = crypto.randomUUID();
    const nextSettings: AppSettings = {
      ...settings,
      apiKeys: [
        ...settings.apiKeys,
        {
          id: newId,
          name: trimmedName || `API Key ${settings.apiKeys.length + 1}`,
          key: trimmedKey,
        },
      ],
      activeApiKeyId: settings.activeApiKeyId ?? newId,
    };

    try {
      set({ saving: true, error: null });
      const saved = await persistSettings(nextSettings);
      set({
        settings: saved,
        saving: false,
        message: "API Key 已添加",
      });
      return true;
    } catch (error) {
      set({
        error: getErrorMessage(error),
        saving: false,
      });
      return false;
    }
  },

  async saveCurrentSettings() {
    try {
      set({ saving: true, error: null });
      const saved = await persistSettings(get().settings);
      set({
        settings: saved,
        saving: false,
        message: "设置已保存",
      });
    } catch (error) {
      set({
        error: getErrorMessage(error),
        saving: false,
      });
    }
  },

  async setActiveApiKey(id) {
    const nextSettings = {
      ...get().settings,
      activeApiKeyId: id,
    };

    try {
      set({ saving: true, error: null });
      const saved = await persistSettings(nextSettings);
      set({
        settings: saved,
        saving: false,
        message: "已切换当前使用的 API Key",
      });
    } catch (error) {
      set({
        error: getErrorMessage(error),
        saving: false,
      });
    }
  },

  async removeApiKey(id) {
    const { settings } = get();
    const nextApiKeys = settings.apiKeys.filter((item) => item.id !== id);
    const nextSettings = {
      ...settings,
      apiKeys: nextApiKeys,
      activeApiKeyId:
        settings.activeApiKeyId === id ? nextApiKeys[0]?.id ?? null : settings.activeApiKeyId,
    };

    try {
      set({ saving: true, error: null });
      const saved = await persistSettings(nextSettings);
      set((state) => {
        const nextChecks = { ...state.apiKeyChecks };
        delete nextChecks[id];

        return {
          settings: saved,
          apiKeyChecks: nextChecks,
          saving: false,
          message: "API Key 已删除",
        };
      });
    } catch (error) {
      set({
        error: getErrorMessage(error),
        saving: false,
      });
    }
  },

  async checkApiKey(id, key) {
    if (!key.trim()) {
      set({ error: "请先输入 API Key" });
      return;
    }

    try {
      set({ checkingKeyId: id, error: null });
      const checkResult = await checkApiKeyStatus(key);
      set((state) => ({
        apiKeyChecks: {
          ...state.apiKeyChecks,
          [id]: checkResult,
        },
        checkingKeyId: null,
        message:
          checkResult.status === "valid"
            ? "API Key 检测完成"
            : "API Key 不可用，请检查后重试",
      }));
    } catch (error) {
      set({
        error: getErrorMessage(error),
        checkingKeyId: null,
      });
    }
  },

  async pickFiles() {
    try {
      set({ error: null });
      const paths = await pickImageFiles();
      if (paths && paths.length > 0) {
        set((state) => {
          const existingPaths = new Set(state.fileList.map((f) => f.path));
          const newPaths = paths.filter((p) => !existingPaths.has(p));
          if (newPaths.length === 0) return state;
          const newItems = createFileItems(newPaths, "file");
          return {
            fileList: [...newItems, ...state.fileList],
            message: `已选择 ${newPaths.length} 个图片文件`,
          };
        });
      }
    } catch (error) {
      set({ error: getErrorMessage(error) });
    }
  },

  async pickFolder() {
    try {
      set({ error: null });
      const folder = await pickImageFolder();
      if (!folder) return;

      const existing = get().fileList.some((f) => f.path === folder);
      if (existing) return;

      const filePaths = await scanFolder(folder);
      const children = buildFileTree(folder, filePaths);
      const fileCount = countFilesRecursive(children);

      set((state) => {
        if (state.fileList.some((f) => f.path === folder)) return state;
        const newItem: FileItem = {
          id: crypto.randomUUID(),
          path: folder,
          name: basename(folder),
          kind: "folder",
          status: "pending",
          children: children.length > 0 ? children : undefined,
        };
        return {
          fileList: [newItem, ...state.fileList],
          message: `已选择文件夹 ${basename(folder)}，包含 ${fileCount} 个图片`,
        };
      });
    } catch (error) {
      set({ error: getErrorMessage(error) });
    }
  },

  async addPathsFromDrop(paths) {
    if (get().compressing) return;

    const unique = [...new Set(paths)];
    if (unique.length === 0) return;

    try {
      set({ error: null });

      const newItems: FileItem[] = [];
      const seenInDrop = new Set<string>();

      for (const path of unique) {
        if (seenInDrop.has(path)) continue;
        seenInDrop.add(path);

        try {
          const filePaths = await scanFolder(path);
          const children = buildFileTree(path, filePaths);
          newItems.push({
            id: crypto.randomUUID(),
            path,
            name: basename(path),
            kind: "folder",
            status: "pending",
            children: children.length > 0 ? children : undefined,
          });
        } catch {
          if (isSupportedImagePath(path)) {
            newItems.push(createFileItems([path], "file")[0]!);
          }
        }
      }

      set((state) => {
        const existing = new Set(state.fileList.map((f) => f.path));
        const toAdd = newItems.filter((item) => !existing.has(item.path));
        if (toAdd.length === 0) {
          return {
            message: "拖入的内容已在列表中，或未包含支持的图片格式",
          };
        }

        const fileCount = toAdd.reduce(
          (n, item) => n + (item.kind === "folder" ? countFilesRecursive(item.children ?? []) : 1),
          0,
        );

        return {
          fileList: [...toAdd, ...state.fileList],
          message: `已通过拖放添加 ${toAdd.length} 项，共 ${fileCount} 个图片文件`,
        };
      });
    } catch (error) {
      set({ error: getErrorMessage(error) });
    }
  },

  clearFileList() {
    set({ fileList: [], result: null });
  },

  removeFileItem(id) {
    set((state) => ({
      fileList: state.fileList.filter((item) => item.id !== id),
    }));
  },

  totalFileCount() {
    return countFilesRecursive(get().fileList);
  },

  async compress() {
    const { fileList, settings } = get();
    const activeApiKey =
      settings.apiKeys.find((item) => item.id === settings.activeApiKeyId) ?? null;

    if (fileList.length === 0) {
      set({ error: "请先选择图片或文件夹" });
      return;
    }

    if (!activeApiKey?.key) {
      set({ error: "请先配置并选中可用的 API Key" });
      return;
    }

    const selection = collectPendingFiles(fileList);
    if (selection.length === 0) {
      set({ error: "没有待压缩的文件" });
      return;
    }

    set((state) => ({
      compressing: true,
      error: null,
      result: null,
      fileList: resetPendingToCompressing(state.fileList),
    }));

    const saved = await persistSettings(settings);

    let unlistenProgress: (() => void) | null = null;
    let unlistenDone: (() => void) | null = null;

    const cleanup = () => {
      unlistenProgress?.();
      unlistenDone?.();
      unlistenProgress = null;
      unlistenDone = null;
    };

    try {
      unlistenProgress = await onCompressionProgress((payload) => {
        set((state) => ({
          fileList: applySingleResultToTree(state.fileList, payload.result),
          message: `压缩进度 ${payload.completed}/${payload.total}`,
        }));
      });

      unlistenDone = await onCompressionDone(async (payload) => {
        cleanup();
        set({
          settings: saved,
          result: payload.summary,
          compressing: false,
          message: `压缩完成，成功 ${payload.summary.totalSucceeded} 个，失败 ${payload.summary.totalFailed} 个`,
        });

        const activeKey = saved.apiKeys.find((k) => k.id === saved.activeApiKeyId);
        if (activeKey) {
          try {
            const checkResult = await checkApiKeyStatus(activeKey.key);
            set((state) => ({
              apiKeyChecks: {
                ...state.apiKeyChecks,
                [activeKey.id]: checkResult,
              },
            }));
          } catch {
            // ignore refresh failure
          }
        }
      });

      await compressImages({
        selection,
        mode: saved.defaultMode,
        apiKeyId: saved.activeApiKeyId,
      });
    } catch (error) {
      cleanup();
      const errMsg = getErrorMessage(error);
      set((state) => ({
        error: errMsg,
        compressing: false,
        fileList: applyErrorToTree(state.fileList, errMsg),
      }));
    }
  },
}));

export function getActiveApiKey(state: CompressorStore) {
  return state.settings.apiKeys.find((item) => item.id === state.settings.activeApiKeyId) ?? null;
}

export function getActiveApiKeyCheck(state: CompressorStore) {
  const activeApiKey = getActiveApiKey(state);
  return activeApiKey ? state.apiKeyChecks[activeApiKey.id] ?? null : null;
}
