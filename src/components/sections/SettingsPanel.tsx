import { useShallow } from "zustand/react/shallow";

import {
  getActiveApiKey,
  getActiveApiKeyCheck,
  useCompressorStore,
} from "../../stores/compressorStore";
import { ApiKeysSection } from "./ApiKeysSection";

export function SettingsPanel() {
  const {
    settings,
    setDefaultMode,
    activeApiKeyName,
    activeApiKeyCheck,
  } = useCompressorStore(
    useShallow((state) => ({
      settings: state.settings,
      setDefaultMode: state.setDefaultMode,
      activeApiKeyName: getActiveApiKey(state)?.name ?? null,
      activeApiKeyCheck: getActiveApiKeyCheck(state),
    })),
  );

  return (
    <div className="settings-panel">
      <div className="settings-scroll">
        <ApiKeysSection />
      </div>

      <div className="settings-footer">
        <div className="mode-grid">
          <label className="mode-card">
            <input
              type="radio"
              name="compression-mode"
              checked={settings.defaultMode === "replace"}
              onChange={() => setDefaultMode("replace")}
            />
            <strong>直接替换</strong>
          </label>

          <label className="mode-card">
            <input
              type="radio"
              name="compression-mode"
              checked={settings.defaultMode === "copy"}
              onChange={() => setDefaultMode("copy")}
            />
            <strong>创建副本</strong>
          </label>
        </div>

        <div className="summary-bar">
          <div>
            <span>当前 Key</span>
            <strong>{activeApiKeyName ?? "未选择"}</strong>
          </div>
          <div>
            <span>状态</span>
            <strong>
              {activeApiKeyCheck
                ? activeApiKeyCheck.status === "valid"
                  ? "可用"
                  : activeApiKeyCheck.status === "invalid"
                    ? "无效"
                    : "待确认"
                : "未检测"}
            </strong>
          </div>
          <div>
            <span>本月已用</span>
            <strong>{activeApiKeyCheck?.compressionCount ?? "-"}</strong>
          </div>
          <div>
            <span>模式</span>
            <strong>{settings.defaultMode === "replace" ? "替换" : "副本"}</strong>
          </div>
        </div>
      </div>
    </div>
  );
}
