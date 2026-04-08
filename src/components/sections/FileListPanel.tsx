import { useEffect, useRef, useState, type DragEvent } from "react";
import { useShallow } from "zustand/react/shallow";

import { useCompressorStore } from "../../stores/compressorStore";
import { formatBytes } from "../../utils/format";
import type { FileItem, FileStatus } from "../../types/compressor";

const STATUS_CONFIG: Record<FileStatus, { label: string; className: string }> = {
  pending: { label: "待压缩", className: "status-pending" },
  compressing: { label: "压缩中", className: "status-compressing" },
  success: { label: "成功", className: "status-success" },
  error: { label: "失败", className: "status-error" },
};

function countLeaves(items: FileItem[]): { total: number; success: number; error: number } {
  let total = 0;
  let success = 0;
  let error = 0;
  for (const item of items) {
    if (item.kind === "file") {
      total++;
      if (item.status === "success") success++;
      if (item.status === "error") error++;
    } else if (item.children) {
      const sub = countLeaves(item.children);
      total += sub.total;
      success += sub.success;
      error += sub.error;
    }
  }
  return { total, success, error };
}

export function FileListPanel() {
  const {
    fileList,
    loading,
    compressing,
    pickFiles,
    pickFolder,
    clearFileList,
    removeFileItem,
    compress,
    totalFileCount,
  } = useCompressorStore(
    useShallow((state) => ({
      fileList: state.fileList,
      loading: state.loading,
      compressing: state.compressing,
      pickFiles: state.pickFiles,
      pickFolder: state.pickFolder,
      clearFileList: state.clearFileList,
      removeFileItem: state.removeFileItem,
      compress: state.compress,
      totalFileCount: state.totalFileCount,
    })),
  );

  const count = totalFileCount();
  const [dropHighlight, setDropHighlight] = useState(false);
  const fileDragDepth = useRef(0);
  const compressingRef = useRef(compressing);
  compressingRef.current = compressing;

  useEffect(() => {
    if (compressing) {
      fileDragDepth.current = 0;
      setDropHighlight(false);
    }
  }, [compressing]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    void (async () => {
      try {
        const { getCurrentWebview } = await import("@tauri-apps/api/webview");
        unlisten = await getCurrentWebview().onDragDropEvent((event) => {
          if (cancelled || compressingRef.current) return;
          if (event.payload.type === "drop" && event.payload.paths.length > 0) {
            void useCompressorStore.getState().addPathsFromDrop(event.payload.paths);
          }
        });
      } catch {
        // 非 Tauri 环境（如纯浏览器预览）
      }
    })();

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const onListDragEnter = (e: DragEvent) => {
    if (compressing) return;
    if (![...e.dataTransfer.types].includes("Files")) return;
    e.preventDefault();
    fileDragDepth.current += 1;
    setDropHighlight(true);
  };

  const onListDragLeave = (e: DragEvent) => {
    if (compressing) return;
    if (![...e.dataTransfer.types].includes("Files")) return;
    e.preventDefault();
    fileDragDepth.current = Math.max(0, fileDragDepth.current - 1);
    if (fileDragDepth.current === 0) {
      setDropHighlight(false);
    }
  };

  const onListDragOver = (e: DragEvent) => {
    if (compressing) return;
    if (![...e.dataTransfer.types].includes("Files")) return;
    e.preventDefault();
  };

  const onListDrop = (e: DragEvent) => {
    e.preventDefault();
    fileDragDepth.current = 0;
    setDropHighlight(false);
  };

  return (
    <div className="file-list-panel">
      <div className="file-list-header">
        <div className="file-list-title">
          <h2>文件列表</h2>
          <span className="file-count">{count} 个文件</span>
        </div>
        <div className="button-row">
          <button type="button" onClick={() => void pickFiles()} disabled={compressing}>
            选择图片
          </button>
          <button type="button" onClick={() => void pickFolder()} disabled={compressing}>
            选择文件夹
          </button>
          {fileList.length > 0 && (
            <button
              className="ghost-button"
              type="button"
              onClick={clearFileList}
              disabled={compressing}
            >
              清空
            </button>
          )}
          <button
            className="primary-button"
            type="button"
            onClick={() => void compress()}
            disabled={loading || compressing || fileList.length === 0}
          >
            {compressing ? "压缩中..." : "开始压缩"}
          </button>
        </div>
      </div>

      <div
        className={`file-list-scroll${dropHighlight ? " file-list-drop-active" : ""}`}
        onDragEnter={onListDragEnter}
        onDragLeave={onListDragLeave}
        onDragOver={onListDragOver}
        onDrop={onListDrop}
      >
        {fileList.length === 0 ? (
          <div className="empty-state">
            点击上方按钮选择图片或文件夹，或将文件 / 文件夹拖入此区域
          </div>
        ) : (
          <TreeItems
            items={fileList}
            compressing={compressing}
            onRemove={removeFileItem}
            depth={0}
          />
        )}
      </div>
    </div>
  );
}

function TreeItems({
  items,
  compressing,
  onRemove,
  depth,
}: {
  items: FileItem[];
  compressing: boolean;
  onRemove?: (id: string) => void;
  depth: number;
}) {
  return (
    <>
      {items.map((item) =>
        item.kind === "folder" ? (
          <FolderNode
            key={item.id}
            item={item}
            compressing={compressing}
            onRemove={onRemove}
            depth={depth}
          />
        ) : (
          <FileNode
            key={item.id}
            item={item}
            compressing={compressing}
            onRemove={depth === 0 ? onRemove : undefined}
            depth={depth}
          />
        ),
      )}
    </>
  );
}

function FolderNode({
  item,
  compressing,
  onRemove,
  depth,
}: {
  item: FileItem;
  compressing: boolean;
  onRemove?: (id: string) => void;
  depth: number;
}) {
  const [expanded, setExpanded] = useState(true);
  const config = STATUS_CONFIG[item.status];
  const hasChildren = item.children && item.children.length > 0;
  const stats = hasChildren ? countLeaves(item.children!) : null;
  const isNested = depth > 0;

  return (
    <div className={`tree-folder ${isNested ? "tree-folder-nested" : ""}`}>
      <div className={`tree-folder-header ${config.className}`}>
        <button
          className="tree-toggle"
          type="button"
          onClick={() => setExpanded(!expanded)}
          disabled={!hasChildren}
        >
          <span className={`tree-arrow ${expanded && hasChildren ? "expanded" : ""}`}>▶</span>
        </button>
        <span className="file-kind-badge">文件夹</span>
        <span className={`file-status-badge ${config.className}`}>{config.label}</span>
        <strong className="file-card-name">{item.name}</strong>
        {stats && (
          <span className="tree-folder-stats">
            {stats.total} 个文件
            {stats.success > 0 && <span className="tree-stat-success"> · {stats.success} 成功</span>}
            {stats.error > 0 && <span className="tree-stat-error"> · {stats.error} 失败</span>}
          </span>
        )}
        <div className="tree-folder-actions">
          {!compressing && onRemove && depth === 0 && (
            <button
              className="file-card-remove"
              type="button"
              onClick={() => onRemove(item.id)}
              title="移除"
            >
              ×
            </button>
          )}
        </div>
      </div>

      {expanded && hasChildren && (
        <div className="tree-children">
          <TreeItems
            items={item.children!}
            compressing={compressing}
            onRemove={onRemove}
            depth={depth + 1}
          />
        </div>
      )}
    </div>
  );
}

function FileNode({
  item,
  compressing,
  onRemove,
  depth,
}: {
  item: FileItem;
  compressing: boolean;
  onRemove?: (id: string) => void;
  depth: number;
}) {
  const config = STATUS_CONFIG[item.status];
  const isChild = depth > 0;

  return (
    <article className={`file-card ${config.className} ${isChild ? "file-card-child" : ""}`}>
      <div className="file-card-main">
        <div className="file-card-info">
          <span className={`file-status-badge ${config.className}`}>{config.label}</span>
          <strong className="file-card-name">{item.name}</strong>
        </div>
        {!isChild && <p className="file-card-path">{item.path}</p>}
        {item.status === "success" && item.originalSize != null && item.compressedSize != null && (
          <p className="file-card-size">
            {formatBytes(item.originalSize)} → {formatBytes(item.compressedSize)}
            {item.originalSize > 0 && (
              <span className="file-card-saving">
                {" "}(-{Math.round(((item.originalSize - item.compressedSize) / item.originalSize) * 100)}%)
              </span>
            )}
          </p>
        )}
        {item.status === "error" && item.errorMessage && (
          <p className="file-card-error">{item.errorMessage}</p>
        )}
      </div>
      {!compressing && onRemove && (
        <button
          className="file-card-remove"
          type="button"
          onClick={() => onRemove(item.id)}
          title="移除"
        >
          ×
        </button>
      )}
    </article>
  );
}
