---
summary: Places a connection dot on every wire tee that lacks one and removes dots that no longer sit on a tee.
related: AEWIRE, AEMULTIBUS
ribbon: Electrical tab › Insert Wires/Wire Numbers panel (Dot Tee Markers)
---

## Usage
`AEDOTTEE` asks nothing. The command line reports how many dots were added and removed, or that every tee already has its dot.

## Notes
- A tee is a point where three or more wire arms meet, including a wire that ends on the middle of another.
- The dot is a `WDDOT` block reference on the `WIRES` layer.
- [`AEWIRE`](AEWIRE-Command) and [`AEMULTIBUS`](AEMULTIBUS-Command) do the same when they end.
- Corresponds to AutoCAD Electrical's `AEDOTTEE` (Insert Dot Tee Markers). Angled tee markers are not available.
