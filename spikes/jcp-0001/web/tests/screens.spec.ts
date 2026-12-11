import { expect, test } from "@playwright/test";

test("form rejects an empty submit and accepts a valid one", async ({ page }) => {
  await page.goto("/#join");
  await page.getByRole("button", { name: "join" }).click();
  await expect(page.getByRole("alert").filter({ hasText: "name is required" })).toBeVisible();
  await expect(page.getByText("email needs an @ and a dot")).toBeVisible();
  await page.getByRole("checkbox", { name: "write to me" }).check();
  await page.getByRole("textbox", { name: "name" }).fill("ada");
  await page.getByRole("textbox", { name: "email" }).fill("ada@shelf.test");
  await expect(page.getByRole("heading", { name: "you are on the list" })).toBeVisible();
  await expect(page.getByText("ada", { exact: true })).toBeVisible();
  await expect(page.getByText("we will write to you")).toBeVisible();
});

test("search filters the list and selects a row", async ({ page }) => {
  await page.goto("/#search");
  await expect(page.getByText("4 books")).toBeVisible();
  await expect(page.getByRole("button", { name: "a lamp in the stacks" })).toBeVisible();
  await page.getByRole("textbox", { name: "query" }).fill("river");
  await expect(page.getByRole("button", { name: "the river" })).toBeVisible();
  await expect(page.getByRole("button", { name: "a lamp in the stacks" })).toHaveCount(0);
  await expect(page.getByText("1 book")).toBeVisible();
  await page.getByRole("textbox", { name: "query" }).fill("zzzz");
  await expect(page.getByText("no books match")).toBeVisible();
  await page.getByRole("textbox", { name: "query" }).fill("lamp");
  await page.getByRole("button", { name: "a lamp in the stacks" }).click();
  await expect(page.getByText("selected: a lamp in the stacks")).toBeVisible();
});

test("detail shows loading, then the book", async ({ page }) => {
  await page.goto("/?delay=300#detail");
  await expect(page.getByRole("progressbar")).toBeVisible();
  await expect(page.getByRole("heading", { name: "the river" })).toBeVisible();
  await expect(page.getByRole("img", { name: "the river" })).toBeVisible();
  await expect(page.getByText("a short book about a long river")).toBeVisible();
  await expect(page.getByRole("link", { name: "back to the shelf" })).toBeVisible();
});

test("detail failure retries into the loaded book", async ({ page }) => {
  await page.goto("/?fail=1#detail");
  await expect(page.getByRole("alert")).toHaveText("not found");
  await page.getByRole("button", { name: "retry" }).click();
  await expect(page.getByRole("heading", { name: "the river" })).toBeVisible();
});

test("a forced crash maps to the title line in detail.jb", async ({ page }) => {
  await page.goto("/?crash=1#detail");
  await expect(page.getByRole("alert")).toHaveText("screens/detail.jb:63");
});
