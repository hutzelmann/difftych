# difftych

difftych compares two PDFs and shows what changed, at three levels:

- **unchanged**: it looks the same and stands at the same place
- **only shifted**: it looks the same and stands somewhere else
- **changed**: it is new, gone, or looks different

It reads the content of the PDFs, their text and drawings, instead of comparing pixels. So an
inserted line does not light up everything below it, and a changed colour or link is not missed.
It works with the PDFs of any generator; LaTeX and Marp come first.

## State

Under construction: the project is set up, the comparison is not built yet. What it will do is
written in [openspec/changes/compare-two-pdfs](openspec/changes/compare-two-pdfs/proposal.md).

```sh
difftych compare before.pdf after.pdf   # will write the result as JSON
```

## Working on it

See [CONTRIBUTING.md](CONTRIBUTING.md). The problem cases that the comparison must get right are
in [tests](tests/README.md).

## Licence

[MIT](LICENSE)
