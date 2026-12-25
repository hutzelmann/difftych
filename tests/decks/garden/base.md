---
marp: true
theme: sample
paginate: true
title: Garden Notes
footer: Garden Notes · Sample deck
---

<!-- _class: dark -->

# Garden Notes

A small deck to test a page comparison

---

# What a garden needs

- Light for most of the day
- Water in the early morning
- Soil that keeps some of the water
- A gardener with patience

---

# Step by step

* Loosen the soil
* Put in the seed
* Water it gently

---

# A little program

```python
def water(bed, litres):
    if bed.is_dry():
        bed.pour(litres)   # early in the morning
    return bed.level
```

---

# Two pictures

![w:480](bridge.svg) ![w:400](photo.png)

---

# How watering is decided

<pre class="mermaid">
flowchart LR
  A[Look at the soil] --> B{Dry?}
  B -->|yes| C[Water]
  B -->|no| D[Wait a day]
</pre>

---

# Cards and shadows

<div class="card">A card with a soft shadow</div><div class="glass">A pane of glass</div>

<p class="faded">Faded text, half see-through</p>

---

# Plan and links

| Month | Work |
| --- | --- |
| March | Sow the tomatoes |
| May | Plant them out |

Read more in the [garden book](https://example.org/book) or go to [the steps](#3).

<script src="mermaid.min.js"></script>
<script>mermaid.initialize({ startOnLoad: true, fontFamily: "Noto Sans", htmlLabels: false, flowchart: { htmlLabels: false } });</script>
