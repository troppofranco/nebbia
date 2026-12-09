/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Branding defaults. Same keys as Firefox's unofficial branding
// (browser/branding/unofficial/pref/firefox-branding.js); only the URLs
// change. Mozilla's updater is replaced in Phase 7.

// No welcome or "what's new" pages.
pref("startup.homepage_override_url", "");
pref("startup.homepage_welcome_url", "");
pref("startup.homepage_welcome_url.additional", "");

pref("app.update.interval", 86400); // 24 hours
pref("app.update.promptWaitTime", 86400);
pref("app.update.url.manual", "https://github.com/troppofranco/nebbia/releases");
pref("app.update.url.details", "https://github.com/troppofranco/nebbia/releases");
pref("app.update.checkInstallTime.days", 2);
pref("app.update.badgeWaitTime", 0);

// Number of usages of the web console before the self-XSS warning goes away.
pref("devtools.selfxss.count", 5);
