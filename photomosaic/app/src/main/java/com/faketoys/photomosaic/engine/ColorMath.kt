package com.faketoys.photomosaic.engine

import kotlin.math.cbrt
import kotlin.math.pow
import kotlin.math.sqrt

/** CIELAB (D65) colour triple. */
data class LabColor(val l: Float, val a: Float, val b: Float)

/** sRGB -> CIELAB conversion and CIE76 colour difference (engineering contract section 5.3). */
object ColorMath {

    fun srgbToLab(r: Int, g: Int, b: Int): LabColor {
        val rl = linearize(r / 255.0)
        val gl = linearize(g / 255.0)
        val bl = linearize(b / 255.0)
        val x = (0.4124564 * rl + 0.3575761 * gl + 0.1804375 * bl) / XN
        val y = (0.2126729 * rl + 0.7151522 * gl + 0.0721750 * bl) / YN
        val z = (0.0193339 * rl + 0.1191920 * gl + 0.9503041 * bl) / ZN
        val fx = f(x)
        val fy = f(y)
        val fz = f(z)
        return LabColor(
            l = (116.0 * fy - 16.0).toFloat(),
            a = (500.0 * (fx - fy)).toFloat(),
            b = (200.0 * (fy - fz)).toFloat(),
        )
    }

    /** Converts a packed ARGB int (alpha ignored) to Lab. */
    fun argbToLab(argb: Int): LabColor =
        srgbToLab((argb shr 16) and 0xFF, (argb shr 8) and 0xFF, argb and 0xFF)

    fun deltaE76(x: LabColor, y: LabColor): Double {
        val dl = x.l.toDouble() - y.l.toDouble()
        val da = x.a.toDouble() - y.a.toDouble()
        val db = x.b.toDouble() - y.b.toDouble()
        return sqrt(dl * dl + da * da + db * db)
    }

    private fun linearize(c: Double): Double =
        if (c <= 0.04045) c / 12.92 else ((c + 0.055) / 1.055).pow(2.4)

    private fun f(t: Double): Double =
        if (t > 216.0 / 24389.0) cbrt(t) else ((24389.0 / 27.0) * t + 16.0) / 116.0

    private const val XN = 0.95047
    private const val YN = 1.0
    private const val ZN = 1.08883
}

/** Top-level alias of [ColorMath.deltaE76]. */
fun deltaE76(x: LabColor, y: LabColor): Double = ColorMath.deltaE76(x, y)
