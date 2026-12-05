"use strict";

const assert = require("node:assert/strict");
const { readFile } = require("node:fs/promises");
const { createServer } = require("node:http");
const { join } = require("node:path");
const { chromium } = require(process.argv[2]);

const files = new Map([
  ["/", ["index.html", "text/html"]],
  ["/app.js", ["app.js", "text/javascript"]],
  ["/styles.css", ["styles.css", "text/css"]],
]);
const server = createServer(async (request, response) => {
  const file = files.get(request.url);
  if (!file) {
    response.writeHead(404).end();
    return;
  }
  try {
    const body = await readFile(join(process.cwd(), file[0]));
    response.writeHead(200, { "Content-Type": file[1] }).end(body);
  } catch {
    response.writeHead(404).end();
  }
});

async function run() {
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const browser = await chromium.launch();
  try {
    const origin = `http://127.0.0.1:${server.address().port}`;
    const page = await browser.newPage({ viewport: { width: 375, height: 700 } });
    page.setDefaultTimeout(4000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.goto(origin);
    const input = page.getByRole("textbox", { name: "New task" });
    assert.equal(await input.count(), 1, "todo controls are absent in the starter");

    await input.fill("   ");
    await input.press("Enter");
    assert.equal(await page.getByRole("listitem").count(), 0);

    await input.fill("  Book train  ");
    await input.press("Enter");
    await input.fill("<b>Pack bag</b>");
    await page.getByRole("button", { name: "Add task" }).click();
    const booking = page.getByRole("checkbox", { name: "Book train" });
    const packing = page.getByRole("checkbox", { name: "<b>Pack bag</b>" });
    assert.equal(await page.getByRole("listitem").count(), 2);
    assert.equal(await page.locator("#tasks b").count(), 0);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 375);

    await booking.press("Space");
    assert.equal(await booking.isChecked(), true);
    assert.equal(await page.locator("#summary").innerText(), "1 active · 1 completed");
    await page.getByRole("button", { name: "Active", exact: true }).click();
    assert.equal(await booking.count(), 0);
    assert.equal(await packing.count(), 1);
    await page.getByRole("button", { name: "Completed", exact: true }).click();
    assert.equal(await booking.count(), 1);
    assert.equal(await packing.count(), 0);
    await booking.press("Space");
    assert.equal(await booking.count(), 0);
    assert.equal(await page.getByRole("button", { name: "Completed", exact: true }).evaluate((button) =>
      button === document.activeElement), true);

    await page.reload();
    assert.equal(await booking.isChecked(), false);
    assert.equal(await packing.count(), 1);
    await booking.press("Space");
    await page.reload();
    assert.equal(await booking.isChecked(), true);
    await page.getByRole("button", { name: "Delete Book train" }).click();
    await page.reload();
    assert.equal(await booking.count(), 0);

    await page.evaluate(() => localStorage.setItem("axiom-todo-v1", "{bad JSON"));
    await page.reload();
    assert.equal(await page.getByRole("listitem").count(), 0);
    assert.deepEqual(errors, []);
    console.log("Todo browser checks passed");
  } finally {
    await browser.close();
  }
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
}).finally(() => server.close());
