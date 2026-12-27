export type HttpMethod =
  | "GET"
  | "POST"
  | "PUT"
  | "DELETE"
  | "HEAD"
  | "OPTIONS"
  | "PATCH";

/** Methods the UI offers a body field for; any other method is sent without one. */
export const BODY_METHODS: HttpMethod[] = ["POST", "PUT", "PATCH"];

export interface FuzzConfig {
  url: string;
  method: HttpMethod;
  headers: Record<string, string>;
  body: string | null;
  concurrency: number;
  timeout_ms: number;
  follow_redirects: boolean;
  delay_ms: number;
  /** Requests per minute for the whole run. 0 = no limit. */
  rate_per_minute: number;
}

export interface FilterConfig {
  exclude_status: number[];
  include_status: number[];
  exclude_size: number[];
  exclude_words: number[];
  exclude_lines: number[];
  /** Hide results that carry an error (timeout, refused connection, ...). */
  hide_errors: boolean;
  /** Probe random paths first and hide responses that look like theirs. */
  auto_calibrate: boolean;
}

export interface FuzzResult {
  word: string;
  url: string;
  status: number;
  size: number;
  words: number;
  lines: number;
  duration_ms: number;
  /** The Location header, where a redirect points. */
  location: string | null;
  error: string | null;
}

export interface FuzzProgress {
  done: number;
  total: number;
  matches: number;
  rps: number;
  /** Responses with status 429 (Too Many Requests), counted before filtering. */
  rate_limited: number;
  /** What auto-calibration hides, or why it couldn't; null when it's off. */
  calibration: string | null;
  /** Results hidden by auto-calibration. */
  calibration_hidden: number;
}

/** One started scan, as kept in the scan history. */
export interface ScanRecord {
  url: string;
  /** Milliseconds since the Unix epoch. */
  started_at: number;
}

// Matches the Rust enum's #[serde(tag = "kind", content = "value")] shape.
export type WordlistSource =
  | { kind: "Bundled"; value: string }
  | { kind: "File"; value: string }
  | { kind: "Inline"; value: string[] };
