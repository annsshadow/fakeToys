package com.faketoys.photomosaic.engine

import com.faketoys.photomosaic.contract.L2_HARD_CAP_BYTES

/** Official-style cache budget formulas (engineering contract section 5.8). Pure functions. */
object CacheBudget {

    fun officialBytes(
        windowWidthPx: Int,
        windowHeightPx: Int,
        memoryClassBytes: Long,
        stateMultiplier: Double = 1.0,
    ): Long {
        val screen = 2L * windowWidthPx * windowHeightPx * 4L
        val fraction = (0.20 * memoryClassBytes).toLong()
        return (stateMultiplier * minOf(screen, fraction)).toLong()
    }

    fun l2BudgetBytes(
        windowWidthPx: Int,
        windowHeightPx: Int,
        memoryClassBytes: Long,
        stateMultiplier: Double = 1.0,
    ): Long {
        val official = officialBytes(windowWidthPx, windowHeightPx, memoryClassBytes, stateMultiplier)
        return minOf((official * 0.75).toLong(), L2_HARD_CAP_BYTES)
    }
}
