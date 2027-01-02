package com.faketoys.photomosaic.engine

import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.FrameRatio
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.max

/** Chosen mosaic grid; [cells] = cols * rows is the actual number of tiles used (may be < G_target). */
data class MosaicGrid(val cols: Int, val rows: Int) {
    val cells: Int get() = cols * rows
}

/**
 * Mosaic grid planner (engineering contract section 5.2).
 *
 * Validation against the frozen snapshots (P=999, 4, 3 x 4 frames x 3 densities) showed that the aspect ratio
 * and |ln(aspect)| comparison must be evaluated in Double: pure Float arithmetic flips the exact square ties
 * (e.g. P=999 SQUARE FULL would become 27x37 instead of the frozen 37x27). See docs/work/photomosaic.
 */
object MosaicGridPlanner {

    fun plan(candidates: Int, frame: FrameRatio, density: Density): MosaicGrid {
        require(candidates >= 1) { "candidates must be >= 1" }
        return planForAspect(candidates, frame.widthRatio.toDouble() / frame.heightRatio.toDouble(), density)
    }

    /** Overload for callers that already hold the canvas aspect ratio (Double). */
    fun plan(candidates: Int, canvasAspect: Double, density: Density): MosaicGrid {
        require(candidates >= 1) { "candidates must be >= 1" }
        require(canvasAspect > 0.0) { "canvasAspect must be positive" }
        return planForAspect(candidates, canvasAspect, density)
    }

    private fun planForAspect(p: Int, a: Double, density: Density): MosaicGrid {
        val gTarget = max(1, (p * density.numerator) / density.denominator)
        var bestCells = 0
        var bestLog = Double.POSITIVE_INFINITY
        var bestC = 0
        var bestR = 0
        for (c in 1..gTarget) {
            for (rr in (gTarget / c) downTo 1) {
                val cells = c * rr
                val aspect = (a * rr) / c
                if (aspect < 0.5 || aspect > 2.0) continue
                val logAbs = abs(ln(aspect))
                val better = cells > bestCells ||
                    (cells == bestCells && (logAbs < bestLog || (logAbs == bestLog && c > bestC)))
                if (better) {
                    bestCells = cells
                    bestLog = logAbs
                    bestC = c
                    bestR = rr
                }
                break
            }
        }
        check(bestC > 0) { "no legal mosaic grid for P=$p aspect=$a" }
        return MosaicGrid(bestC, bestR)
    }
}
