# Virtual machine consoles and browser tabs

The management website and the virtual machine console are separate connections. For example, sign in to a management portal in the browser, download a temporary `.vv` file and open the guest desktop over SPICE.

## Use a SPICE console

1. Install **SPICE** in Plugins. For a fixed endpoint, create a SPICE connection and use the host, port and authentication details provided by the service.
2. If your platform issues a temporary console file, choose **Open SPICE connection file (.vv)** and select the file you just downloaded. Request a fresh file if the ticket has expired.
3. Check the target host and certificate on first connection. Full screen, monitor switching, clipboard and file sending depend on guest support. Some features require a guest agent.

A `.vv` file may contain a temporary password. Check that the original file has been removed after use. Do not attach it to a public issue.

## Open a website in the workspace

Create a Browser connection, enter the full URL and choose Automatic, Embedded tab or System browser.

- **Windows:** Embedding requires the Browser component and the WebView2 runtime.
- **Linux:** Use the standard glibc 2.35 build, a matching Browser component, GTK 3, WebKitGTK 4.1 (2.40 or later) and an X11 session.
- **macOS:** Embedding uses the system WKWebView. No Browser component is needed.

The system browser does not inherit the connection’s proxy or credentials. If a page relies on a configured proxy, jump host or sign-in details, check that embedded mode is available. On supported embedded pages, manually fill a saved login for the same origin. Verify the address and fields before submitting the form yourself.
