# Security

difftych reads PDFs that may come from anyone. A broken or malicious PDF must end in a message, never in more.

## What to report in private

- a PDF that crashes difftych, by a panic, an abort or a full stack
- a PDF that makes it hang or run on well beyond `--time-limit`, or take far more memory than `--memory-limit`
- a PDF that makes it read or write any file it was not told to

Please use [GitHub's private vulnerability reports](https://github.com/hutzelmann/difftych/security/advisories/new)
and no public issue. Say

- the command, what `difftych --version` answers, and your system
- what happened, with the message if there was one
- how to get the PDF: attach it, or the smallest one that does the same. Send none with private content.

A wrong or missing mark is no matter of security; a public issue is the right place for it.

## Which versions

Fixes go into the newest version only.
