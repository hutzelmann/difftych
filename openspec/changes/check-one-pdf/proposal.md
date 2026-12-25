# After the first stage: look for jumps inside one PDF

## Why

A figure that stands a few points lower on the next step of a slide jumps when the slides are shown.
A comparison of two versions does not tell: the figure may stand in both where it stood.

## What Changes

- Neighbouring pages of one PDF that show the same figure or text are compared with each other, and
  a shift between them is reported as a jump.

## Capabilities

### New Capabilities

- `jumps`: which shifts between neighbouring pages of one PDF are reported

## Impact

It uses the page model and the comparison of the change `compare-two-pdfs`, and starts after it. How the
check is called is decided then.
