#!/usr/bin/env node
// Tiny Chrome DevTools helper used during development to render the web build
// at exact phone/desktop viewports.  Usage:
//   node scripts/screenshot.mjs <url> <width> <height> <out.png> [waitMs]
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
import { writeFileSync } from "node:fs";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [url, widthArg, heightArg, out, waitArg, dprArg, mobileArg] =
  process.argv.slice(2);
if (!out) {
  console.error("usage: screenshot.mjs <url> <width> <height> <out.png> [waitMs]");
  process.exit(1);
}
const width = Number(widthArg || 390);
const height = Number(heightArg || 844);
const waitMs = Number(waitArg || 6000);
const dpr = Number(dprArg || 2);
const mobile = mobileArg !== "false";
const chrome =
  process.env.CHROME ||
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const port = 9300 + Math.floor(Math.random() * 400);
const profile = mkdtempSync(join(tmpdir(), "jabr-cdp-"));
const child = spawn(
  chrome,
  [
    "--headless=new",
    "--no-first-run",
    "--no-default-browser-check",
    "--enable-unsafe-swiftshader",
    "--hide-scrollbars",
    `--user-data-dir=${profile}`,
    `--remote-debugging-port=${port}`,
    "about:blank",
  ],
  { stdio: "ignore" },
);

try {
  let target;
  for (let i = 0; i < 50; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json`);
      const list = await res.json();
      target = list.find((t) => t.type === "page");
      if (target) break;
    } catch {}
    await delay(150);
  }
  if (!target) throw new Error("Chrome did not start");

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });
  let id = 0;
  const pending = new Map();
  const logs = [];
  ws.onmessage = (event) => {
    const msg = JSON.parse(event.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      msg.error ? reject(new Error(JSON.stringify(msg.error))) : resolve(msg.result);
    } else if (msg.method === "Runtime.consoleAPICalled") {
      logs.push(msg.params.args.map((a) => a.value ?? a.description).join(" "));
    } else if (msg.method === "Runtime.exceptionThrown") {
      logs.push("EXCEPTION: " + JSON.stringify(msg.params.exceptionDetails.text));
    }
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const mid = ++id;
      pending.set(mid, { resolve, reject });
      ws.send(JSON.stringify({ id: mid, method, params }));
    });

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: dpr,
    mobile,
  });
  if (mobile) {
    await send("Emulation.setTouchEmulationEnabled", { enabled: true });
  }
  await send("Page.navigate", { url });
  await delay(Math.min(waitMs, 4000));
  if (process.env.CLICK) {
    for (const pair of process.env.CLICK.split(";")) {
      const [x, y] = pair.split(",").map(Number);
      for (const type of ["mousePressed", "mouseReleased"]) {
        await send("Input.dispatchMouseEvent", {
          type,
          x,
          y,
          button: "left",
          clickCount: 1,
        });
      }
      await delay(1200);
    }
  }
  if (process.env.SCROLL) {
    for (const step of process.env.SCROLL.split(";")) {
      await send("Input.dispatchMouseEvent", {
        type: "mouseWheel",
        x: width / 2,
        y: height / 2,
        deltaX: 0,
        deltaY: Number(step),
      });
      await delay(600);
    }
  }
  await delay(Math.max(0, waitMs - Math.min(waitMs, 4000)));
  if (process.env.EVAL) {
    const result = await send("Runtime.evaluate", {
      expression: process.env.EVAL,
      returnByValue: true,
      awaitPromise: true,
    });
    console.log("EVAL:", JSON.stringify(result.result.value));
  }
  const shot = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(out, Buffer.from(shot.data, "base64"));
  if (logs.length) console.log(logs.join("\n"));
  console.log(`saved ${out} (${width}x${height})`);
  ws.close();
} finally {
  child.kill("SIGKILL");
}
