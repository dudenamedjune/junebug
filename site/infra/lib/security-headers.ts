export const HSTS_MAX_AGE_SECONDS = 63_072_000;

export const PERMISSIONS_POLICY = [
  "accelerometer=()",
  "camera=()",
  "geolocation=()",
  "gyroscope=()",
  "magnetometer=()",
  "microphone=()",
  "payment=()",
  "usb=()",
  "clipboard-write=(self)",
].join(", ");

export type HeaderMap = Readonly<Record<string, string>>;

export const securityHeaders = (csp: string): HeaderMap => ({
  "content-security-policy": csp,
  "strict-transport-security": `max-age=${HSTS_MAX_AGE_SECONDS}; includeSubDomains; preload`,
  "x-content-type-options": "nosniff",
  "x-frame-options": "DENY",
  "referrer-policy": "strict-origin-when-cross-origin",
  "permissions-policy": PERMISSIONS_POLICY,
  "cross-origin-opener-policy": "same-origin",
  "cross-origin-resource-policy": "same-origin",
});

const setHeaderStatement = ([name, value]: readonly [string, string]): string =>
  `  headers[${JSON.stringify(name)}] = { value: ${JSON.stringify(value)} };`;

// CloudFront Functions JS 2.0 source. The Free plan has no custom response headers policy, so a function sets them.
export const viewerResponseFunctionCode = (headers: HeaderMap): string =>
  [
    "function handler(event) {",
    "  var response = event.response;",
    "  var headers = response.headers;",
    ...Object.entries(headers).map(setHeaderStatement),
    "  return response;",
    "}",
  ].join("\n");
