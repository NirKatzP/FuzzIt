import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ScanRecord } from "../types";

const DATE_FORMAT = new Intl.DateTimeFormat("he-IL", { dateStyle: "short", timeStyle: "medium" });

export function HistoryPanel({ active }: { active: boolean }) {
  const [records, setRecords] = useState<ScanRecord[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Reloaded each time the tab opens, so scans started since show up.
  useEffect(() => {
    if (!active) return;
    invoke<ScanRecord[]>("list_scan_history")
      .then((r) => {
        setRecords(r);
        setError(null);
      })
      .catch((err) => setError(String(err)));
  }, [active]);

  return (
    <div className="results-table-wrap">
      {error ? (
        <div className="empty-state" role="alert">
          לא ניתן לטעון את ההיסטוריה: {error}
        </div>
      ) : records === null ? null : records.length === 0 ? (
        <div className="empty-state">עוד לא הורצו סריקות.</div>
      ) : (
        <table className="results-table">
          <colgroup>
            <col style={{ width: 190 }} />
            <col />
          </colgroup>
          <thead>
            <tr>
              <th>תאריך ושעה</th>
              {/* rtl so the parentheses around the count sit right in Hebrew. */}
              <th dir="rtl">
                כתובת ({records.length.toLocaleString()} סריקות)
              </th>
            </tr>
          </thead>
          <tbody>
            {records.map((r, i) => (
              <tr key={i}>
                <td className="mono">{DATE_FORMAT.format(new Date(r.started_at))}</td>
                <td className="mono" title={r.url}>
                  {r.url}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
