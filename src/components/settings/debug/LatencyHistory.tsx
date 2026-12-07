import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type LatencyReport } from "@/bindings";

export function LatencyHistory() {
  const { t } = useTranslation();
  const [reports, setReports] = useState<LatencyReport[]>([]);
  const [error, setError] = useState(false);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let request = 0;
    const refresh = async () => {
      const currentRequest = ++request;
      try {
        const history = await commands.getLatencyHistory(50);
        if (!disposed && currentRequest === request) {
          setReports(history);
          setError(false);
        }
      } catch {
        if (!disposed && currentRequest === request) setError(true);
      }
    };
    void events.latencyReport
      .listen(() => void refresh())
      .then(
        (stop) => {
          if (disposed) stop();
          else {
            unlisten = stop;
            void refresh();
          }
        },
        () => {
          if (!disposed) setError(true);
        },
      );
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const duration = (value: number | null) =>
    value === null ? t("settings.debug.latency.missing") : value.toFixed(1);
  const fields = [
    "session",
    "audio",
    "partial",
    "tail",
    "inject",
    "total",
    "count",
    "stream",
    "fallback",
  ];

  return (
    <div className="p-4 space-y-2">
      <h3 className="text-sm font-medium">
        {t("settings.debug.latency.title")}
      </h3>
      <p className="text-xs text-ink-3">
        {t("settings.debug.latency.description")}
      </p>
      {error && (
        <p className="text-sm text-error">
          {t("settings.debug.latency.failed")}
        </p>
      )}
      {reports.length === 0 ? (
        <p className="text-sm text-ink-3">
          {t("settings.debug.latency.empty")}
        </p>
      ) : (
        <div className="overflow-auto max-h-80">
          <table className="text-xs w-full text-left whitespace-nowrap">
            <thead>
              <tr>
                {fields.map((field) => (
                  <th key={field} className="p-2">
                    {t(`settings.debug.latency.${field}`)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {reports.map((report) => (
                <tr key={report.session_id}>
                  <td className="p-2">{report.session_id}</td>
                  <td className="p-2">{duration(report.audio_ms)}</td>
                  <td className="p-2">{duration(report.first_partial_ms)}</td>
                  <td className="p-2">{duration(report.tail_ms)}</td>
                  <td className="p-2">{duration(report.inject_ms)}</td>
                  <td className="p-2">
                    {duration(report.total_after_release_ms)}
                  </td>
                  <td className="p-2">{report.partial_count}</td>
                  <td className="p-2">
                    {t(
                      `settings.debug.latency.${report.stream_mode ? "yes" : "no"}`,
                    )}
                  </td>
                  <td className="p-2">
                    {t(
                      `settings.debug.latency.${report.fallback_used ? "yes" : "no"}`,
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
