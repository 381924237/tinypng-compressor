import { FileListPanel } from "./components/sections/FileListPanel";
import { HeroSection } from "./components/sections/HeroSection";
import { SettingsPanel } from "./components/sections/SettingsPanel";
import { useInitializeCompressorStore } from "./hooks/useInitializeCompressorStore";
import { useCompressorStore } from "./stores/compressorStore";

function App() {
  useInitializeCompressorStore();
  const error = useCompressorStore((state) => state.error);

  return (
    <main className="app-shell">
      <header className="app-top">
        <HeroSection />
        {error ? <div className="alert alert-error">{error}</div> : null}
      </header>

      <div className="main-layout">
        <SettingsPanel />
        <FileListPanel />
      </div>
    </main>
  );
}

export default App;
