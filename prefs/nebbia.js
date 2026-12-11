/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Nebbia default preferences.
//
// `nb-tool apply` installs this file as defaults/preferences/000-nebbia.js.
// libpref reads default preference files in reverse alphabetical order and
// the last value read wins (modules/libpref/Preferences.cpp,
// pref_LoadPrefsInDir), so the name must sort before firefox.js.
//
// These are defaults, not locks: every value can be changed in about:config
// and nothing here runs code. `nb-tool check-prefs` verifies that every name
// still exists in the Firefox source. A pref that is not declared in
// firefox.js, all.js or StaticPrefList.yaml carries a `defined-in:` comment
// naming the file that reads it (and the key, when the file uses a branch).

// --- Data collection -------------------------------------------------------
// Nebbia is not a MOZILLA_OFFICIAL build, so Glean uploads are already
// compiled out (toolkit/library/rust/gkrust-features.mozbuild). These prefs
// also turn collection off and make the settings UI say so.
pref("datareporting.policy.dataSubmissionEnabled", false);
pref("datareporting.healthreport.uploadEnabled", false);
pref("datareporting.usage.uploadEnabled", false);
pref("toolkit.telemetry.archive.enabled", false);
pref("toolkit.telemetry.shutdownPingSender.enabled", false);
pref("toolkit.telemetry.firstShutdownPing.enabled", false);
pref("toolkit.telemetry.newProfilePing.enabled", false);
pref("toolkit.telemetry.bhrPing.enabled", false);
pref("browser.newtabpage.activity-stream.telemetry", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "telemetry"
pref("browser.newtabpage.activity-stream.feeds.telemetry", false); // defined-in: browser/extensions/newtab/lib/Store.sys.mjs "feeds.telemetry"
pref("browser.newtabpage.activity-stream.telemetry.privatePing.enabled", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "telemetry.privatePing.enabled"
// Classifies search result pages for a Glean ping.
pref("browser.search.serpEventTelemetryCategorization.enabled", false);
// A one-off ping with hardware and fingerprinting-related data.
pref("toolkit.telemetry.user_characteristics_ping.opt-out", true);
// Counts of email trackers, for Telemetry.
pref("privacy.trackingprotection.emailtracking.data_collection.enabled", false);
// "Send a crash report" on crashed tabs: the crash reporter is not built.
pref("browser.tabs.crashReporting.sendReport", false);
// toolkit.telemetry.enabled is locked by C++, so it is turned off by
// patches/0109-telemetry-no-extended-recording.patch, not here.

// --- Studies and remote experiments ----------------------------------------
pref("app.normandy.enabled", false);
pref("app.normandy.api_url", "");
pref("app.shield.optoutstudies.enabled", false);
pref("nimbus.rollouts.enabled", false);

// --- Onboarding, recommendations and promotions ----------------------------
// Firefox's onboarding is off. A new profile opens Nebbia's own setup,
// about:setup (patches/0301-setup.patch, docs/onboarding.md), once, through
// the welcome URL, as Firefox's official branding does with about:welcome.
pref("browser.aboutwelcome.enabled", false);
pref("startup.homepage_welcome_url", "about:setup"); // defined-in: browser/branding/official/pref/firefox-branding.js
pref("browser.newtabpage.activity-stream.asrouter.userprefs.cfr.addons", false);
pref("browser.newtabpage.activity-stream.asrouter.userprefs.cfr.features", false);
pref("browser.preferences.moreFromMozilla", false);
pref("browser.vpn_promo.enabled", false);
pref("browser.promo.pin.enabled", false);
pref("browser.promo.relay.enabled", false);
// Any value other than available/offered/enabled hides Firefox Relay
// (toolkit/components/satchel/integrations/FirefoxRelayUtils.sys.mjs).
pref("signon.firefoxRelay.feature", "disabled");
// UITour lets mozilla.org pages drive the browser UI.
pref("browser.uitour.enabled", false);
// No "make Nebbia your default browser" prompt at startup; the checkbox
// stays in the settings.
pref("browser.shell.checkDefaultBrowser", false);
// The "Browser icon" picker offers Firefox logos (retro, pride, the mascot)
// as the app icon: off (branding/assets.txt).
pref("browser.shell.customIcon.enabled", false);
// Personalised extension recommendations in about:addons.
pref("browser.discovery.enabled", false);
pref("extensions.htmlaboutaddons.recommendations.enabled", false);
pref("extensions.getAddons.showPane", false); // defined-in: toolkit/mozapps/extensions/content/aboutaddons-utils.mjs

// --- New tab ----------------------------------------------------------------
pref("browser.newtabpage.activity-stream.showSponsored", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "showSponsored"
pref("browser.newtabpage.activity-stream.showSponsoredTopSites", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "showSponsoredTopSites"
pref("browser.newtabpage.activity-stream.feeds.section.topstories", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "feeds.section.topstories"
pref("browser.newtabpage.activity-stream.showWeather", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "showWeather"
// The new tab page of Firefox 162 ("Nova", browser.newtabpage.activity-stream.nova.enabled)
// reads the weather switch from widgets.weather.enabled, not showWeather
// (WeatherFeed.isEnabled): off, so no "Get your local weather forecast" card
// and no weather request to Mozilla's Merino service.
pref("browser.newtabpage.activity-stream.widgets.weather.enabled", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "widgets.weather.enabled"
// No shortcuts row: neither defaults nor sites picked from the history. It
// can be turned back on from the pencil button on the new tab page.
pref("browser.newtabpage.activity-stream.feeds.topsites", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "feeds.topsites"
pref("browser.topsites.contile.enabled", false);
pref("browser.newtabpage.activity-stream.unifiedAds.tiles.enabled", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "unifiedAds.tiles.enabled"
pref("browser.newtabpage.activity-stream.unifiedAds.spocs.enabled", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "unifiedAds.spocs.enabled"
// Firefox's new tab page, also the home page, for its search box and its
// pencil button (shortcuts, wallpapers), with Nebbia's fog behind it
// (patches/0205-new-tab-page.patch). It runs in its own process; the hidden
// copy Firefox keeps preloaded for the next tab stays off, to save memory.
pref("browser.newtab.preload", false);
// No Widgets switch in the pencil panel: Firefox 162 offers its widgets only
// in its test markets, so elsewhere the switch opened an empty list.
pref("browser.newtabpage.activity-stream.widgets.system.enabled", false); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "widgets.system.enabled"
// No bookmarks toolbar on new tabs (Firefox shows it there, with an
// "Import bookmarks" button): new tabs stay empty, as in Zen. The toolbar is
// one switch away in about:setup and in the toolbar context menu.
pref("browser.toolbars.bookmarks.visibility", "never");

// --- Address bar and search -------------------------------------------------
// The default engine is chosen in Phase 3; suggestions stay off until the
// user turns them on, because every keystroke would go to the engine.
pref("browser.search.suggest.enabled", false);
pref("browser.urlbar.trending.featureGate", false);
// No network lookup of the user's country (toolkit/modules/Region.sys.mjs
// skips the request when the URL is empty).
pref("browser.region.network.url", "");
pref("browser.region.update.enabled", false);

// --- Network ----------------------------------------------------------------
// No connections to sites the user has not asked for.
pref("network.prefetch-next", false);
pref("network.dns.disablePrefetch", true);
pref("browser.urlbar.speculativeConnect.enabled", false);
pref("browser.places.speculativeConnect.enabled", false);
// Captive portal and connectivity checks contact Mozilla at every start.
// Phase 3 adds a switch in the settings.
pref("network.captive-portal-service.enabled", false);
pref("network.connectivity-service.enabled", false);
// DNS stays with the system resolver: no automatic DoH rollout. Choosing a
// DoH provider is left to the user (Phase 3).
pref("doh-rollout.disable-heuristics", true); // defined-in: toolkit/components/doh/DoHController.sys.mjs
// DNS over HTTPS stays off (system DNS) until the user turns it on. The
// providers offered in the settings replace Firefox's US ones: Quad9
// (Switzerland, non-profit), Mullvad (Sweden) and DNS4EU (EU, unfiltered).
// The list pref takes precedence over the Remote Settings one.
pref("doh-rollout.provider-list", "[{\"uri\":\"https://dns.quad9.net/dns-query\",\"UIName\":\"Quad9\",\"id\":\"quad9\"},{\"uri\":\"https://dns.mullvad.net/dns-query\",\"UIName\":\"Mullvad\",\"id\":\"mullvad\"},{\"uri\":\"https://unfiltered.joindns4.eu/dns-query\",\"UIName\":\"DNS4EU\",\"id\":\"dns4eu\"}]"); // defined-in: toolkit/components/doh/DoHConfig.sys.mjs "provider-list"
pref("network.trr.default_provider_uri", "https://dns.quad9.net/dns-query");

// --- Accounts ---------------------------------------------------------------
// Mozilla account and Sync are off by default; Phase 3 adds a switch.
pref("identity.fxaccounts.enabled", false);

// --- AI features ------------------------------------------------------------
// Local translations do not use this engine and keep working
// (toolkit/components/ml/content/EngineProcess.sys.mjs).
pref("browser.ml.enable", false);
pref("browser.ml.chat.enabled", false);
pref("browser.ml.linkPreview.enabled", false);
pref("browser.tabs.groups.smart.enabled", false);

// --- Security and tracking protection --------------------------------------
// Without this, the media plugin check (first run, then periodically) asks
// Google's update service for the current Widevine version, even with DRM off (GMPInstallManager's
// adjustForChromiumUpdateService runs before hidden plugins are skipped).
// When the user enables DRM, the version comes from Mozilla's list instead.
pref("media.gmp-widevinecdm.allow-chromium-update", false);

// No Google services. "Search image with Google Lens" in the context menu:
pref("browser.search.visualSearch.featureGate", false);
// Network geolocation goes to googleapis.com; on Linux GeoClue answers instead
// (geo.provider.use_geoclue).
pref("geo.provider.network.url", "");
// Default new tab shortcuts (YouTube among them): none. TopSitesFeed takes
// them from Remote Settings unless useRemoteSetting is false, and only then
// reads default.sites.
pref("browser.topsites.useRemoteSetting", false);
pref("browser.newtabpage.activity-stream.default.sites", ""); // defined-in: browser/extensions/newtab/lib/ActivityStream.sys.mjs "default.sites"
// Safe Browsing is a Google service: off. uBlock Origin's malware lists
// (addons.json) still block known malicious sites; there is no warning page
// and no download check (docs/privacy.md).
pref("browser.safebrowsing.malware.enabled", false);
pref("browser.safebrowsing.phishing.enabled", false);
pref("browser.safebrowsing.downloads.enabled", false);
pref("browser.safebrowsing.downloads.remote.enabled", false);
pref("dom.security.https_only_mode", true);
// Applied on first run by patches/0102-etp-default-category.patch: Firefox
// otherwise ignores a default value for this pref. Sticky, because libpref
// drops a user value equal to the default (Pref::SetUserValue in
// modules/libpref/Preferences.cpp), and the category code only acts on a
// user value: without it, choosing "strict" would do nothing.
sticky_pref("browser.contentblocking.category", "strict"); // defined-in: browser/components/protections/ContentBlockingPrefs.sys.mjs

// --- Phase 4: anti-fingerprinting ------------------------------------------
// Standard level: Fingerprinting Protection (FPP), turned on in normal and
// private windows by the Strict tracking protection above ("fpp,fppPrivate"
// in browser.contentblocking.features.strict). Strict and Maximum levels
// (Settings > Privacy and security > Fingerprinting protection,
// patches/0107-settings-fingerprinting-levels.patch) set the prefs below.
// The default is Strict, the middle level: Resist Fingerprinting on, no
// letterboxing, WebGL on (docs/fingerprinting.md).
pref("privacy.resistFingerprinting", true);
pref("privacy.resistFingerprinting.letterboxing", false); // defined-in: toolkit/components/resistfingerprinting/RFPHelper.sys.mjs
pref("webgl.disabled", false);

// WebRTC: gather candidates only on the interface of the default route, so
// a page cannot learn the addresses of other interfaces (a VPN's physical
// network, for one), and use only the proxy when one is set. Calls still
// work; local addresses are already hidden behind mDNS names by default
// (media.peerconnection.ice.obfuscate_host_addresses).
pref("media.peerconnection.ice.default_address_only", true);
pref("media.peerconnection.ice.proxy_only_if_behind_proxy", true);

// --- Phase 5: interface ----------------------------------------------------
// Tabs in the sidebar, as in Zen; Firefox's own vertical tabs.
pref("sidebar.verticalTabs", true);
// The "drag tabs here to pin them" card at the top of the vertical tabs.
pref("sidebar.verticalTabs.dragToPinPromo.dismissed", true);
// Layout stylesheet (patches/0201-ui-layout-stylesheet.patch), switched in
// Settings > Appearance > Layout (patches/0202-settings-layout.patch).
pref("nebbia.ui.floating", true); // defined-in: browser/themes/shared/nebbia/ui.css
pref("nebbia.ui.compact", false); // defined-in: browser/themes/shared/nebbia/ui.css
// Accent colour: fog, lagoon, pine, dusk, rose, ember, sand or graphite.
pref("nebbia.ui.accent", "fog"); // defined-in: browser/themes/shared/nebbia/ui.css

// --- Memory and startup ----------------------------------------------------
// Web content processes started in advance and kept idle, so that a new site
// opens without waiting for one: 1 instead of 3 (about 35 MB less). Site
// isolation is unchanged: each site still gets its own process.
pref("dom.ipc.processPrelaunch.fission.number", 1);
// Records how long and how actively each page is used, for history features
// Nebbia does not have: one database write less per page.
pref("browser.places.interactions.enabled", false);

// --- Phase 6: themes and mods ---------------------------------------------
// Enabled mods (patches/0203-ui-mods.patch): JSON array of ids, edited from
// Settings > Appearance > Mods.
pref("nebbia.mods.enabled", "[]"); // defined-in: browser/components/nebbia/NebbiaMods.sys.mjs

// --- Phase 7: updates -----------------------------------------------------
// Ask nebbia-updater at startup and every 12 hours whether a release is out
// (patches/0701-updates-notification.patch). It contacts api.github.com;
// does nothing in builds without nebbia-updater (docs/updates.md).
pref("nebbia.updates.enabled", true); // defined-in: browser/components/nebbia/NebbiaUpdates.sys.mjs
