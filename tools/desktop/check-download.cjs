const assert = require("node:assert/strict");
const platform = require("../../docs/download.js");
for (const [os, userAgent, touches, expected] of [
    ["Win32", "Windows NT 6.1", 0, "windows"],
    ["Windows", "Windows NT 10.0; ARM64", 0, "windows"],
    ["MacIntel", "Macintosh", 0, "mac"], ["macOS", "Macintosh", 0, "mac"],
    ["Linux aarch64", "Linux", 0, "linux"], ["", "X11; Linux x86_64", 0, "linux"],
    ["MacIntel", "Macintosh", 5, ""], ["Linux armv8l", "Linux; Android", 0, ""],
    ["Linux x86_64", "X11; CrOS", 0, ""], ["", "", 0, ""],
]) assert.equal(platform(os, userAgent, touches), expected);
