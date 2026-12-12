// SPDX-License-Identifier: GPL-3.0-or-later
// Chart data helpers for the Qt Graphs panels.
//
// The bridge gives a series as one flat array [x0, y0, x1, y1, …]. Convert it
// one time and call `XYSeries.replace()` one time. Do not add points one at a
// time.
pragma Singleton
import QtQuick

QtObject {
    // Converts a flat bridge array to [{x, y}, …].
    function points(flat) {
        if (!flat) {
            return []
        }
        var pts = new Array(flat.length >> 1)
        for (var i = 0; i + 1 < flat.length; i += 2) {
            pts[i >> 1] = { x: flat[i], y: flat[i + 1] }
        }
        return pts
    }

    function rule(minX, maxX, y) {
        return [{ x: minX, y: y }, { x: maxX, y: y }]
    }

    function vrule(x, minY, maxY) {
        return [{ x: x, y: minY }, { x: x, y: maxY }]
    }

    // Returns a tick step (1, 2, 2.5 or 5 × 10^k) for approximately
    // `targetTicks` intervals on `span`. Qt Graphs' automatic interval gives
    // approximately 10 ticks, and the labels of a 50 px chart overlap.
    function niceInterval(span, targetTicks) {
        if (!(span > 0) || !(targetTicks > 0)) {
            return 1
        }
        var raw = span / targetTicks
        var magnitude = Math.pow(10, Math.floor(Math.log(raw) / Math.LN10))
        var normalized = raw / magnitude
        var step = normalized <= 1 ? 1
                 : normalized <= 2 ? 2
                 : normalized <= 2.5 ? 2.5
                 : normalized <= 5 ? 5 : 10
        return step * magnitude
    }

    // Qt Graphs 6.11 gives Y labels a fixed 40 px column (private in
    // `QGraphsViewPrivate`, no API) and aligns them to the right. A wider Rust
    // label must anchor on the right, and the chart must reserve the overflow
    // in `marginLeft`. `yLabelOverflow()` returns that overflow.
    readonly property real yLabelColumn: 40

    function yLabelOverflow(labels, metrics) {
        return Math.max(0, Math.ceil(widestLabel(labels, metrics)) - yLabelColumn)
    }

    function widestLabel(labels, metrics) {
        if (!labels || !metrics) {
            return 0
        }
        // Read the font, because `advanceWidth()` registers no binding
        // dependency (docs/qt-bridges-notes.md).
        void metrics.font
        var widest = 0
        for (var i = 0; i < labels.length; ++i) {
            widest = Math.max(widest, metrics.advanceWidth(String(labels[i])))
        }
        return widest
    }

    // Returns the step between labelled points on an index axis that keeps
    // `gap` between labels. The step is 1 when all labels fit.
    function labelStep(count, widest, width, gap) {
        if (!(count > 0) || !(width > 0)) {
            return 1
        }
        return Math.max(1, Math.ceil((widest + gap) / (width / count)))
    }

    // Returns the step for `count` ticks from `low` to `high`. The step is
    // smaller by 1 part in 10^9. Without this, floating-point error can put the
    // last tick above `high`, and Qt Graphs drops it.
    function spanInterval(low, high, count) {
        if (!(count > 1) || !(high > low)) {
            return 0
        }
        return (high - low) / (count - 1) * (1 - 1e-9)
    }

    // `ValueAxis` labels are printf numbers. Returns the Rust label of the tick
    // value nearest to `text`.
    function nearestLabel(values, labels, text) {
        var v = parseFloat(text)
        if (isNaN(v) || !values || values.length === 0) {
            return text
        }
        var best = 0
        var bestDistance = Math.abs(v - values[0])
        for (var i = 1; i < values.length; i++) {
            var d = Math.abs(v - values[i])
            if (d < bestDistance) {
                bestDistance = d
                best = i
            }
        }
        return labels[best] !== undefined ? labels[best] : text
    }
}
