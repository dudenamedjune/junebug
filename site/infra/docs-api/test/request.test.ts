import { describe, expect, it } from "vitest";
import { rateKey, viewerIp } from "../src/server/request";

describe("viewerIp", () => {
  it("splits the port off an IPv4 CloudFront-Viewer-Address", () => {
    expect(viewerIp("203.0.113.9:443")).toBe("203.0.113.9");
  });

  it("splits the port off an IPv6 CloudFront-Viewer-Address", () => {
    expect(viewerIp("2001:db8:aaaa:bbbb::7:443")).toBe("2001:db8:aaaa:bbbb::7");
  });

  it.each([undefined, "", "unknown", "999", "203.0.113.9", "1.2.3.4, 203.0.113.9:443"])("returns null for %j", (header) => {
    expect(viewerIp(header)).toBeNull();
  });

  it("does not read X-Forwarded-For", () => {
    expect(viewerIp("198.51.100.1, 203.0.113.9")).toBeNull();
  });
});

describe("rateKey", () => {
  it("keeps IPv4 as is and groups IPv6 by /64", () => {
    expect(rateKey("203.0.113.9")).toBe("203.0.113.9");
    expect(rateKey("2001:db8:aaaa:bbbb::1")).toBe("2001:db8:aaaa:bbbb::/64");
    expect(rateKey("2001:db8:aaaa:bbbb:1:2:3:4")).toBe(rateKey("2001:db8:aaaa:bbbb::9"));
  });

  it("buckets compressed, expanded and zero-padded forms of one /64 together", () => {
    const forms = ["2001:db8::1", "2001:0db8:0:0:0:0:0:2", "2001:DB8:0:0:ffff::9", "2001:db8:0:0:1:2:3:4"];
    expect(new Set(forms.map(rateKey))).toEqual(new Set(["2001:db8:0:0::/64"]));
  });

  it("separates different /64 prefixes and handles the loopback shorthand", () => {
    expect(rateKey("2001:db8:0:1::1")).not.toBe(rateKey("2001:db8:0:2::1"));
    expect(rateKey("::1")).toBe("0:0:0:0::/64");
  });

  it("keeps a malformed address as its own bucket", () => {
    expect(rateKey("1::2::3")).toBe("1::2::3");
  });
});
