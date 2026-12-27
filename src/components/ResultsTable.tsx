import { useEffect, useMemo, useRef, useState } from "react";
import type { FuzzResult } from "../types";
import { StatusBadge } from "./StatusBadge";

type SortKey = "status" | "word" | "size" | "words" | "lines" | "duration_ms";
type Sort = { key: SortKey; dir: "asc" | "desc" } | null;

const COLUMNS: { label: string; key: SortKey | null }[] = [
  { label: "סטטוס", key: "status" },
  { label: "נתיב", key: "word" },
  { label: "גודל", key: "size" },
  { label: "מילים", key: "words" },
  { label: "שורות", key: "lines" },
  { label: "זמן", key: "duration_ms" },
  { label: "פרטים", key: null },
];

function compare(a: FuzzResult, b: FuzzResult, key: SortKey): number {
  return key === "word" ? a.word.localeCompare(b.word) : a[key] - b[key];
}

// Each click on a header goes ascending, then descending, then back to
// arrival order.
function nextSort(sort: Sort, key: SortKey): Sort {
  if (sort?.key !== key) return { key, dir: "asc" };
  return sort.dir === "asc" ? { key, dir: "desc" } : null;
}

// Must match the row height in globals.css: only the rows on screen are in the
// DOM, and the spacers that stand in for the rest are sized from this.
const ROW_HEIGHT = 32;
const OVERSCAN = 10;
const COLUMN_COUNT = 7;

function Spacer({ height }: { height: number }) {
  if (height <= 0) return null;
  return (
    <tr aria-hidden="true">
      <td className="results-table__spacer" colSpan={COLUMN_COUNT} style={{ height }} />
    </tr>
  );
}

export function ResultsTable({
  results,
  count,
  totalMatches,
}: {
  // Appended to in place by the parent; `count` is what signals a change.
  results: FuzzResult[];
  count: number;
  totalMatches: number;
}) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(0);
  const [sort, setSort] = useState<Sort>(null);

  // Re-sorted as each batch arrives (`count` changes), so new rows land in
  // place. Array.sort is stable, so ties keep arrival order.
  const rows = useMemo(() => {
    if (!sort) return results;
    const sign = sort.dir === "asc" ? 1 : -1;
    return results.slice(0, count).sort((a, b) => sign * compare(a, b, sort.key));
  }, [results, count, sort]);

  useEffect(() => {
    const wrap = wrapRef.current;
    if (!wrap) return;
    const observer = new ResizeObserver(() => setViewportHeight(wrap.clientHeight));
    observer.observe(wrap);
    return () => observer.disconnect();
  }, []);

  const visibleRows = Math.ceil(viewportHeight / ROW_HEIGHT);
  // Clamped because `scrollTop` can be left over from a longer previous run.
  const firstVisible = Math.min(Math.floor(scrollTop / ROW_HEIGHT), Math.max(0, count - visibleRows));
  const start = Math.max(0, firstVisible - OVERSCAN);
  const end = Math.min(count, firstVisible + visibleRows + OVERSCAN);

  return (
    <>
      {totalMatches > count && count > 0 && (
        <div className="results-notice" role="status" dir="rtl">
          מוצגות {count.toLocaleString()} התוצאות הראשונות מתוך {totalMatches.toLocaleString()}. כדאי להוסיף מסננים.
        </div>
      )}
      <div className="results-table-wrap" ref={wrapRef} onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}>
        {count === 0 ? (
          <div className="empty-state">אין עדיין תוצאות — הפעילו סריקה כדי להתחיל.</div>
        ) : (
          <table className="results-table">
            <colgroup>
              <col style={{ width: 80 }} />
              <col />
              <col style={{ width: 90 }} />
              <col style={{ width: 80 }} />
              <col style={{ width: 80 }} />
              <col style={{ width: 80 }} />
              <col />
            </colgroup>
            <thead>
              <tr>
                {COLUMNS.map(({ label, key }) => {
                  if (!key) return <th key={label}>{label}</th>;
                  const active = sort?.key === key ? sort.dir : null;
                  return (
                    <th
                      key={label}
                      aria-sort={active === "asc" ? "ascending" : active === "desc" ? "descending" : "none"}
                    >
                      <button
                        type="button"
                        className="results-table__sort"
                        onClick={() => setSort(nextSort(sort, key))}
                        title="לחיצה ממיינת: עולה, יורד, ואז חזרה לסדר ההגעה"
                      >
                        {label}
                        <span className="results-table__sort-arrow" aria-hidden="true">
                          {active === "asc" ? "▲" : active === "desc" ? "▼" : ""}
                        </span>
                      </button>
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              <Spacer height={start * ROW_HEIGHT} />
              {rows.slice(start, end).map((r, i) => (
                <tr key={start + i}>
                  <td>
                    <StatusBadge status={r.status} />
                  </td>
                  <td className="mono" title={r.word}>
                    {r.word}
                  </td>
                  <td className="mono">{r.size.toLocaleString()}</td>
                  <td className="mono">{r.words.toLocaleString()}</td>
                  <td className="mono">{r.lines.toLocaleString()}</td>
                  <td className="mono">{r.duration_ms}ms</td>
                  <td
                    className={r.location && !r.error ? "mono" : undefined}
                    title={[r.url, r.location && `→ ${r.location}`, r.error].filter(Boolean).join("\n")}
                  >
                    {r.error ? (
                      <span className="result-details__error">{r.error}</span>
                    ) : (
                      r.location && <span className="result-details__location">→ {r.location}</span>
                    )}
                  </td>
                </tr>
              ))}
              <Spacer height={(count - end) * ROW_HEIGHT} />
            </tbody>
          </table>
        )}
      </div>
    </>
  );
}
