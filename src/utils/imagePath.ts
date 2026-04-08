const SUPPORTED_EXTENSIONS = new Set(["png", "jpg", "jpeg", "webp", "avif"]);

export function isSupportedImagePath(path: string): boolean {
  const normalized = path.replace(/\\/g, "/");
  const name = normalized.split("/").pop() ?? "";
  const dot = name.lastIndexOf(".");
  if (dot < 0) return false;
  return SUPPORTED_EXTENSIONS.has(name.slice(dot + 1).toLowerCase());
}
