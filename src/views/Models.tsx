import { useEffect, useState } from "react";
import { api, on, type ModelInfo, type Progress, type Settings } from "../api";
import { formatSize } from "../ui";

interface Props {
  settings: Settings;
  models: ModelInfo[];
  update: (patch: Partial<Settings>) => void;
  reload: () => void;
}

export default function Models({ settings, models, update, reload }: Props) {
  const [progress, setProgress] = useState<Record<string, Progress>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});

  useEffect(() => {
    const a = on<Progress>("download-progress", (p) => setProgress((s) => ({ ...s, [p.id]: p })));
    const b = on<{ id: string; error: string | null }>("download-done", ({ id, error }) => {
      setProgress((s) => {
        const { [id]: _, ...rest } = s;
        return rest;
      });
      if (error && error !== "cancelled") setErrors((s) => ({ ...s, [id]: error }));
      reload();
    });
    return () => {
      a.then((f) => f());
      b.then((f) => f());
    };
  }, []);

  const start = (id: string) => {
    setErrors((s) => ({ ...s, [id]: "" }));
    setProgress((s) => ({ ...s, [id]: { id, downloaded: 0, total: null } }));
    api.downloadModel(id);
  };

  return (
    <section>
      <h1>Models</h1>
      <p className="lede">The model runs on this computer. Your text is not sent anywhere.</p>

      <ul className="models">
        {models.map((mdl) => {
          const p = progress[mdl.id];
          const inUse = mdl.downloaded && settings.modelId === mdl.id;
          const pct = p && p.total ? Math.round((p.downloaded / p.total) * 100) : 0;
          return (
            <li key={mdl.id} className={inUse ? "model on" : "model"}>
              <div className="who">
                <strong>
                  {mdl.name}
                  {mdl.recommended && <em>Recommended</em>}
                </strong>
                <span>{mdl.custom ? "Added by hand to the models folder" : mdl.note}</span>
                {errors[mdl.id] && <span className="bad">Download failed: {errors[mdl.id]}</span>}
              </div>
              <span className="size">{formatSize(mdl.size)}</span>
              <div className="act">
                {p ? (
                  <>
                    <div className="bar" role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
                      <i style={{ width: pct + "%" }} />
                    </div>
                    <span className="pct">{pct}%</span>
                    <button className="btn quiet" onClick={() => api.cancelDownload(mdl.id)}>
                      Stop
                    </button>
                  </>
                ) : !mdl.downloaded ? (
                  <button className="btn" onClick={() => start(mdl.id)}>
                    Download
                  </button>
                ) : inUse ? (
                  <span className="using">In use</span>
                ) : (
                  <>
                    <button className="btn quiet" onClick={() => api.deleteModel(mdl.id).then(reload)}>
                      Delete
                    </button>
                    <button className="btn" onClick={() => update({ modelId: mdl.id })}>
                      Use
                    </button>
                  </>
                )}
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
