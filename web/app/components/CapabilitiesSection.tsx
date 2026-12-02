export function CapabilitiesSection() {
  return (
    <section id="capabilities" className="section section-alt">
      <div className="container">
        <div className="section-head">
          <h2>Designed around daily Windows workflows.</h2>
          <p>
            Every tool lives inside one keyboard-accessible notch without
            cluttering your taskbar.
          </p>
        </div>

        <div className="editorial-pair">
          <article className="editorial-col">
            <h3>Media &amp; Synced Lyrics</h3>
            <p>
              Reads active playback from Spotify, browsers, and desktop players
              through Windows SMTC. Includes album art, clickable seek bar, and
              automatic LRC lyrics from <code>lrclib.net</code> with
              configurable line count and timing offset.
            </p>
          </article>
          <article className="editorial-col">
            <h3>File Shelf &amp; Private Clipboard</h3>
            <p>
              Drop up to 16 files onto the notch and drag them out into any app
              via OLE drag-and-drop. Captures screenshots automatically and
              stores 15 recent + 8 pinned text clips while honoring
              password-manager exclusion flags.
            </p>
          </article>
        </div>

        <div className="shortcuts-band">
          <div className="shortcuts-head">
            <h3>Global Keyboard Shortcuts &amp; Gestures</h3>
            <p>
              Scroll on the pill for volume, middle-click for Play/Pause,
              right-click for quick menu.
            </p>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th scope="col">Shortcut</th>
                  <th scope="col">Action</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>
                    <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Space</kbd>
                  </td>
                  <td>Open or focus the Ask tab</td>
                </tr>
                <tr>
                  <td>
                    <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>S</kbd>
                  </td>
                  <td>
                    Launch Screenshot Snip (copies to clipboard and Shelf)
                  </td>
                </tr>
                <tr>
                  <td>
                    <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>T</kbd>
                  </td>
                  <td>
                    Launch Smart Screen OCR (<code>Windows.Media.Ocr</code>)
                  </td>
                </tr>
                <tr>
                  <td>
                    <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>P</kbd>
                  </td>
                  <td>Toggle Always-on-Top for the active window</td>
                </tr>
                <tr>
                  <td>
                    <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>M</kbd>
                  </td>
                  <td>Mute or unmute the default microphone</td>
                </tr>
              </tbody>
            </table>
          </div>

          <details className="commands-details">
            <summary>View all 20 Ask slash commands</summary>
            <div className="commands-grid">
              <div>
                <code>/ocr</code> Screen OCR snip
              </div>
              <div>
                <code>/shot</code> Screenshot snip
              </div>
              <div>
                <code>/pick</code> Live #HEX color picker
              </div>
              <div>
                <code>/pin</code> Pin active window
              </div>
              <div>
                <code>/awake [30m]</code> Keep Awake
              </div>
              <div>
                <code>/pass [16]</code> CSPRNG password
              </div>
              <div>
                <code>/mic</code> Toggle mic mute
              </div>
              <div>
                <code>/audio</code> Switch audio output
              </div>
              <div>
                <code>/dnd</code> Toggle Do Not Disturb
              </div>
              <div>
                <code>/lock</code> Lock Windows PC
              </div>
              <div>
                <code>/water</code> Log water intake
              </div>
              <div>
                <code>/pomo &lt;min&gt;</code> Start Pomodoro
              </div>
              <div>
                <code>/timer &lt;dur&gt;</code> Quick timer
              </div>
              <div>
                <code>/date</code> &amp; <code>/days</code> Date &amp; countdown
              </div>
              <div>
                <code>/uuid</code>, <code>/b64</code>, <code>/b64d</code>,{" "}
                <code>/time</code>, <code>/len</code>
              </div>
              <div>
                <code>/upper</code>, <code>/lower</code>, <code>/title</code>
              </div>
              <div>
                <code>/key &lt;API_KEY&gt;</code> Gemini AI key
              </div>
              <div>
                <code>/clear</code> Clear Shelf &amp; Clipboard
              </div>
              <div>
                <code>/settings</code> Open Settings
              </div>
              <div>
                <code>/help</code> Show command list
              </div>
            </div>
          </details>
        </div>

        <div className="asymmetric-split">
          <div className="split-major">
            <h3>Quick Tools Dock &amp; Live HUD</h3>
            <p>
              One-click access to Screen OCR, Screenshot Snip, Live{" "}
              <code>#HEX</code> Color Picker, Audio Output Switcher, Keep
              Awake, and Do Not Disturb. Automatic HUD alerts surface system
              volume changes, Caps Lock state, battery status, and mic/camera
              privacy dots.
            </p>
          </div>
          <div className="split-minor">
            <h3>Focus &amp; Hydration</h3>
            <p>
              Built-in Pomodoro (Focus, Short Break, Long Break), Stopwatch,
              To-Do checklist, auto-saved Notes, and periodic water reminders.
            </p>
          </div>
        </div>
      </div>
    </section>
  );
}
