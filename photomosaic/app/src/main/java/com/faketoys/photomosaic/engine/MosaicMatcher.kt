package com.faketoys.photomosaic.engine

/**
 * Deterministic greedy CIELAB assignment (engineering contract section 5.5).
 *
 * All (distance, cell, tile) triples are ordered by distance ascending, then cell index ascending, then tile
 * index ascending (tile order = candidate order). A triple assigns when both its cell and tile are still free.
 * Sorting runs on primitive arrays (bottom-up merge sort) so the worst case G=P=999 needs ~16 MB instead of
 * millions of boxed objects.
 */
object MosaicMatcher {

    fun assign(targets: List<LabColor>, tiles: List<Pair<String, LabColor>>): IntArray =
        assignColors(targets, tiles.map { it.second })

    fun assignColors(targets: List<LabColor>, tileColors: List<LabColor>): IntArray {
        val g = targets.size
        val p = tileColors.size
        require(g <= p) { "G ($g) must be <= P ($p)" }
        if (g == 0) return IntArray(0)
        val n = g * p
        val dist = DoubleArray(n)
        for (i in 0 until g) {
            val target = targets[i]
            val base = i * p
            for (j in 0 until p) {
                dist[base + j] = ColorMath.deltaE76(target, tileColors[j])
            }
        }
        val order = IntArray(n) { it }
        mergeSort(order, dist, p)
        val assignment = IntArray(g) { -1 }
        val usedTile = BooleanArray(p)
        var assigned = 0
        for (k in 0 until n) {
            val idx = order[k]
            val i = idx / p
            val j = idx % p
            if (assignment[i] != -1 || usedTile[j]) continue
            assignment[i] = j
            usedTile[j] = true
            assigned++
            if (assigned == g) break
        }
        return assignment
    }

    private fun less(a: Int, b: Int, dist: DoubleArray, p: Int): Boolean {
        val da = dist[a]
        val db = dist[b]
        if (da < db) return true
        if (da > db) return false
        val ia = a / p
        val ib = b / p
        if (ia != ib) return ia < ib
        return (a % p) < (b % p)
    }

    private fun mergeSort(order: IntArray, dist: DoubleArray, p: Int) {
        val n = order.size
        val tmp = IntArray(n)
        var width = 1
        while (width < n) {
            var left = 0
            while (left < n) {
                val mid = minOf(left + width, n)
                val right = minOf(left + 2 * width, n)
                var i = left
                var j = mid
                var k = left
                while (i < mid && j < right) {
                    tmp[k++] = if (less(order[i], order[j], dist, p)) order[i++] else order[j++]
                }
                while (i < mid) tmp[k++] = order[i++]
                while (j < right) tmp[k++] = order[j++]
                left += 2 * width
            }
            System.arraycopy(tmp, 0, order, 0, n)
            width *= 2
        }
    }
}
