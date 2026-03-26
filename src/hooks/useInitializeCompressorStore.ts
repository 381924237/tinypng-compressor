import { useEffect } from "react";

import { useCompressorStore } from "../stores/compressorStore";

export function useInitializeCompressorStore() {
  const loadSettings = useCompressorStore((state) => state.loadSettings);

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);
}
