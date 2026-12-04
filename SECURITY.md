# Security policy

WallDrop is an early preview. Only the current desktop code is actively maintained; no long-term support window is promised yet.

Please do not post exploit payloads or credentials in public issues. Use the repository's **Security → Report a vulnerability** option if private reporting is available. If it is unavailable, open an issue containing only a request for a private reporting channel, without vulnerability details. There is no guaranteed response-time SLA at this stage.

Relevant areas include archive extraction, path validation, download redirects, native IPC and project publication. Validation checks file structure and paths; it does not establish that third-party wallpaper content is trustworthy. In particular, Web projects can contain executable JavaScript.

No Steam credentials are required or embedded. If a download source becomes unavailable, do not work around it by distributing shared accounts or adding untrusted redirect hosts.
