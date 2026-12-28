// Only embedded in the test executable. No real account, Codex history or requests.
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const one = (s) => document.querySelector(s);
  const failures = [];
  bridge.addEventListener("message", ({ data }) => { if (data.type === "feedback" && !data.ok) failures.push(data.text); });
  async function until(check, why) { for (let n=0; n<150; n++) { if (check()) return; await sleep(30); } throw new Error(why); }
  const click = (key) => one('[data-click="' + key + '"]').click();
  const check = (ok, why) => { if (!ok) throw new Error(why); };
  const snap = async (step) => { send("report", {step}); await sleep(700); };
  try {
    await until(() => state?.product, "initial product");
    const defaults = {dfacm:["tasks","calendar"],reader:["github"],codex:["codex"]}[state.product];
    const exactPages = () => JSON.stringify(state.pages) === JSON.stringify(defaults);
    const nav = () => [...document.querySelectorAll("nav button")].map((e) => e.dataset.page);
    check(exactPages(), "default feature isolation");
    check(JSON.stringify(nav()) === JSON.stringify(defaults), "default navigation");
    check(state.page === defaults[0], "product home");
    check($("account").hidden === (state.product !== "dfacm"), "account isolation");
    if (state.product !== "dfacm") check(!$("brand").dataset.site && !$("brand").textContent.includes("算法网"), "brand isolation");
    for (const [page,key] of [["tasks","tasks"],["calendar","calendar"],["github","github"],["codex","codex"]]) {
      if (state.page !== page) check(!(key in state), "inactive payload " + key);
    }
    const disabled = state.product === "dfacm" ? "codex" : "tasks";
    send("visit", {page:disabled});
    await until(() => failures.length === 1, "backend must reject disabled navigation");
    check(state.page === defaults[0], "disabled navigation changed page");
    if (state.product !== "dfacm") {
      send("save", {list:state.list, title:"blocked", at:null, original:null});
      await until(() => failures.length === 2, "backend must reject disabled task writes");
    }
    await snap("product-default");
    if (state.product === "reader") {
      click("select"); click("rereview");
      await until(() => $("review-text").textContent.includes("editor.py"), "incremental review");
      check(!$("review-mark").disabled, "checkpoint action");
      await snap("product-review"); click("markReviewed");
      await until(() => $("review-status").textContent.includes("已保存"), "local checkpoint");
      click("closeReview");
    }
    const feature = {dfacm:"github",reader:"codex",codex:"dfacm"}[state.product];
    const extraPage = {dfacm:"tasks",github:"github",codex:"codex"}[feature];
    click("integrations");
    one('[data-click="connect"][data-value="' + feature + '"]').click();
    await until(() => state.integrations[feature], "enable integration");
    click("closeConnections");
    one('[data-page="' + extraPage + '"]').click();
    await until(() => state.page === extraPage, "enter enabled feature");
    await snap("product-integrated");
    click("integrations");
    one('[data-click="connect"][data-value="' + feature + '"]').click();
    await until(() => !state.integrations[feature] && exactPages() && state.page === defaults[0], "disable integration and return home");
    click("closeConnections");
    await snap("product-revoked");
    send("report", {step:"product-resize-510"}); await sleep(1000);
    for (const el of [document.documentElement, ...document.querySelectorAll("header,nav,.panel,.toolbar,.row")]) {
      check(el.scrollWidth-el.clientWidth <= 2, "small window overflow " + el.className);
    }
    await snap("product-narrow");
    send("report", {step:"product-passed"});
  } catch (error) { send("report", {step:"FAIL " + error.message}); }
})();
