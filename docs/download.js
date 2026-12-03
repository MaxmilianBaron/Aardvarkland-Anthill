function anthillPlatform(platform, userAgent, touchPoints) {
    const value = (platform || "").toLowerCase();
    const agent = (userAgent || "").toLowerCase();
    if (/android|iphone|ipad|ipod|windows phone|cros/.test(agent) ||
        /android|ios|chrome os/.test(value) || (value.startsWith("mac") && touchPoints > 1)) return "";
    if (value.startsWith("win") || agent.includes("windows nt")) return "windows";
    if (value.startsWith("mac") || agent.includes("macintosh")) return "mac";
    if (value.startsWith("linux") || agent.includes("linux")) return "linux";
    return "";
}

if (typeof document !== "undefined") {
    const system = anthillPlatform(navigator.userAgentData?.platform || navigator.platform, navigator.userAgent, navigator.maxTouchPoints);
    const link = system && document.querySelector("#" + system);
    if (link) {
        const title = document.querySelector("#recommended");
        title.textContent = "Download for " + link.dataset.name;
        title.href = link.href;
        title.hidden = false;
    }
}
if (typeof module !== "undefined") module.exports = anthillPlatform;
