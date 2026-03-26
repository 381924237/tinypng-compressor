export type CompressionMode = "replace" | "copy";
export type SelectionKind = "file" | "folder";

export type ApiKeyEntry = {
  id: string;
  name: string;
  key: string;
};

export type ApiKeyCheckResult = {
  status: "valid" | "invalid" | "unknown";
  message: string;
  compressionCount: number | null;
  estimatedFreeRemaining: number | null;
};

export type AppSettings = {
  apiKeys: ApiKeyEntry[];
  activeApiKeyId: string | null;
  defaultMode: CompressionMode;
};

export type SelectionItem = {
  path: string;
  kind: SelectionKind;
};

export type FileStatus = "pending" | "compressing" | "success" | "error";

export type FileItem = {
  id: string;
  path: string;
  name: string;
  kind: SelectionKind;
  status: FileStatus;
  originalSize?: number;
  compressedSize?: number;
  outputPath?: string;
  errorMessage?: string;
  compressionCount?: number | null;
  children?: FileItem[];
};

export type CompressionResult = {
  sourcePath: string;
  outputPath: string;
  originalSize: number;
  compressedSize: number;
  compressionCount: number | null;
  mode: CompressionMode;
  status: "success" | "error";
  errorMessage: string | null;
};

export type CompressionSummary = {
  results: CompressionResult[];
  totalDiscovered: number;
  totalSucceeded: number;
  totalFailed: number;
  totalOriginalSize: number;
  totalCompressedSize: number;
  usedApiKeyName: string;
  usedMode: CompressionMode;
};

export type CompressionProgressPayload = {
  result: CompressionResult;
  completed: number;
  total: number;
};

export type CompressionDonePayload = {
  summary: CompressionSummary;
};

export const defaultSettings: AppSettings = {
  apiKeys: [],
  activeApiKeyId: null,
  defaultMode: "replace",
};
