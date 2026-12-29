# Changelog

All notable changes to Room are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

## [1.0.0-beta.8] — 2026-12-29

### Changed
- Sign out asks first, just above your name in the sidebar
- Desktop app: Sign out in the sidebar asks first too, just above your name

### Fixed
- Flask and requests are updated for their published security fixes

## [1.0.0-beta.7] — 2026-12-23

### Fixed
- Room and another app at the same address on a different port no longer sign each other out. Everyone signs in once more after this update, the desktop app included

## [1.0.0-beta.6] — 2026-12-23

### Changed
- Desktop app: Settings slides in from the left in place of the sidebar and the page, each in its own panel while the window stays still, and slides back out when you leave it

### Fixed
- A request left unfinished can no longer keep a new instance from being set up

## [1.0.0-beta.5] — 2026-12-18

### Added
- Settings › About has What's new, Source code and Report an issue, on the web and in the desktop app, and on the web an admin can check GitHub for a newer Room

### Changed
- The web takes its look from the Hyprlab UI kit, shared with the other Hyprlab apps: neutral charcoal greys in place of the bluish ones, field labels in sentence case, 38px fields with 14px text, the kit's buttons, sidebar, settings window, dialogs and toasts, and sign-in, setup and error pages without a card around them. Room stays dark only and keeps its yellow
- Settings › About is the kit's: the wordmark, the version, the license and who built it, updates and the links. The Built with tiles and the changelog are gone; what's new in each release is on the Releases page
- Desktop app: Settings › About is the same as the web's, without the Built with tiles and the changelog

### Fixed
- In a meeting's chat, reacting to or deleting a message now only works on messages you can see, so a message to the hosts, a private message or one in another breakout room can no longer be read that way
- A form sent with a malformed session token is answered with "Your session expired" instead of a server error

## [1.0.0-beta.4] — 2026-12-12

### Added
- Home lists the meetings in progress on the server, on the web and in the desktop app, beside the scheduled ones behind an In progress and Scheduled switch that opens on In progress, so you can sign in and join one at once; someone else's meeting still asks for its passcode
- Browser chat as the desktop app has it: conversations in a row of circles with private chats and unread counts, messages as bubbles, a drawer of reactions on hover, a right-click menu, an emoji picker, and a message box that grows with a 4000-character count and an offer to split
- Browser theater full screen as the desktop app has it: the sidebar over the film or beside it with its background, bars that come in from the edges or stay, Film controls, and View choices for the film, the film with a strip of people, Speaker and Gallery
- In the browser, right-clicking someone's tile or row opens their menu, someone waiting offers Admit and Remove, and the stage offers the view, full screen, what shows and the invite link (in a theater, sharing or the picture's quality), as in the desktop app
- In the browser, a meeting's menus match the desktop app: Copy invite link in More, Mirror my video under the camera, your own Mute and Stop video on your menu with the person's name over it, a Server line in Meeting information, and Back 10 seconds on your film in a theater
- Desktop app: everything the browser's meetings have comes to the app: polls, breakout rooms, captions from others and the transcript, connection statistics, sending and saving files in chat and Save chat, backgrounds (blur, pictures, your own) and low-light adjustment, the meeting's own Settings (Audio, Video, Background, General), sounds for chat and for people joining and leaving, hold Space to talk, and Alt+C and Alt+Q
- Desktop app: the browser's menus, dialogs and notices: Meeting information, Leave with a new host, Rename, Claim host, the host asking you to unmute, confirmations, the Share menu with its caret, Focus mode, Suspend participant activities, the hosts' More under Participants, and notices with Admit, View and Open
- Desktop app: the whiteboard and annotating someone's shared screen, with the browser's tools, colors, undo, view-only and Save as an image, and Alt+W; the pre-join screen, reconnecting, picture in picture, your own share and several shares at once, and the theater's controls over the film, all as the browser shows them
- Desktop app: Record (Alt+R, or in More) records the meeting on this computer as the browser does, the stage's picture and everyone's sound as a WebM in Downloads, written as it goes; everyone sees that you record, and others' recordings are announced
- Desktop app: Share screen with its sound, in the Share menu as in the browser: it sends what every other app plays and never the meeting's own sound, on Windows 11 (and Windows 10 from build 20348) and on Linux through PipeWire or PulseAudio
- In the browser, Share screen with its sound leaves out the meeting's own sound where the browser can, and when the browser shares none it says what it can share: in Chrome and Edge the computer's sound on Windows and ChromeOS, a tab's sound elsewhere
- Desktop app: Picture quality lists the copies the sender actually sends, with their size and Mbps, after Auto, as in the browser
- Desktop app: a meeting's own page and a session's report; Previous as a table with Report, the Personal room card, editing a meeting with every field of the browser's form, polls written ahead on a meeting's page, Undo after deleting a meeting, deleting recordings, Dashboard for admins in the sidebar, and the sign-in page's Upcoming meetings and Keep me signed in, all as the browser has them
- On the web, Settings › Audio & video has Devices: the camera, microphone and speaker a meeting starts with, remembered on this browser, as the desktop app has them
- Home on the web shows your personal room's ID with Start under the tiles, as the desktop app does

### Changed
- On the web, your account at the sidebar's foot is a card with your initials on your color, as in meetings and the desktop app
- Desktop app: Settings › About shows what the app is built with and the changelog, Keyboard shortcuts lists all twelve, and Overview moved from Settings to Dashboard in the sidebar, as on the web
- In the browser, Chat and Participants share one Sidebar button and switch at the sidebar's head, as in the desktop app; Save chat moved to More
- In the browser, the meeting's host sees End where others see Leave, Chat privately is called Message privately, and hiding your own view keeps you on screen while you are alone
- In the browser, a meeting in progress offers Join instead of Start, and Settings › Account has Sign out, with the Admin chip as the desktop app writes it
- Desktop app: Participants, tiles, the gallery's order, the waiting and ended screens (with Rejoin), and the meeting's wording now match the browser's; initials on both take the same letters and colors

## [1.0.0-beta.3] — 2026-12-11

### Fixed
- Desktop app: it starts on a system with no security certificates installed, where looking for updates used to make it quit

## [1.0.0-beta.2] — 2026-12-11

### Added
- Desktop app: it updates itself: it looks for a newer Room every few hours and downloads it in the background, and a round button beside Settings restarts into it; a Flatpak updates through the desktop's Flatpak portal
- Desktop app: chat is split into conversations, as in Zoom: a row of circles over it holds Everyone and each private chat, with what's unread in each, and a private chat someone starts with you appears there
- Desktop app: a theater's full screen gives the film the whole screen, with the chat floating over it on the right (pinned, or sliding in when you point at the edge) and the controls appearing when you point at the bottom, or pinned on screen
- Desktop app: the chat's message box grows with what you write, up to 300 pixels, and Shift+Enter starts a new line; near the 4000-character limit of a message it counts, and a longer message can be sent as several
- Desktop app: in a theater's full screen, the chat's settings set how see-through its background is, and can dock it beside the film instead of over it, on solid black
- Desktop app: a theater's full screen has the whole meeting: the top bar and the toolbar come in from the edges, the toolbar's Film controls keeps the film's controls on screen, the sidebar has Participants as well as Chat, and the View menu shows the film alone, the film with everyone in a strip under it, or everyone in Speaker or Gallery
- Desktop app: Pin, on anyone's menu, keeps them first and large on your screen only, as in the browser

### Changed
- Desktop app: the Flatpak is offered for ARM computers too
- A new install follows the beta image by default, since there is no stable release yet

### Fixed
- Desktop app: the New meeting button's icon sits evenly inside it
- Chat in the browser counts an emoji as one character toward a message's 4000, as the desktop app does

## [1.0.0-beta.1] — 2026-12-08

### Added
- Video meetings in the browser and in a desktop app for Linux and Windows, from your own server, with nobody needing an account to join: the link carries the passcode, and a preview offers the camera, microphone and speakers first
- Every meeting is end-to-end encrypted, always: audio, video, screens, chat, files, reactions, captions and the whiteboard are sealed on each person's computer and opened only on the others', never on the server, with a security code everyone can compare aloud
- Meetings for 50: a gallery of 9 to 49 a page, speaker view, pinning and spotlight, hiding self or non-video tiles, full screen and picture in picture
- A waiting room, locking and a limit on people; host controls to mute one or all, ask to unmute or start video, make host or co-host, rename, put in the waiting room or remove, and a host key to claim the host's place
- Sharing screens with their sound, a shared whiteboard, and drawing on someone else's shared screen
- Chat to everyone, the hosts or one person, with files, replies, reactions and saving; emoji reactions, raised hands, and yes, no, slower, faster and away
- Theaters, for watching a video together: the host plays a file at its own quality and frame rate, up to 60 a second, with chat beside it and reactions raining down over the picture
- Polls, breakout rooms (automatic, manual or by choice, with broadcasts, help requests and a countdown), and live captions made on each speaker's computer, with a transcript to save
- Recording, saved to a file on the recording person's computer
- Backgrounds (blur, pictures or your own image) and low-light correction
- For hosts: instant and scheduled meetings (repeating, calendar files, invitations), meetings with no set time, a personal room with a permanent ID, and attendance reports with polls
- For admins: a setup wizard, users, a dashboard of live meetings, sign-up and email settings, and Cloudflare Turnstile
- The desktop app, laid out like Zoom's: it signs in to any Room server or joins a meeting by its link, with a sidebar for chat and participants, right-click menus, any emoji, and every server setting for admins; as an AppImage, a Flatpak or a Windows installer
