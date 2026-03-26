import type { FileItem } from "../types/compressor";

/**
 * Build a nested FileItem tree from a flat list of absolute file paths.
 * Intermediate directories become `kind: "folder"` nodes with children.
 */
export function buildFileTree(rootPath: string, filePaths: string[]): FileItem[] {
  const sep = rootPath.includes("\\") ? "\\" : "/";
  const normalizedRoot = rootPath.endsWith(sep) ? rootPath : rootPath + sep;

  type TreeNode = {
    name: string;
    fullPath: string;
    files: Map<string, string>;
    dirs: Map<string, TreeNode>;
  };

  const root: TreeNode = { name: "", fullPath: rootPath, files: new Map(), dirs: new Map() };

  for (const filePath of filePaths) {
    const relative = filePath.startsWith(normalizedRoot)
      ? filePath.slice(normalizedRoot.length)
      : filePath;
    const parts = relative.split(/[/\\]/);
    let current = root;

    for (let i = 0; i < parts.length - 1; i++) {
      const dirName = parts[i];
      if (!current.dirs.has(dirName)) {
        const dirFullPath = normalizedRoot + parts.slice(0, i + 1).join(sep);
        current.dirs.set(dirName, {
          name: dirName,
          fullPath: dirFullPath,
          files: new Map(),
          dirs: new Map(),
        });
      }
      current = current.dirs.get(dirName)!;
    }

    const fileName = parts[parts.length - 1];
    current.files.set(fileName, filePath);
  }

  function toFileItems(node: TreeNode): FileItem[] {
    const items: FileItem[] = [];

    const sortedDirs = [...node.dirs.values()].sort((a, b) => a.name.localeCompare(b.name));
    for (const dir of sortedDirs) {
      const children = toFileItems(dir);
      items.push({
        id: crypto.randomUUID(),
        path: dir.fullPath,
        name: dir.name,
        kind: "folder",
        status: "pending",
        children: children.length > 0 ? children : undefined,
      });
    }

    const sortedFiles = [...node.files.entries()].sort(([a], [b]) => a.localeCompare(b));
    for (const [name, fullPath] of sortedFiles) {
      items.push({
        id: crypto.randomUUID(),
        path: fullPath,
        name,
        kind: "file",
        status: "pending",
      });
    }

    return items;
  }

  return toFileItems(root);
}
