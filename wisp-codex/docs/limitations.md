# WISP R1 limitations

WISP R1 deliberately has one active operation, one local workspace, and one native window. It is not an IDE, terminal, Git client, web application, server, browser automation tool, remote workspace, extension marketplace, or unrestricted command runner.

The native renderer accepts WISP-owned Markdown, tables, notifications, progress, forms, raster diagrams, file proposals, and approvals. SVG is shown as inert readable source in R1; HTML, JavaScript, Mermaid plug-ins, webviews, Canvas, and provider executable UI are not run.

GitHub Copilot uses remote/cloud inference and may receive explicit selected context and results of allowed WISP tools. WISP records local reads and disclosures in Activity; it does not claim the whole workspace is uploaded or that inference is offline.

Provider memory, infinite/remote sessions, ambient CLI capabilities, remote telemetry export, concurrent agents, office-document editing, delete/move tools, processes, generic network tools, and persistent broad approvals are disabled or deferred.

