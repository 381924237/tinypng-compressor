import { useState } from "react";
import { useShallow } from "zustand/react/shallow";

import type { ApiKeyCheckResult, ApiKeyEntry, AppSettings } from "../../types/compressor";
import { useCompressorStore } from "../../stores/compressorStore";

export function ApiKeysSection() {
  const {
    settings,
    saving,
    loading,
    checkingKeyId,
    apiKeyChecks,
    updateApiKey,
    clearApiKeyCheck,
    addApiKey,
    saveCurrentSettings,
    setActiveApiKey,
    checkApiKey,
    removeApiKey,
  } = useCompressorStore(
    useShallow((state) => ({
      settings: state.settings,
      saving: state.saving,
      loading: state.loading,
      checkingKeyId: state.checkingKeyId,
      apiKeyChecks: state.apiKeyChecks,
      updateApiKey: state.updateApiKey,
      clearApiKeyCheck: state.clearApiKeyCheck,
      addApiKey: state.addApiKey,
      saveCurrentSettings: state.saveCurrentSettings,
      setActiveApiKey: state.setActiveApiKey,
      checkApiKey: state.checkApiKey,
      removeApiKey: state.removeApiKey,
    })),
  );
  const [newKeyName, setNewKeyName] = useState("");
  const [newKeyValue, setNewKeyValue] = useState("");

  async function handleAddApiKey() {
    const added = await addApiKey(newKeyName, newKeyValue);
    if (added) {
      setNewKeyName("");
      setNewKeyValue("");
    }
  }

  return (
    <section className="panel">
      <div className="panel-header">
        <h2>API Key</h2>
        <button
          className="ghost-button"
          type="button"
          onClick={() => void saveCurrentSettings()}
          disabled={loading || saving}
        >
          {saving ? "保存中..." : "保存设置"}
        </button>
      </div>

      <div className="key-creator">
        <input
          type="text"
          placeholder="名称"
          value={newKeyName}
          onChange={(event) => setNewKeyName(event.target.value)}
        />
        <input
          type="password"
          placeholder="API Key"
          value={newKeyValue}
          onChange={(event) => setNewKeyValue(event.target.value)}
        />
        <button type="button" onClick={() => void handleAddApiKey()} disabled={saving}>
          添加
        </button>
      </div>

      <div className="key-list">
        {settings.apiKeys.length === 0 ? (
          <div className="empty-state">暂无 API Key</div>
        ) : (
          settings.apiKeys.map((item) => (
            <ApiKeyCard
              key={item.id}
              item={item}
              settings={settings}
              saving={saving}
              checkingKeyId={checkingKeyId}
              checkResult={apiKeyChecks[item.id]}
              clearApiKeyCheck={clearApiKeyCheck}
              updateApiKey={updateApiKey}
              onSetActiveApiKey={setActiveApiKey}
              onCheckApiKey={checkApiKey}
              onRemoveApiKey={removeApiKey}
            />
          ))
        )}
      </div>
    </section>
  );
}

type ApiKeyCardProps = {
  item: ApiKeyEntry;
  settings: AppSettings;
  saving: boolean;
  checkingKeyId: string | null;
  checkResult?: ApiKeyCheckResult;
  clearApiKeyCheck: (id: string) => void;
  updateApiKey: (id: string, patch: Partial<ApiKeyEntry>) => void;
  onSetActiveApiKey: (id: string) => void;
  onCheckApiKey: (id: string, key: string) => void;
  onRemoveApiKey: (id: string) => void;
};

function ApiKeyCard({
  item,
  settings,
  saving,
  checkingKeyId,
  checkResult,
  clearApiKeyCheck,
  updateApiKey,
  onSetActiveApiKey,
  onCheckApiKey,
  onRemoveApiKey,
}: ApiKeyCardProps) {
  return (
    <article className="key-card">
      <label className="key-radio">
        <input
          type="radio"
          name="active-api-key"
          checked={item.id === settings.activeApiKeyId}
          onChange={() => void onSetActiveApiKey(item.id)}
        />
        <span>{item.id === settings.activeApiKeyId ? "当前生效" : "设为当前"}</span>
      </label>

      <div className="key-fields">
        <input
          type="text"
          value={item.name}
          onChange={(event) => {
            clearApiKeyCheck(item.id);
            updateApiKey(item.id, { name: event.target.value });
          }}
        />
        <input
          type="password"
          value={item.key}
          onChange={(event) => {
            clearApiKeyCheck(item.id);
            updateApiKey(item.id, { key: event.target.value });
          }}
        />
      </div>

      {checkResult ? (
        <div className={`key-check-card key-check-${checkResult.status}`}>
          <div className="key-check-header">
            <span className="pill">
              {checkResult.status === "valid"
                ? "可用"
                : checkResult.status === "invalid"
                  ? "无效"
                  : "待确认"}
            </span>
            <strong>{checkResult.message}</strong>
          </div>
          <div className="key-check-metrics">
            <span>本月已用：{checkResult.compressionCount ?? "-"}</span>
            <span>剩余：{checkResult.estimatedFreeRemaining ?? "-"}</span>
          </div>
        </div>
      ) : null}

      <div className="key-card-footer">
        <button
          className="ghost-button"
          type="button"
          onClick={() => void onCheckApiKey(item.id, item.key)}
          disabled={saving || checkingKeyId === item.id}
        >
          {checkingKeyId === item.id ? "检测中..." : "检测"}
        </button>
        <button
          className="danger-button"
          type="button"
          onClick={() => void onRemoveApiKey(item.id)}
        >
          删除
        </button>
      </div>
    </article>
  );
}
