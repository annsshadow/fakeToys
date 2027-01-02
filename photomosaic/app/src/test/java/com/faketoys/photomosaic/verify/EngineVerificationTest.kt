package com.faketoys.photomosaic.verify

import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.WallSpacing
import com.faketoys.photomosaic.engine.ColorMath
import com.faketoys.photomosaic.engine.CropMath
import com.faketoys.photomosaic.engine.LabColor
import com.faketoys.photomosaic.engine.MosaicGrid
import com.faketoys.photomosaic.engine.MosaicGridPlanner
import com.faketoys.photomosaic.engine.MosaicMatcher
import com.faketoys.photomosaic.engine.MosaicSignatures
import com.faketoys.photomosaic.engine.PhotoRef
import com.faketoys.photomosaic.engine.PixelSource
import com.faketoys.photomosaic.engine.RenderPlanBuilder
import com.faketoys.photomosaic.engine.WallGridPlanner
import com.faketoys.photomosaic.engine.deltaE76
import com.faketoys.photomosaic.engine.frameAspect
import java.util.Random
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Independent t9 verification of the pure-Kotlin planning/colour engine against acceptance criteria
 * AC-F07, AC-F08, AC-F09, AC-F10 and AC-F16. No production code is modified.
 */
class EngineVerificationTest {

    // ------------------------------------------------------------------------------------------------ AC-F07

    @Test
    fun f07_mosaicGrid_matchesFrozenSnapshotForEveryP3to999() {
        val stream = javaClass.classLoader!!.getResourceAsStream("engine/mosaic_grid_snapshot.tsv")
            ?: error("missing test resource engine/mosaic_grid_snapshot.tsv")
        val lines = stream.bufferedReader(Charsets.UTF_8).use { it.readLines() }
        assertEquals("snapshot header + 997*12 rows", 1 + 997 * 12, lines.size)
        assertEquals("P\tFRAME\tDENSITY\tcols\trows", lines[0])
        var checked = 0
        val seen = HashSet<String>()
        for (line in lines.drop(1)) {
            if (line.isBlank()) continue
            val parts = line.split('\t')
            assertEquals("columns in: $line", 5, parts.size)
            val candidates = parts[0].toInt()
            val frame = FrameRatio.valueOf(parts[1])
            val density = Density.valueOf(parts[2])
            val cols = parts[3].toInt()
            val rows = parts[4].toInt()
            val actual = MosaicGridPlanner.plan(candidates, frame, density)
            assertEquals("frozen snapshot mismatch for P=$candidates frame=$frame density=$density", MosaicGrid(cols, rows), actual)
            assertTrue(seen.add("$candidates|$frame|$density"))
            checked++
        }
        assertEquals(997 * 12, checked)
        assertEquals(11964, seen.size)
        // Explicit anchors from AC-F07.
        assertEquals(MosaicGrid(37, 27), MosaicGridPlanner.plan(999, FrameRatio.SQUARE, Density.FULL))
        assertEquals(999, MosaicGridPlanner.plan(999, FrameRatio.SQUARE, Density.FULL).cells)
        for (frame in FrameRatio.values()) {
            assertEquals("G_target=1 must be 1x1 for $frame", MosaicGrid(1, 1), MosaicGridPlanner.plan(3, frame, Density.LOW))
        }
    }

    @Test
    fun f07_mosaicGrid_invariantsAndMaximalityExhaustive() {
        val frames = FrameRatio.values()
        val densities = Density.values()
        var cases = 0
        for (p in 3..999) {
            for (frame in frames) {
                val a = frame.widthRatio.toDouble() / frame.heightRatio.toDouble()
                for (density in densities) {
                    val gTarget = max(1, (p * density.numerator) / density.denominator)
                    val grid = MosaicGridPlanner.plan(p, frame, density)
                    // Double-aspect overload must agree with the FrameRatio overload.
                    assertEquals("overload mismatch P=$p $frame $density", grid, MosaicGridPlanner.plan(p, a, density))
                    // Determinism.
                    assertEquals("non-deterministic P=$p $frame $density", grid, MosaicGridPlanner.plan(p, frame, density))
                    assertTrue("cols>0 P=$p $frame $density", grid.cols >= 1)
                    assertTrue("rows>0 P=$p $frame $density", grid.rows >= 1)
                    assertEquals("cells=cols*rows", grid.cols * grid.rows, grid.cells)
                    assertTrue("1<=cells<=G_target P=$p $frame $density cells=${grid.cells} gTarget=$gTarget", grid.cells in 1..gTarget)
                    val aspect = (a * grid.rows) / grid.cols
                    assertTrue("aspect $aspect out of [0.5,2.0] for P=$p $frame $density grid=$grid", aspect >= 0.5 && aspect <= 2.0)

                    // Independent brute-force oracle for "maximum legal cells, then closest aspect, then wider grid".
                    var bestCells = 0
                    var bestLog = Double.POSITIVE_INFINITY
                    var bestC = 0
                    var bestR = 0
                    for (c in 1..gTarget) {
                        for (r in 1..(gTarget / c)) {
                            val ar = (a * r) / c
                            if (ar < 0.5 || ar > 2.0) continue
                            val cells = c * r
                            val logAbs = abs(ln(ar))
                            val better = cells > bestCells ||
                                (cells == bestCells && (logAbs < bestLog || (logAbs == bestLog && c > bestC)))
                            if (better) {
                                bestCells = cells
                                bestLog = logAbs
                                bestC = c
                                bestR = r
                            }
                        }
                    }
                    assertEquals("oracle mismatch P=$p $frame $density", MosaicGrid(bestC, bestR), grid)
                    cases++
                }
            }
        }
        assertEquals(997 * 4 * 3, cases)
    }

    // ------------------------------------------------------------------------------------------------ AC-F08

    @Test
    fun f08_wallGrid_geometryInvariantsForAllContractSizes() {
        val sizes = listOf(1, 2, 3, 4, 5, 7, 8, 31, 32, 33, 100, 999, 1000)
        val frames = FrameRatio.values()
        val spacings = WallSpacing.values()
        var cases = 0
        for (v in sizes) {
            val photos = List(v) { i -> PhotoRef("p%04d".format(i), 300 + (i * 37) % 1700, 400 + (i * 53) % 1300) }
            for (frame in frames) {
                val a = frameAspect(frame)
                val aDouble = frame.widthRatio.toDouble() / frame.heightRatio.toDouble()
                for (spacing in spacings) {
                    val plan = WallGridPlanner.plan("proj", frame, spacing, BackgroundPreset.PAPER_WHITE, photos, null)
                    val tag = "V=$v $frame $spacing"
                    assertEquals(tag, ProjectMode.WALL, plan.mode)
                    assertEquals(tag, a, plan.canvasAspect, 1e-6f)
                    assertEquals(tag, v, plan.cellCount)
                    assertEquals(tag, v + 1, plan.ops.size)

                    // Row count and distribution from the contract formula (contract section 5.1: `a` is a Float,
                    // so sqrt(V.toDouble() / a) is evaluated with the Float-rounded aspect; e.g. V=4 on 16:9
                    // gives sqrt(2.24999993...) = 1.49999997 -> rounds to 1).
                    val r = sqrt(v.toDouble() / a.toDouble()).roundToInt().coerceIn(1, v)
                    val q = v / r
                    val rem = v % r
                    assertEquals("rows $tag", r, plan.gridRows)
                    assertEquals("cols $tag", q + (if (rem > 0) 1 else 0), plan.gridCols)

                    // Background op first, then one photo op per photo.
                    val bg = plan.ops[0]
                    assertNull("bg photoId $tag", bg.photoId)
                    assertNull("bg srcCrop $tag", bg.srcCrop)
                    assertEquals("bg argb $tag", BackgroundPreset.PAPER_WHITE.argb, bg.fillArgb)
                    assertEquals("bg dst $tag", 0f, bg.dst.left, 0f)
                    assertEquals("bg dst $tag", 0f, bg.dst.top, 0f)
                    assertEquals("bg dst $tag", 1f, bg.dst.right, 0f)
                    assertEquals("bg dst $tag", 1f, bg.dst.bottom, 0f)

                    val photoOps = plan.ops.drop(1)
                    val ids = photos.map { it.id }
                    assertEquals("usedPhotoIds size $tag", v, plan.usedPhotoIds.size)
                    assertEquals("usedPhotoIds set $tag", ids.toSet(), plan.usedPhotoIds.toSet())
                    assertEquals("import order when seed=null $tag", ids, plan.usedPhotoIds)
                    assertEquals("op order = usedPhotoIds $tag", plan.usedPhotoIds, photoOps.map { it.photoId })

                    // Independent geometry: every row/column position, equal heights, equal widths in row, margins.
                    val g = spacing.gapFraction * min(a, 1f)
                    val hr = (1f - (r + 1) * g) / r
                    val rects = ArrayList<FloatArray>(v)
                    var index = 0
                    for (i in 0 until r) {
                        val cnt = q + (if (i < rem) 1 else 0)
                        val y = g + i * (hr + g)
                        val wc = (a - (cnt + 1) * g) / cnt
                        for (j in 0 until cnt) {
                            val op = photoOps[index]
                            val dst = op.dst
                            val expectedLeft = (g + j * (wc + g)) / a
                            val expectedRight = (g + j * (wc + g) + wc) / a
                            assertEquals("left $tag i=$i j=$j", expectedLeft, dst.left, 2e-5f)
                            assertEquals("right $tag i=$i j=$j", expectedRight, dst.right, 2e-5f)
                            assertEquals("top $tag i=$i j=$j", y, dst.top, 2e-5f)
                            assertEquals("bottom $tag i=$i j=$j", y + hr, dst.bottom, 2e-5f)
                            assertTrue("dst inside canvas $tag", dst.left >= 0f && dst.top >= 0f && dst.right <= 1f + 1e-6f && dst.bottom <= 1f + 1e-6f)
                            assertEquals("equal row height $tag", hr, dst.bottom - dst.top, 2e-5f)
                            assertEquals("equal column width in row $tag", wc / a, dst.right - dst.left, 2e-5f)

                            val photo = photos[index]
                            val crop = op.srcCrop ?: error("missing crop $tag")
                            assertTrue("crop bounds $tag", crop.left >= 0f && crop.top >= 0f && crop.right <= 1f && crop.bottom <= 1f)
                            assertTrue("crop positive $tag", crop.right > crop.left && crop.bottom > crop.top)
                            val srcPixelAspect = ((crop.right - crop.left) * photo.width) / ((crop.bottom - crop.top) * photo.height)
                            val dstPixelAspect = ((dst.right - dst.left) * a) / (dst.bottom - dst.top)
                            assertTrue(
                                "crop aspect $srcPixelAspect != cell aspect $dstPixelAspect ($tag index=$index)",
                                abs(srcPixelAspect - dstPixelAspect) / dstPixelAspect < 1e-4f,
                            )
                            rects.add(floatArrayOf(dst.left * a, dst.top, dst.right * a, dst.bottom))
                            index++
                        }
                    }
                    assertEquals(tag, v, index)

                    // Pairwise no overlap.
                    for (i in 0 until rects.size) {
                        val x = rects[i]
                        for (j in i + 1 until rects.size) {
                            val y = rects[j]
                            val ox = min(x[2], y[2]) - max(x[0], y[0])
                            val oy = min(x[3], y[3]) - max(x[1], y[1])
                            if (ox > 0f && oy > 0f) {
                                assertTrue("overlap $tag i=$i j=$j area=${ox * oy}", ox * oy < 1e-6f)
                            }
                        }
                    }

                    // Coverage: spacing=0 fills 100% of the canvas; spacing>0 leaves equal outer/inner gaps.
                    if (spacing == WallSpacing.NONE) {
                        val sumArea = rects.sumOf { ((it[2] - it[0]) * (it[3] - it[1])).toDouble() }
                        assertEquals("coverage $tag", aDouble, sumArea, 1e-4)
                        val minLeft = rects.minOf { it[0] }
                        val maxRight = rects.maxOf { it[2] }
                        val minTop = rects.minOf { it[1] }
                        val maxBottom = rects.maxOf { it[3] }
                        assertEquals("full width $tag", 0f, minLeft, 1e-5f)
                        assertEquals("full width $tag", a, maxRight, 1e-5f)
                        assertEquals("full height $tag", 0f, minTop, 1e-5f)
                        assertEquals("full height $tag", 1f, maxBottom, 1e-5f)
                    } else {
                        val first = photoOps.first().dst
                        val last = photoOps.last().dst
                        assertEquals("top margin $tag", g, first.top, 2e-5f)
                        assertEquals("bottom margin $tag", 1f - g, last.bottom, 2e-5f)
                        assertEquals("left margin $tag", g / a, first.left, 2e-5f)
                        assertEquals("right margin $tag", 1f - g / a, last.right, 2e-5f)
                        assertTrue("gaps positive $tag", hr > 0f)
                    }

                    // Determinism: same input -> identical plan.
                    assertEquals(tag, plan, WallGridPlanner.plan("proj", frame, spacing, BackgroundPreset.PAPER_WHITE, photos, null))
                    cases++
                }
            }
        }
        assertEquals(sizes.size * frames.size * spacings.size, cases)
    }

    @Test
    fun f08_wallGrid_shuffleSeedIsDeterministicAndPermutes() {
        val photos = List(200) { i -> PhotoRef("id$i", 640 + i, 480 + (i % 17)) }
        val first = WallGridPlanner.plan("p", FrameRatio.SQUARE, WallSpacing.STANDARD, BackgroundPreset.PAPER_WHITE, photos, 123456789L)
        val second = WallGridPlanner.plan("p", FrameRatio.SQUARE, WallSpacing.STANDARD, BackgroundPreset.PAPER_WHITE, photos, 123456789L)
        val other = WallGridPlanner.plan("p", FrameRatio.SQUARE, WallSpacing.STANDARD, BackgroundPreset.PAPER_WHITE, photos, 987654321L)
        assertEquals("same seed must be deterministic", first, second)
        assertEquals("seed must permute all photos exactly once", photos.map { it.id }.toSet(), first.usedPhotoIds.toSet())
        assertEquals(200, first.usedPhotoIds.size)
        assertEquals("ordered() must equal plan order", WallGridPlanner.ordered(photos, 123456789L).map { it.id }, first.usedPhotoIds)
        assertNotEquals("different seeds should differ for 200 photos", first.usedPhotoIds, other.usedPhotoIds)
        assertNotEquals("different seeds should differ in hash", first.layoutHash, other.layoutHash)
        // Background colour changes geometry-independent hash.
        val beige = WallGridPlanner.plan("p", FrameRatio.SQUARE, WallSpacing.STANDARD, BackgroundPreset.WARM_BEIGE, photos, 123456789L)
        assertNotEquals("background must affect layoutHash", first.layoutHash, beige.layoutHash)
        assertEquals("background must not change ops order", first.usedPhotoIds, beige.usedPhotoIds)
    }

    // ------------------------------------------------------------------------------------------------ AC-F09

    @Test
    fun f09_colorMath_matchesIndependentReferenceVectors() {
        // Reference values computed independently with the standard sRGB (D65) -> CIELAB formula.
        data class V(val rgb: Int, val l: Double, val a: Double, val b: Double)
        val vectors = listOf(
            V(0x000000, 0.0000, 0.0000, 0.0000),
            V(0xFFFFFF, 100.0000, 0.0000, 0.0000),
            V(0xFF0000, 53.2408, 80.0925, 67.2032),
            V(0x00FF00, 87.7347, -86.1827, 83.1793),
            V(0x0000FF, 32.2970, 79.1875, -107.8602),
            V(0x808080, 53.5850, 0.0000, 0.0000),
            V(0x6496C8, 60.5072, -2.7871, -30.9306),
        )
        for (v in vectors) {
            val r = (v.rgb shr 16) and 0xFF
            val g = (v.rgb shr 8) and 0xFF
            val b = v.rgb and 0xFF
            val lab = ColorMath.srgbToLab(r, g, b)
            val tag = "#%06X".format(v.rgb)
            assertTrue("L $tag ${lab.l} vs ${v.l}", abs(lab.l - v.l) < 1e-3)
            assertTrue("a $tag ${lab.a} vs ${v.a}", abs(lab.a - v.a) < 1e-3)
            assertTrue("b $tag ${lab.b} vs ${v.b}", abs(lab.b - v.b) < 1e-3)
            val viaArgb = ColorMath.argbToLab((0xFF shl 24) or v.rgb)
            assertEquals("argbToLab L $tag", lab.l, viaArgb.l, 0f)
            assertEquals("argbToLab a $tag", lab.a, viaArgb.a, 0f)
            assertEquals("argbToLab b $tag", lab.b, viaArgb.b, 0f)
            // Alpha is ignored.
            val viaTransparent = ColorMath.argbToLab(v.rgb)
            assertEquals(lab, viaTransparent)
        }
        val samples = vectors.map { ColorMath.srgbToLab((it.rgb shr 16) and 0xFF, (it.rgb shr 8) and 0xFF, it.rgb and 0xFF) }
        for (x in samples) {
            assertEquals("same colour distance is zero", 0.0, deltaE76(x, x), 0.0)
            for (y in samples) {
                val d = deltaE76(x, y)
                assertTrue("distance non-negative", d >= 0.0)
                assertEquals("distance symmetric", d, deltaE76(y, x), 0.0)
            }
        }
    }

    @Test
    fun f09_matcher_greedyExpectedAssignmentAndTieBreaks() {
        // Hand-crafted greedy sample: nearest tile per cell, unique.
        val targets = listOf(LabColor(50f, 0f, 0f), LabColor(80f, 0f, 0f))
        val tiles = listOf(
            "gray" to LabColor(60f, 0f, 0f),
            "dark" to LabColor(51f, 0f, 0f),
            "light" to LabColor(79f, 0f, 0f),
        )
        assertArrayEquals(intArrayOf(1, 2), MosaicMatcher.assign(targets, tiles))

        // Greedy collision: cell 0 and cell 1 both prefer tile 0 by the same distance.
        // Global ordering (distance, cell asc, tile asc) gives cell 0 -> tile 0, then cell 1 -> tile 1.
        val collision = MosaicMatcher.assignColors(
            listOf(LabColor(0f, 0f, 0f), LabColor(2f, 0f, 0f)),
            listOf(LabColor(1f, 0f, 0f), LabColor(100f, 0f, 0f)),
        )
        assertArrayEquals(intArrayOf(0, 1), collision)

        // Equal distance to two different tiles: lower candidate index wins the tie.
        val tieByTileIndex = MosaicMatcher.assignColors(
            listOf(LabColor(0f, 0f, 0f), LabColor(100f, 0f, 0f)),
            listOf(LabColor(5f, 0f, 0f), LabColor(-5f, 0f, 0f)),
        )
        assertArrayEquals(intArrayOf(0, 1), tieByTileIndex)

        // Identical targets and identical tile colours: cell index then tile index order.
        val allEqual = MosaicMatcher.assignColors(
            listOf(LabColor(5f, 0f, 0f), LabColor(5f, 0f, 0f)),
            listOf(LabColor(5f, 0f, 0f), LabColor(5f, 0f, 0f)),
        )
        assertArrayEquals(intArrayOf(0, 1), allEqual)

        // Candidate order is the tie-break/identity key: the chosen index always points at the chosen colour.
        val ordered = MosaicMatcher.assignColors(
            listOf(LabColor(0f, 0f, 0f), LabColor(100f, 0f, 0f)),
            listOf(LabColor(5f, 0f, 0f), LabColor(50f, 0f, 0f)),
        )
        assertArrayEquals("target 0 picks the near tile at index 0, target 100 the far tile at index 1", intArrayOf(0, 1), ordered)
        val swapped = MosaicMatcher.assignColors(
            listOf(LabColor(0f, 0f, 0f), LabColor(100f, 0f, 0f)),
            listOf(LabColor(50f, 0f, 0f), LabColor(5f, 0f, 0f)),
        )
        assertArrayEquals("swapping candidate colours swaps the chosen indices", intArrayOf(1, 0), swapped)
    }

    @Test
    fun f09_matcher_isCompleteUniqueAndDeterministicAcrossSizes() {
        val rng = Random(20270102L)
        val cases = listOf(1 to 1, 1 to 5, 2 to 2, 3 to 3, 4 to 5, 5 to 10, 10 to 10, 50 to 57, 120 to 120)
        for ((g, p) in cases) {
            val targets = List(g) { LabColor(rng.nextFloat() * 100f, rng.nextFloat() * 200f - 100f, rng.nextFloat() * 200f - 100f) }
            val tiles = List(p) { "t$it" to LabColor(rng.nextFloat() * 100f, rng.nextFloat() * 200f - 100f, rng.nextFloat() * 200f - 100f) }
            val first = MosaicMatcher.assign(targets, tiles)
            val second = MosaicMatcher.assign(targets, tiles)
            assertEquals("G=$g P=$p assignment size", g, first.size)
            assertArrayEquals("G=$g P=$p deterministic", first, second)
            val used = HashSet<Int>()
            for (value in first) {
                assertTrue("G=$g P=$p index $value out of range", value in 0 until p)
                assertTrue("G=$g P=$p tile $value reused", used.add(value))
            }
            assertEquals("G=$g P=$p all cells assigned distinct tiles", g, used.size)
            if (g == p) assertEquals("G=P must be a permutation", p, used.size)
        }
    }

    @Test
    fun f09_matcher_worstCase999x999CompletesOnJvm() {
        val rng = Random(999L)
        val targets = List(999) { LabColor(rng.nextFloat() * 100f, rng.nextFloat() * 200f - 100f, rng.nextFloat() * 200f - 100f) }
        val tiles = List(999) { "t$it" to LabColor(rng.nextFloat() * 100f, rng.nextFloat() * 200f - 100f, rng.nextFloat() * 200f - 100f) }
        val started = System.nanoTime()
        val assignment = MosaicMatcher.assign(targets, tiles)
        val elapsedMs = (System.nanoTime() - started) / 1_000_000.0
        assertEquals(999, assignment.size)
        assertEquals(999, assignment.toSet().size)
        assertTrue("every assigned tile in range", assignment.all { it in 0 until 999 })
        // Generous sanity ceiling only; this is a JVM algorithm measurement, not a device performance claim.
        assertTrue("999x999 assignment took ${elapsedMs}ms", elapsedMs < 30_000.0)
    }

    @Test
    fun f09_f10_signaturesAndSamplingFollowContract() {
        // tileSignature = arithmetic mean Lab over every pixel.
        val pixels = object : PixelSource {
            override val width: Int = 4
            override val height: Int = 2
            private val colors = intArrayOf(
                0xFFFF0000.toInt(), 0xFF00FF00.toInt(), 0xFF0000FF.toInt(), 0xFFFFFFFF.toInt(),
                0xFF000000.toInt(), 0xFF808080.toInt(), 0xFF6496C8.toInt(), 0xFFFF8800.toInt(),
            )
            override fun argbAt(x: Int, y: Int): Int = colors[y * width + x]
        }
        var l = 0.0
        var a = 0.0
        var b = 0.0
        for (y in 0 until pixels.height) for (x in 0 until pixels.width) {
            val lab = ColorMath.argbToLab(pixels.argbAt(x, y))
            l += lab.l
            a += lab.a
            b += lab.b
        }
        val n = (pixels.width * pixels.height).toDouble()
        val signature = MosaicSignatures.tileSignature(pixels)
        assertTrue(abs(signature.l - (l / n).toFloat()) < 1e-3f)
        assertTrue(abs(signature.a - (a / n).toFloat()) < 1e-3f)
        assertTrue(abs(signature.b - (b / n).toFloat()) < 1e-3f)

        // mainCellTargets: G entries row-major, equal to independent sampling of each cell region.
        val w = 64
        val h = 48
        val gradient = object : PixelSource {
            override val width: Int = w
            override val height: Int = h
            override fun argbAt(x: Int, y: Int): Int {
                val r = (x * 255) / (w - 1)
                val g = (y * 255) / (h - 1)
                val bl = ((x + y) * 255) / (w + h - 2)
                return (0xFF shl 24) or (r shl 16) or (g shl 8) or bl
            }
        }
        for ((cols, rows, aspect, fx, fy) in listOf(
            listOf(2, 1, 1f, 0.5f, 0.5f),
            listOf(3, 2, 1f, 0f, 1f),
            listOf(5, 3, 16f / 9f, 1f, 0f),
            listOf(1, 1, 0.75f, 0.25f, 0.75f),
        )) {
            val c = cols as Int
            val r = rows as Int
            val canvasAspect = aspect as Float
            val focalX = fx as Float
            val focalY = fy as Float
            val actual = MosaicSignatures.mainCellTargets(gradient, canvasAspect, focalX, focalY, c, r)
            assertEquals("G entries", c * r, actual.size)
            val crop = CropMath.mainCoverCrop(w, h, canvasAspect, focalX, focalY)
            var index = 0
            for (row in 0 until r) {
                for (col in 0 until c) {
                    val region = CropMath.cellRegion(crop, col, row, c, r)
                    val points = CropMath.samplePoints(region, w, h)
                    assertTrue("at most 256 samples", points.size <= 256)
                    assertTrue("at least one sample", points.isNotEmpty())
                    assertTrue("samples in bounds", points.all { it.x in 0 until w && it.y in 0 until h })
                    var sl = 0.0
                    var sa = 0.0
                    var sb = 0.0
                    for (pt in points) {
                        val lab = ColorMath.argbToLab(gradient.argbAt(pt.x, pt.y))
                        sl += lab.l
                        sa += lab.a
                        sb += lab.b
                    }
                    val expected = LabColor((sl / points.size).toFloat(), (sa / points.size).toFloat(), (sb / points.size).toFloat())
                    val got = actual[index]
                    assertTrue("target L mismatch index=$index", abs(got.l - expected.l) < 1e-3f)
                    assertTrue("target a mismatch index=$index", abs(got.a - expected.a) < 1e-3f)
                    assertTrue("target b mismatch index=$index", abs(got.b - expected.b) < 1e-3f)
                    index++
                }
            }
            assertEquals("row-major", actual, MosaicSignatures.mainCellTargets(gradient, canvasAspect, focalX, focalY, c, r))
        }
    }

    // ------------------------------------------------------------------------------------------------ AC-F10

    @Test
    fun f10_coverCenteredCropsAreCentredAndPreserveCellAspect() {
        // Wide photo into square cell: crop horizontally centred.
        val wide = CropMath.coverCentered(4000, 3000, 1f)
        assertEquals(0.125f, wide.left, 1e-6f)
        assertEquals(0.875f, wide.right, 1e-6f)
        assertEquals(0f, wide.top, 0f)
        assertEquals(1f, wide.bottom, 0f)
        // Tall photo into square cell: crop vertically centred.
        val tall = CropMath.coverCentered(3000, 4000, 1f)
        assertEquals(0f, tall.left, 0f)
        assertEquals(1f, tall.right, 0f)
        assertEquals(0.125f, tall.top, 1e-6f)
        assertEquals(0.875f, tall.bottom, 1e-6f)
        // Square photo into 16:9 cell: crop vertically.
        val squareIntoWide = CropMath.coverCentered(1000, 1000, 16f / 9f)
        assertEquals(0f, squareIntoWide.left, 0f)
        assertEquals(1f, squareIntoWide.right, 0f)
        assertEquals((1f - 9f / 16f) / 2f, squareIntoWide.top, 1e-6f)
        assertEquals(1f - (1f - 9f / 16f) / 2f, squareIntoWide.bottom, 1e-6f)

        // General property across mixed orientations and cell aspects.
        val cases = listOf(
            Triple(4000, 3000, 1f), Triple(3000, 4000, 1f), Triple(4000, 3000, 16f / 9f),
            Triple(3000, 4000, 16f / 9f), Triple(1920, 1080, 0.75f), Triple(1080, 1920, 0.8f),
            Triple(2048, 2048, 4f / 5f), Triple(2048, 1536, 4f / 5f), Triple(100, 700, 1.7777778f),
        )
        for ((pw, ph, cellAspect) in cases) {
            val crop = CropMath.coverCentered(pw, ph, cellAspect)
            val tag = "${pw}x$ph into $cellAspect"
            assertTrue("bounds $tag", crop.left >= 0f && crop.top >= 0f && crop.right <= 1f && crop.bottom <= 1f)
            val srcAspect = ((crop.right - crop.left) * pw) / ((crop.bottom - crop.top) * ph)
            assertTrue("aspect $tag src=$srcAspect cell=$cellAspect", abs(srcAspect - cellAspect) / cellAspect < 1e-5f)
            // Centred: both side margins equal, and at least one dimension is fully used.
            assertEquals("centred horizontally $tag", crop.left, 1f - crop.right, 1e-6f)
            assertEquals("centred vertically $tag", crop.top, 1f - crop.bottom, 1e-6f)
            val fullWidth = abs(crop.left) < 1e-6f && abs(crop.right - 1f) < 1e-6f
            val fullHeight = abs(crop.top) < 1e-6f && abs(crop.bottom - 1f) < 1e-6f
            assertTrue("minimal crop must touch both sides on one axis $tag", fullWidth || fullHeight)
        }
    }

    @Test
    fun f10_mainCoverCropRespectsFocalPointsBoundsAspectAndMinimalArea() {
        // Wide source 4000x3000 on a square canvas: crop is 3000x3000; focal x slides it 0..1000, y cannot move.
        val fxs = listOf(0f, 0.25f, 0.5f, 0.75f, 1f)
        for (fx in fxs) {
            for (fy in listOf(0f, 0.5f, 1f)) {
                val c = CropMath.mainCoverCrop(4000, 3000, 1f, fx, fy)
                assertEquals("cropW", 3000f, c.cropW, 1e-3f)
                assertEquals("cropH", 3000f, c.cropH, 1e-3f)
                assertEquals("x0 follows focal", (4000f - 3000f) * fx, c.x0, 1e-2f)
                assertEquals("y0 pinned (no vertical slack)", 0f, c.y0, 1e-3f)
                assertTrue("within source", c.x0 >= 0f && c.y0 >= 0f && c.x0 + c.cropW <= 4000f + 1e-2f && c.y0 + c.cropH <= 3000f + 1e-2f)
            }
        }
        assertEquals(0f, CropMath.mainCoverCrop(4000, 3000, 1f, 0f, 0.5f).x0, 1e-3f)
        assertEquals(500f, CropMath.mainCoverCrop(4000, 3000, 1f, 0.5f, 0.5f).x0, 1e-2f)
        assertEquals(1000f, CropMath.mainCoverCrop(4000, 3000, 1f, 1f, 0.5f).x0, 1e-2f)

        // Tall source 3000x4000 on a 16:9 canvas: cropW = 3000, cropH = 3000 / (16/9) = 1687.5; focal y slides.
        val canvas = 16f / 9f
        val expectedH = 3000f / canvas
        for (fy in listOf(0f, 0.5f, 1f)) {
            val c = CropMath.mainCoverCrop(3000, 4000, canvas, 0.5f, fy)
            assertEquals(3000f, c.cropW, 1e-2f)
            assertEquals(expectedH, c.cropH, 1e-1f)
            assertEquals(0f, c.x0, 1e-3f)
            assertEquals((4000f - expectedH) * fy, c.y0, 1e-1f)
            val aspect = c.cropW / c.cropH
            assertTrue("aspect equals canvas: $aspect vs $canvas", abs(aspect - canvas) < 1e-4f)
            assertTrue("within source", c.x0 >= 0f && c.y0 >= 0f && c.x0 + c.cropW <= 3000f + 1e-2f && c.y0 + c.cropH <= 4000f + 1e-2f)
            // Minimal sufficient area: at least one crop dimension equals the source dimension.
            val fullW = abs(c.cropW - 3000f) < 1e-2f
            val fullH = abs(c.cropH - 4000f) < 1e-2f
            assertTrue("minimal cover crop must touch two source edges", fullW || fullH)
        }
        // Out-of-range focal values are clamped to the source.
        val clamped = CropMath.mainCoverCrop(4000, 3000, 1f, -3f, 9f)
        assertEquals(0f, clamped.x0, 1e-3f)
        assertEquals(0f, clamped.y0, 1e-3f)
        val clampedHigh = CropMath.mainCoverCrop(4000, 3000, 1f, 9f, -3f)
        assertEquals(1000f, clampedHigh.x0, 1e-2f)
        assertEquals(0f, clampedHigh.y0, 1e-3f)
    }

    @Test
    fun f10_cellRegionsPartitionTheCropAndSamplingStaysBounded() {
        val crop = CropMath.mainCoverCrop(4000, 3000, 1f, 0.5f, 0.5f)
        val cols = 3
        val rows = 2
        val first = CropMath.cellRegion(crop, 0, 0, cols, rows)
        val last = CropMath.cellRegion(crop, cols - 1, rows - 1, cols, rows)
        assertEquals(crop.x0, first.left, 1e-4f)
        assertEquals(crop.y0, first.top, 1e-4f)
        assertEquals(crop.x0 + crop.cropW, last.right, 1e-3f)
        assertEquals(crop.y0 + crop.cropH, last.bottom, 1e-3f)
        // Neighbouring cells share an edge exactly; row-major cell area sums to the crop area.
        var area = 0.0
        for (row in 0 until rows) for (col in 0 until cols) {
            val r = CropMath.cellRegion(crop, col, row, cols, rows)
            area += (r.right - r.left) * (r.bottom - r.top)
            if (col + 1 < cols) {
                val right = CropMath.cellRegion(crop, col + 1, row, cols, rows)
                assertEquals(r.right, right.left, 1e-3f)
            }
            if (row + 1 < rows) {
                val below = CropMath.cellRegion(crop, col, row + 1, cols, rows)
                assertEquals(r.bottom, below.top, 1e-3f)
            }
        }
        assertEquals(crop.cropW.toDouble() * crop.cropH.toDouble(), area, 1.0)

        // Small region: every pixel in [floor(left), ceil(right)) x [floor(top), ceil(bottom)) is sampled.
        val small = CropMath.SourceRegion(left = 2.4f, top = 3.2f, right = 6.1f, bottom = 5.0f)
        val pts = CropMath.samplePoints(small, 100, 100)
        assertEquals("floor(2.4)=2..ceil(6.1)=7 and floor(3.2)=3..ceil(5.0)=5", 5 * 2, pts.size)
        assertEquals((2..6).toList(), pts.map { it.x }.distinct().sorted())
        assertEquals((3..4).toList(), pts.map { it.y }.distinct().sorted())

        // Large region: exactly 16x16=256 samples, all inside the region pixel bounds, deterministic.
        val large = CropMath.SourceRegion(left = 10f, top = 20f, right = 1810f, bottom = 1220f)
        val big = CropMath.samplePoints(large, 2048, 1536)
        assertEquals(256, big.size)
        assertTrue(big.all { it.x in 10..1809 && it.y in 20..1219 })
        assertEquals(big, CropMath.samplePoints(large, 2048, 1536))
        // Degenerate zero-size region still yields at least one in-bounds sample.
        val zero = CropMath.samplePoints(CropMath.SourceRegion(5f, 5f, 5f, 5f), 100, 100)
        assertTrue(zero.isNotEmpty())
        assertTrue(zero.all { it.x == 5 && it.y == 5 })
    }

    // ------------------------------------------------------------------------------------------------ AC-F16

    @Test
    fun f16_renderPlanBuilder_buildsWallAndMosaicPlansFromSharedEngine() {
        val refs = List(8) { i -> PhotoRef("w$i", 1200 + i * 13, 900 + i * 7) }
        val wall = RenderPlanBuilder.wall("proj", FrameRatio.LANDSCAPE_16_9, WallSpacing.STANDARD, BackgroundPreset.WARM_BEIGE, refs, 424242L)
        assertEquals(
            "RenderPlanBuilder.wall must delegate to WallGridPlanner.plan",
            WallGridPlanner.plan("proj", FrameRatio.LANDSCAPE_16_9, WallSpacing.STANDARD, BackgroundPreset.WARM_BEIGE, refs, 424242L),
            wall,
        )
        assertEquals(ProjectMode.WALL, wall.mode)
        assertEquals(8, wall.cellCount)

        val main = PhotoRef("main", 1200, 900)
        val candidates = List(6) { i -> PhotoRef("c$i", 800 + i * 10, 600 + i * 5) }
        val grid = MosaicGridPlanner.plan(candidates.size, FrameRatio.SQUARE, Density.FULL)
        val targets = List(grid.cells) { i -> LabColor(20f + i * 10f, 0f, 0f) }
        val tiles = candidates.mapIndexed { i, ref -> ref.id to LabColor(20f + i * 10f, 0f, 0f) }
        val plan = RenderPlanBuilder.mosaic("proj", FrameRatio.SQUARE, Density.FULL, main, 0.5f, 0.5f, candidates, targets, tiles)
        assertEquals(ProjectMode.MOSAIC, plan.mode)
        assertEquals(grid.cols, plan.gridCols)
        assertEquals(grid.rows, plan.gridRows)
        assertEquals(grid.cells, plan.cellCount)
        assertEquals(grid.cells + 1, plan.ops.size)
        // First op is the full-canvas paper-white fill; remaining ops are row-major cells.
        assertEquals(BackgroundPreset.PAPER_WHITE.argb, plan.ops[0].fillArgb)
        assertNull(plan.ops[0].photoId)
        assertEquals(grid.cells, plan.usedPhotoIds.size)
        assertEquals(grid.cells, plan.usedPhotoIds.toSet().size)
        assertTrue("main photo is a target source, never a material cell", main.id !in plan.usedPhotoIds)
        for (i in 0 until grid.cells) {
            val op = plan.ops[i + 1]
            val row = i / grid.cols
            val col = i % grid.cols
            val dst = op.dst
            assertEquals("cell left i=$i", col.toFloat() / grid.cols, dst.left, 1e-6f)
            assertEquals("cell top i=$i", row.toFloat() / grid.rows, dst.top, 1e-6f)
            assertEquals("cell right i=$i", (col + 1).toFloat() / grid.cols, dst.right, 1e-6f)
            assertEquals("cell bottom i=$i", (row + 1).toFloat() / grid.rows, dst.bottom, 1e-6f)
            assertEquals("op id follows usedPhotoIds i=$i", plan.usedPhotoIds[i], op.photoId)
            assertNull(op.fillArgb)
            assertTrue("photo op has crop", op.srcCrop != null)
        }
        // Deterministic for identical inputs.
        val again = RenderPlanBuilder.mosaic("proj", FrameRatio.SQUARE, Density.FULL, main, 0.5f, 0.5f, candidates, targets, tiles)
        assertEquals(plan, again)
        // Focal changes must change the layout fingerprint (new generation -> new plan identity).
        val moved = RenderPlanBuilder.mosaic("proj", FrameRatio.SQUARE, Density.FULL, main, 0.25f, 0.75f, candidates, targets, tiles)
        assertNotEquals("focal must affect layoutHash", plan.layoutHash, moved.layoutHash)
        // Different assignment yields a different hash.
        val reversed = MosaicMatcher.assignColors(targets, candidates.mapIndexed { i, ref -> ref.id to LabColor(20f + i * 10f, 0f, 0f) }.map { it.second }.reversed())
        val reversedPlan = RenderPlanBuilder.mosaicWithAssignment("proj", FrameRatio.SQUARE, Density.FULL, main, 0.5f, 0.5f, candidates, reversed)
        assertNotEquals("assignment must affect layoutHash", plan.layoutHash, reversedPlan.layoutHash)
        assertEquals("hash is 64 lowercase hex chars", true, plan.layoutHash.matches(Regex("^[0-9a-f]{64}$")))
        assertEquals("hash is 64 lowercase hex chars", true, wall.layoutHash.matches(Regex("^[0-9a-f]{64}$")))
    }
}
