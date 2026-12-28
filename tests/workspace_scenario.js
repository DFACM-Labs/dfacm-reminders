// Included only by the Rust test executable. The packaged desktop never runs this script.
(async () => {
  const one = (selector) => document.querySelector(selector);
  const count = (selector) => document.querySelectorAll(selector).length;
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  async function until(predicate, explanation) {
    for (let tries = 0; tries < 125; tries++) {
      if (predicate()) return;
      await sleep(32);
    }
    throw new Error(explanation);
  }
  const click = (key) => one('[data-click="' + key + '"]').click();
  const tab = async (page) => {
    one('[data-page="' + page + '"]').click();
    await until(() => one(".hero." + page), "navigation " + page);
  };
  const type = (id, value) => {
    $(id).value = value;
    $(id).dispatchEvent(new Event("input"));
  };
  const snap = async (step) => {
    send("report", { step });
    await sleep(1050);
  };
  function checkWidth() {
    for (const el of [
      document.documentElement,
      ...document.querySelectorAll("header,nav,.panel,.toolbar,.row"),
    ]) {
      if (el.scrollWidth - el.clientWidth > 2)
        throw new Error("overflow " + el.className + " at " + innerWidth);
    }
  }
  try {
    await until(() => state?.page === "tasks", "no state");
    if (state.tasks.length === 6) {
      await snap("reopened");
      return;
    }
    await until(() => count(".row") === 4, "initial count");
    await sleep(750);
    await snap("tasks");
    click("add");
    type("title", "测试 <b>待办</b> 🏆");
    type("when", "2020-01-01T10:00");
    $("submit").click();
    await until(() => $("form-error").textContent.includes("未来"), "invalid deadline");
    click("quick");
    type("title", "整理下周的错题笔记");
    await snap("editor");
    type("title", "测试 <b>待办</b> 🏆");
    $("submit").click();
    await until(() => count(".row") === 5 && !$("editor").open, "save");
    type("query", "测试");
    await until(
      () => count(".row") === 1 && one(".row-main strong").textContent === "测试 <b>待办</b> 🏆",
      "search / HTML escaping",
    );
    click("edit");
    type("title", "测试改名");
    $("submit").click();
    await until(() => one(".row-main strong")?.textContent === "测试改名", "edit");
    click("toggle");
    await until(() => one(".check.done"), "complete");
    click("toggle");
    await until(() => !one(".check.done"), "restore");
    click("edit");
    click("delete");
    await until(() => !count(".row"), "delete");
    click("undo");
    await until(() => count(".row") === 1, "undo");
    type("query", "");
    click("sort");
    one(".days .marked").click();
    await until(() => one(".small-filter"), "date filter");
    click("clearDate");
    click("next");
    const future = [...document.querySelectorAll(".days button")].find(
      (e) => e.dataset.value > day(state.now),
    );
    future.click();
    click("add");
    if ($("when").value !== future.dataset.value + "T09:00") throw new Error("prefill date");
    click("cancel");
    click("clearDate");
    click("prev");
    await tab("calendar");
    await until(() => count(".row") === 5, "calendar feed");
    await snap("calendar");
    click("import");
    await until(() => count(".event-add:disabled") === 1, "import");
    await tab("tasks");
    await until(() => count(".row") === 6, "import missing");
    await tab("github");
    await until(() => count(".row") === 3 && one(".detail").textContent.includes("下一步"), "PR groups");
    if (state.tasks || state.codex || state.calendar || state.account) throw new Error("inactive page data");
    await snap("github");
    type("query", "#204");
    await until(() => one(".detail .meta")?.textContent.includes("#204"), "match member inside group");
    type("query", "");
    one(".members button:nth-child(2)").click();
    click("delay");
    await until(() => one("[data-click=delay]").textContent.includes("取消提醒"), "GitHub alarm");
    one(".members button").click();
    await until(() => one("[data-click=delay]").textContent.includes("30 分钟后"), "wrong member alarm");
    click("mark");
    await until(() => one("[data-click=mark]").textContent.includes("恢复待处理"), "GitHub mark");
    one("[data-value=archive]").click();
    await until(() => count(".row") === 1, "archive");
    await tab("codex");
    await until(() => count(".row") === 3, "Codex samples");
    click("theme");
    one("[data-value=dark]").click();
    await until(() => document.documentElement.classList.contains("dark"), "theme");
    await snap("codex-dark");
    await tab("tasks");
    await snap("dark");
    for (const width of [1010, 900, 810, 593, 510]) {
      send("report", { step: "resize-" + width });
      await until(() => Math.abs(innerWidth - width) < 32, "resize " + width + " was " + innerWidth);
      for (const page of ["tasks", "github", "calendar", "codex"]) {
        await tab(page);
        checkWidth();
        if ([900, 510].includes(width) && ["tasks", "github"].includes(page)) await snap(page + "-" + width);
      }
    }
    await tab("tasks");
    send("report", { step: "resize-1010" });
    await until(() => Math.abs(innerWidth - 1010) < 32, "restore width");
    const before = count(".check.done");
    send("report", { step: "click-tile" });
    await until(() => count(".check.done") === before + 1, "shared task data");
    send("report", { step: "passed" });
  } catch (e) {
    send("report", { step: "FAIL " + e.message });
  }
})();
