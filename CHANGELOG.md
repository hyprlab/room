# Changelog

All notable changes to Room are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

## [1.2.0-beta.11] — 2026-12-07

### Added
- Every meeting is end-to-end encrypted, always: audio, video, screens, chat, files, reactions, captions and the whiteboard are sealed on each person's computer and opened only on the others', never on the server. The meeting's information shows a security code everyone can compare aloud
- Desktop app: right-click menus in meetings and theaters: on someone's tile or in Participants (message them privately, rename, and a host's moderation), on a chat message (reply, add a reaction, copy, delete), on someone in the waiting room, and on the stage (the view, full screen, what shows, and in a theater play, share or picture quality)
- Desktop app: reply to a chat message, quoted above the answer, and message someone privately
- Desktop app: react to a chat message with any emoji, and add emoji to a message, from a picker with every emoji by group and a search
- Desktop app: the microphone's and camera's menus in a meeting open Settings at Audio & video

### Changed
- Recordings are saved to a file on the recording person's computer, never uploaded; recordings made before stay on the Recordings page until deleted
- Captions are made only by speech recognition that runs on the speaker's computer, and the transcript stays in each person's window until they save it
- A meeting's report has attendance and polls; its chat and transcript stay with the people who were there
- Joining from a browser needs HTTPS and a current Chrome, Edge, Firefox or Safari; Room apps older than this release are asked to update
- Desktop app: chat messages are pills, as in iMessage: mine on the right, everyone else's on the left with their name over each run of messages
- Desktop app: the chat's reaction drawer is outlined, only one shows at a time, stays out while the pointer is on it, and has Reply where Delete was (Delete is in the message's right-click menu)
- Desktop app: a meeting opens with the sidebar showing, and a segmented control at its head switches between Chat and Participants, its grey sliding to the choice; the toolbar's Participants and Chat buttons give way to one Sidebar button that shows and hides it
- Desktop app: the pointer stays the arrow over buttons, tiles, tabs and menus, as in other desktop apps; only text links show the hand
- Desktop app: notices appear at the top of the window instead of the bottom, where they covered the meeting's toolbar
- Desktop app: a line sets the meeting's top bar and toolbar apart from the stage and the chat or participants panel

## [1.4.0] — 2026-12-08

### Added
- Desktop app: Room for Linux as a Flatpak too, installed from room.hyprlab.co, whose repository keeps it up to date
- Desktop app: react to chat messages, in meetings and theaters: hover a message for a drawer of quick reactions, and click a reaction under it to add or take back yours
- Desktop app: menus, lists, panels, dialogs and pages fade and slide into place instead of appearing at once, and menus close with a short fade

### Changed
- Room's colors are GNOME's dark greys, as Hylki's dark mode, instead of the slate that read as green, on the web and in the desktop app: the sidebar and a meeting's bars sit a step lighter than the page and the stage, hover and selection are grey, and the yellow is kept for the logo, the main button and what is chosen
- Fewer dividing lines: the chat and participants panels, the meeting's bars, the sidebar and Settings are set apart by their shade instead
- Web: the chat's reactions drawer slides out smoothly on hover with all six quick reactions, and new messages ease in
- Desktop app: menus from the meeting's toolbar and top bar open centered on the button that opened them, with an arrow pointing at it, and stay inside the window
- Desktop app: drop-down lists in Settings float over the page instead of pushing what is below them down
- Desktop app: notices in a meeting are round pills at the foot of the stage, as GNOME's toasts
- Desktop app: the New theater card on Home, and the other tiles there, lift smoothly when the pointer is over them
- Home: the second action inside a tile (Use my personal room, Create with no set time, Schedule a theater) is a pill button of its own, so it reads as separate from the tile; the desktop app now has all three, as the web does

### Fixed
- Desktop app: a film or shared screen keeps its shape with black bars around it instead of growing past its frame and losing its foot; camera tiles stay centered the same way
- Desktop app: a video file whose pixels aren't square, as on many DVDs, plays at the shape meant instead of squeezed
- Desktop app: on Linux, a meeting fits its window when the window isn't maximized: a theater's row of people no longer slips under the toolbar, and the stage no longer runs under the chat panel
- Web: a film or shared screen is fitted to its frame exactly, so phone browsers no longer stretch it or let it hang off the frame

## [1.3.0] — 2026-12-07

### Added
- Desktop app: Room for ARM computers, as an AppImage for Linux and an installer for Windows on ARM

## [1.2.0] — 2026-12-07

### Added
- Desktop app: Room for Linux, as an AppImage. Join a meeting with or without an account, or sign in to a server to start, schedule and list meetings and download recordings; meetings open in their own window with Zoom's layout (gallery and speaker views, screen sharing, participants, chat, reactions, raised hands and the host's controls)
- Apps can sign in to a server and list its meetings and recordings through a JSON API (docs/API.md), the first step toward the desktop app
- A meeting can have no set time: it is always available, with one link, and opens whenever someone joins; create one from Schedule on Home, and find it under Meetings, Always available
- Desktop app: admins run the server from Settings, under Server: an overview of the server with the meetings running (join or end them), sign-up and meeting limits, users, and Turnstile
- A link to the website ending in `#settings-security` (or another section) opens Settings there
- Desktop app: Room for Windows, as an installer for one user that needs no administrator, with the camera, microphone, speaker and screen sharing
- Theater: a meeting for watching a video together. The host plays a video file from their computer, streamed at its own quality and frame rate up to 60 frames a second, or shares a screen at up to 60; everyone chats beside it, sends reactions that rain down over the picture, talks and turns on their camera as the host allows, and chooses the picture's quality. In the web app and the desktop app, which plays files with nothing else to install
- Adding a user in Settings fills in a strong password to copy and give them, with a button for another, and asks whether it is temporary or permanent. A temporary password asks its user to choose their own at their first sign-in, on the web and in the desktop app; the list of users marks those who have not yet
- Adding a user can email them their sign-in details, in a laid-out message with a Sign in button, once a mail server is set in Settings, Email; on the web and in the desktop app
- Forgot your password? on the sign-in page, on the web and in the desktop app, emails a link that sets a new one, once an admin sets a mail server in Settings, Email

### Changed
- Room's tagline is now "Self-hosted video meetings", on the sign-in page, in About and in the desktop app
- Desktop app: signing in shows the form alone
- Signing in goes straight to the portal, on the web and in the desktop app, without the tunnel animation
- Settings on the web names its admin sections as the desktop app does: Server, with General and Users in place of Admin
- Desktop app: a new app icon, which an AppImage now also gives the desktop's app list and its windows, from its first start, including where GNOME had already looked over the icon theme
- Desktop app: Settings takes the whole window, with a back arrow, and has every section the web app's has, saved to the account; meetings in the app follow the Audio & video preferences
- Desktop app: the foot of the sidebar shows your picture, name and email in a box with Settings and Sign out, and stays in place in Settings, its gear lit
- Room has one theme, dark: the light theme, the sun and moon switch in the sidebar and Settings, Appearance are gone, on the web and in the desktop app

### Fixed
- On a phone, a meeting fits the screen with its bars fixed at the top and bottom: tapping a text box no longer zooms the page so it runs off the edges, the toolbar clears the iPhone's home bar, and held sideways the bars are slimmer and a theater's buttons stay in view
- Joining a meeting no longer fails now and then with a server error when someone connects at the same moment as another change to the meeting
- Desktop app: meetings play on the speaker chosen in the app from the start, not only once it is chosen again in the meeting
- Desktop app: starting or joining a meeting on a server reached over HTTPS no longer closes the app

## [1.1.0] — 2026-11-24

### Added
- A host can show a scheduled meeting on the sign-in page, where anyone can see its topic and time and join it
- Signing in plays a short animation: the page opens onto a tunnel of video tiles, and the logo appears in its light

### Changed
- On a wide screen, the sign-in and sign-up pages put the form on the left and the upcoming meetings on an accent panel on the right

## [1.0.0] — 2026-11-23

### Changed
- The app is now called Room, with a new logo and icon; its settings start with `ROOM_`, and its containers, volume and image are named `room`
- New accounts and the sign-in pages start in dark mode; System and Light are still in Settings, Appearance
- The light and dark switch is only at the foot of the sidebar (in the menu on phones), no longer in the top bar

### Added
- A preview card with the logo when a link to the app is pasted into a chat or a post
- Video meetings for up to 50 people in the browser, through a LiveKit media server, with HTTPS from Caddy
- Joining by link with only a name, a camera and microphone preview, and an optional waiting room
- Gallery and speaker views, pinning, spotlight, full screen and picture in picture, also on phones
- Host controls: muting, asking to unmute, roles, renaming, the waiting room, removing, locking and the Security menu
- Screen sharing with sound, a shared whiteboard and drawing on a shared screen
- Chat with private messages, files, replies and reactions; emoji reactions, raised hands and feedback
- Polls, breakout rooms, live captions with a transcript, and recording to the server
- Background blur, pictures and low-light correction
- Scheduling, a personal meeting room, invitations and calendar files, recordings, attendance reports and an admin dashboard

## [0.1.0] — 2026-11-17

### Added
- The first version, started from the Hyprlab Flask template
