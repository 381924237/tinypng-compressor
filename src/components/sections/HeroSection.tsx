import { useShallow } from "zustand/react/shallow";

import { useCompressorStore } from "../../stores/compressorStore";

export function HeroSection() {
  const { loading, compressing, message } = useCompressorStore(
    useShallow((state) => ({
      loading: state.loading,
      compressing: state.compressing,
      message: state.message,
    })),
  );

  return (
    <section className="hero">
      <div>
        <span className="eyebrow">TinyPNG</span>
        <h1>图片压缩工具</h1>
      </div>
      <div className="hero-status">
        <span className="hero-status-label">状态</span>
        <strong>{loading ? "加载中" : compressing ? "压缩中" : "就绪"}</strong>
        <span>{message}</span>
      </div>
    </section>
  );
}
