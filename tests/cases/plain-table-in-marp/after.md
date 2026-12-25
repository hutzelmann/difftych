---
marp: true
style: "section { font-family: 'Noto Sans', sans-serif }"
---

# A row is added

<style scoped>table tr { background: white !important; }</style>

| Bed | May | June |
| --- | --- | --- |
| North | 12 | 31 |
| East | 16 | 25 |
| South | 14 | 27 |
| West | 19 | 22 |

---

# The columns get other widths

<style scoped>
table { display: table; table-layout: fixed; width: 600px; }
th:first-child { width: 240px; }
</style>

| Bed | Crop |
| --- | --- |
| North | oats |
| South | beans |
| West | peas |
