import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  ApiKeyCheckResult,
  AppSettings,
  CompressionDonePayload,
  CompressionProgressPayload,
  SelectionItem,
} from "../types/compressor";

export function loadSettings() {
  return invoke<AppSettings>("load_settings");
}

export function saveSettings(settings: AppSettings) {
  return invoke<AppSettings>("save_settings", { settings });
}

export function pickImageFiles() {
  return invoke<string[] | null>("pick_image_files");
}

export function pickImageFolder() {
  return invoke<string | null>("pick_image_folder");
}

export function scanFolder(folder: string) {
  return invoke<string[]>("scan_folder", { folder });
}

export function checkApiKeyStatus(apiKey: string) {
  return invoke<ApiKeyCheckResult>("check_api_key_status", { apiKey });
}

export function compressImages(request: {
  selection: SelectionItem[];
  mode: AppSettings["defaultMode"];
  apiKeyId: string | null;
}) {
  return invoke<number>("compress_images", { request });
}

export function onCompressionProgress(
  handler: (payload: CompressionProgressPayload) => void,
): Promise<UnlistenFn> {
  return listen<CompressionProgressPayload>("compression:progress", (event) => {
    handler(event.payload);
  });
}

export function onCompressionDone(
  handler: (payload: CompressionDonePayload) => void,
): Promise<UnlistenFn> {
  return listen<CompressionDonePayload>("compression:done", (event) => {
    handler(event.payload);
  });
}
