// Facts the Lambda reads from a Function URL event (payload format 2.0) behind CloudFront.
// CloudFront-Viewer-Address is "ip:port". Only CloudFront can reach the Function URL, so a viewer cannot forge it.
const IPV4 = /^(?:\d{1,3}\.){3}\d{1,3}$/;
const IPV6 = /^[0-9a-fA-F:]+$/;

const addressIp = (viewerAddress: string): string => {
  const cut = viewerAddress.lastIndexOf(":");
  return cut < 0 ? "" : viewerAddress.slice(0, cut);
};

const isIp = (ip: string): boolean => IPV4.test(ip) || (ip.includes(":") && IPV6.test(ip));

export const viewerIp = (viewerAddress: string | undefined): string | null => {
  const ip = addressIp(viewerAddress?.trim() ?? "");
  return isIp(ip) ? ip : null;
};

const groups = (text: string): readonly string[] => (text === "" ? [] : text.split(":"));
const hex = (group: string): string => Number.parseInt(group, 16).toString(16);

// Expands "::" so "2001:db8::1" and "2001:db8:0:0:0:0:0:2" land in the same /64.
const expandIpv6 = (ip: string): readonly string[] => {
  const halves = ip.split("::");
  const [head = "", tail = ""] = halves;
  if (halves.length === 1) {
    return groups(ip);
  }
  if (halves.length > 2) {
    return [];
  }
  const fill = Array.from({ length: 8 - groups(head).length - groups(tail).length }, () => "0");
  return [...groups(head), ...fill, ...groups(tail)];
};

// The rate-limit bucket. IPv6 clients are grouped by /64 so one household cannot hold 2^64 addresses.
export const rateKey = (ip: string): string => {
  if (!ip.includes(":")) {
    return ip;
  }
  const full = expandIpv6(ip);
  return full.length === 8 ? full.slice(0, 4).map(hex).join(":") + "::/64" : ip;
};
