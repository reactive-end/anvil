---
okf_version: "0.3"
---

# Subdirectories

* [api](api/index.md) - API scenarios: HTTP calls to the running backend followed by database checks through Google MCP Toolbox, judged against expectations and recorded per run.
* [flows](flows/index.md) - Repeatable browser flows: scripted steps with network, text, and visual expectations, run through Playwright and compared with stored screenshot baselines.
* [mobile](mobile/index.md) - Android QA scans: a fast linear scan of `uiautomator` XML, an `adb logcat` scan for crashes and ANRs, and Roborazzi screenshot-diff detection.
* [onboarding](onboarding/index.md) - QA onboarding: detects the project's UI platform, probes the local QA tools, and stores the chosen driver.
* [scripts](scripts/index.md) - Browser-side JavaScript embedded in the binary: `dom_audit.js` audits a rendered page and `flow_runner.js` runs one flow with Playwright.
* [web](web/index.md) - Web QA: evaluates `dom_audit.js` results and console errors into a compressed report, and builds the Playwright or CDP commands that capture them.
