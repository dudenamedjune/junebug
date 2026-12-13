import type { LambdaFunctionURLEvent } from "aws-lambda";
import { viewerIp } from "../server/request";
import { normalizeQuery } from "../server/query";

export const RESPONSE_HEADERS: Readonly<Record<string, string>> = {
  "content-type": "application/x-ndjson; charset=utf-8",
  "cache-control": "no-store",
  "x-content-type-options": "nosniff",
};

export type HttpStatus = 200 | 400 | 403 | 404 | 405 | 500;

export type Route =
  | { readonly kind: "stream"; readonly query: string; readonly viewerIp: string | null }
  | { readonly kind: "reject"; readonly status: 400 | 403 | 404 | 405 };

export type Sink = {
  readonly open: (status: HttpStatus) => void;
  readonly write: (line: string) => void;
  readonly end: () => void;
  readonly closed: AbortSignal;
};

const STREAM_PATH = "/api/docs/stream";

const GATE: Readonly<Record<string, 404 | 405 | "ok">> = {
  "false:false": 404,
  "false:true": 404,
  "true:false": 405,
  "true:true": "ok",
};

export const responseMetadata = (status: HttpStatus): { readonly statusCode: HttpStatus; readonly headers: typeof RESPONSE_HEADERS } => ({
  statusCode: status,
  headers: RESPONSE_HEADERS,
});

const header = (event: LambdaFunctionURLEvent, name: string): string | undefined => {
  const found = Object.entries(event.headers ?? {}).find(([key]) => key.toLowerCase() === name);
  return found?.[1];
};

const ALLOWED_FETCH_SITE = "same-origin";

const queryRoute = (event: LambdaFunctionURLEvent, maxQueryChars: number): Route => {
  const result = normalizeQuery(event.queryStringParameters?.q ?? "", maxQueryChars);
  const ip = viewerIp(header(event, "cloudfront-viewer-address"));
  return result.ok ? { kind: "stream", query: result.query, viewerIp: ip } : { kind: "reject", status: 400 };
};

const fetchSiteDecision = (event: LambdaFunctionURLEvent): "allow" | "deny" => {
  const site = header(event, "sec-fetch-site")?.toLowerCase();
  return site === undefined || site === ALLOWED_FETCH_SITE ? "allow" : "deny";
};

export const route = (event: LambdaFunctionURLEvent, maxQueryChars: number): Route => {
  const pathOk = event.rawPath === STREAM_PATH;
  const readable = event.requestContext.http.method === "GET" || event.requestContext.http.method === "HEAD";
  const gated = GATE[`${pathOk}:${readable}`] ?? 404;
  const status = fetchSiteDecision(event) === "deny" ? 403 : gated;
  return status === "ok" ? queryRoute(event, maxQueryChars) : { kind: "reject", status };
};
