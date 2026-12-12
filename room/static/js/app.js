/* Room portal client: native ES modules, no dependencies, no build step.
 *
 * Each module guards on the elements it needs, so a page without them skips
 * it. api, dom, toast, dialogs, restore and clipboard are shared. The order is
 * the order they set up in; restoreDialogs() runs last, once every dialog has
 * registered what it remembers across a reload. Every module URL is versioned
 * by the import map in base.html, so a redeploy is never served from a stale
 * cache. The meeting window has its own entry, meeting.js.
 */
import "./sidebar.js";
import "./dialogs.js";
import "./settings.js";
import "./preferences.js";
import "./devices.js";
import "./admin.js";
import "./turnstile.js";
import "./mail.js";
import "./menus.js";
import "./timezones.js";
import "./portal.js";
import "./agenda.js";
import "./schedule.js";
import "./polls-editor.js";
import "./about.js";
import "./updates.js";
import "./signin.js";
import { restoreDialogs } from "./restore.js";

restoreDialogs();
