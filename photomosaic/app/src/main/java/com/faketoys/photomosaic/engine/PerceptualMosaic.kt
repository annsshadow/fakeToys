package com.faketoys.photomosaic.engine

import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.ColorGrade
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.DrawOp
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.NormRect
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.RenderPlan
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToInt
import kotlin.math.sqrt

/**
 * Appearance of a normalised photo region: mean colour, 3x3 spatial colour layout, luminance texture
 * strength and mean sRGB channel values (all channels normalised to [0,1]).
 */
data class RegionAppearance(
    val mean: LabColor,
    val blocks: List<LabColor>,
    val detail: Float,
    val meanRed: Float,
    val meanGreen: Float,
    val meanBlue: Float,
)

data class PerceptualGrid(val cols: Int, val rows: Int) {
    val cells: Int get() = cols * rows
}

/** Per-cell material index and optional colour transfer. */
class PerceptualAssignment(
    val tileIndices: IntArray,
    val grades: List<ColorGrade?>,
)

/**
 * Structure-aware mosaic engine. Unlike the frozen v1 greedy mean-Lab matcher, it:
 *  - uses a denser grid than the material count (up to 40x40 = 1600 cells),
 *  - compares 3x3 spatial colour blocks plus luminance detail, not only one average colour,
 *  - reuses materials in a balanced way and discourages identical neighbours,
 *  - computes a per-cell colour transfer so each tile's mean approaches its target region.
 *
 * Pure Kotlin and deterministic; all image decoding stays outside this file.
 */
object PerceptualMosaic {
    const val MAX_SIDE = 40
    const val MAX_CELLS = MAX_SIDE * MAX_SIDE
    private const val BLOCKS = 3
    private const val BLOCK_TILE = 4
    private const val REUSE_PENALTY = 4.5f
    private const val ADJACENCY_PENALTY = 10.0f
    private const val MIN_GAIN = 0.35f
    private const val MAX_GAIN = 0.94f

    /** Grid grows with material count and density, independent of the old G <= P restriction. */
    fun planGrid(candidateCount: Int, frame: FrameRatio, density: Density): PerceptualGrid {
        require(candidateCount >= 1) { "candidateCount must be >= 1" }
        val (factor, maxSide) = when (density) {
            Density.LOW -> 0.75 to 24
            Density.MEDIUM -> 1.20 to 32
            Density.FULL -> 1.80 to MAX_SIDE
        }
        val side = ceil(sqrt(candidateCount.toDouble()) * factor).toInt().coerceIn(2, maxSide)
        val target = side * side
        val aspect = frame.widthRatio.toDouble() / frame.heightRatio.toDouble()
        var cols = sqrt(target * aspect).roundToInt().coerceAtLeast(2)
        var rows = (target.toDouble() / cols).roundToInt().coerceAtLeast(2)
        while (cols * rows > MAX_CELLS) rows--
        return PerceptualGrid(cols, rows)
    }

    /** Extract mean colour, 3x3 layout and luminance detail for every main-photo cell, row-major. */
    fun targetCells(
        source: PixelSource,
        canvasAspect: Float,
        focalX: Float,
        focalY: Float,
        cols: Int,
        rows: Int,
    ): List<RegionAppearance> {
        require(source.width > 0 && source.height > 0) { "source must not be empty" }
        require(cols > 0 && rows > 0) { "grid must be positive" }
        val crop = CropMath.mainCoverCrop(source.width, source.height, canvasAspect, focalX, focalY)
        val out = ArrayList<RegionAppearance>(cols * rows)
        for (row in 0 until rows) {
            for (col in 0 until cols) {
                val region = CropMath.cellRegion(crop, col, row, cols, rows)
                out.add(appearanceOfRegion(source, region.left, region.top, region.right, region.bottom))
            }
        }
        return out
    }

    /**
     * Extract a candidate's appearance inside the cover crop it will occupy on the mosaic grid.
     * [source] is the whole photo (normally a small exact decode); [photoWidth]/[photoHeight] are oriented pixels.
     */
    fun tileAppearance(
        source: PixelSource,
        photoWidth: Int,
        photoHeight: Int,
        cellAspect: Float,
    ): RegionAppearance {
        require(source.width > 0 && source.height > 0) { "source must not be empty" }
        val crop = CropMath.coverCentered(photoWidth, photoHeight, cellAspect)
        return appearanceOfRegion(
            source,
            crop.left * source.width,
            crop.top * source.height,
            crop.right * source.width,
            crop.bottom * source.height,
        )
    }

    private fun appearanceOfRegion(
        source: PixelSource,
        left: Float,
        top: Float,
        right: Float,
        bottom: Float,
    ): RegionAppearance {
        val blocks = ArrayList<LabColor>(BLOCKS * BLOCKS)
        var detailSum = 0.0
        var rSum = 0.0
        var gSum = 0.0
        var bSum = 0.0
        var nTotal = 0
        val bw = (right - left) / BLOCKS
        val bh = (bottom - top) / BLOCKS
        for (by in 0 until BLOCKS) {
            for (bx in 0 until BLOCKS) {
                val region = CropMath.SourceRegion(
                    left = left + bx * bw,
                    top = top + by * bh,
                    right = left + (bx + 1) * bw,
                    bottom = top + (by + 1) * bh,
                )
                val points = CropMath.samplePoints(region, source.width, source.height, tile = BLOCK_TILE)
                var l = 0.0
                var a = 0.0
                var bb = 0.0
                var l2 = 0.0
                for (p in points) {
                    val argb = source.argbAt(p.x, p.y)
                    val lab = ColorMath.argbToLab(argb)
                    l += lab.l
                    a += lab.a
                    bb += lab.b
                    l2 += lab.l.toDouble() * lab.l.toDouble()
                    rSum += ((argb shr 16) and 0xFF) / 255.0
                    gSum += ((argb shr 8) and 0xFF) / 255.0
                    bSum += (argb and 0xFF) / 255.0
                    nTotal++
                }
                val n = points.size.toDouble().coerceAtLeast(1.0)
                val meanL = l / n
                val variance = (l2 / n - meanL * meanL).coerceAtLeast(0.0)
                detailSum += variance
                blocks.add(LabColor((l / n).toFloat(), (a / n).toFloat(), (bb / n).toFloat()))
            }
        }
        val blockCount = blocks.size
        var ml = 0.0
        var ma = 0.0
        var mb = 0.0
        for (c in blocks) {
            ml += c.l
            ma += c.a
            mb += c.b
        }
        val nt = nTotal.coerceAtLeast(1).toDouble()
        return RegionAppearance(
            mean = LabColor((ml / blockCount).toFloat(), (ma / blockCount).toFloat(), (mb / blockCount).toFloat()),
            blocks = blocks,
            detail = sqrt(detailSum / blockCount).toFloat(),
            meanRed = (rSum / nt).toFloat(),
            meanGreen = (gSum / nt).toFloat(),
            meanBlue = (bSum / nt).toFloat(),
        )
    }

    /**
     * Balanced structure-aware assignment. Every material is used at least once when cells >= materials;
     * extra cells reuse materials with a usage penalty, and local passes avoid equal neighbours.
     */
    fun assign(targets: List<RegionAppearance>, tiles: List<RegionAppearance>): PerceptualAssignment {
        val approxCols = sqrt(targets.size.toDouble()).roundToInt().coerceAtLeast(1)
        return assignInternal(targets, tiles, approxCols)
    }

    /** Assign using the exact grid columns so adjacency uses real neighbours. */
    fun assignForGrid(
        targets: List<RegionAppearance>,
        tiles: List<RegionAppearance>,
        grid: PerceptualGrid,
    ): PerceptualAssignment {
        require(grid.cells == targets.size) { "targets must match grid cells" }
        return assignInternal(targets, tiles, grid.cols)
    }

    private fun assignInternal(
        targets: List<RegionAppearance>,
        tiles: List<RegionAppearance>,
        cols: Int,
    ): PerceptualAssignment {
        val g = targets.size
        val p = tiles.size
        require(p >= 1) { "at least one material is required" }
        require(g >= 1) { "at least one target cell is required" }
        val dist = FloatArray(g * p)
        for (i in 0 until g) {
            val base = i * p
            for (j in 0 until p) {
                dist[base + j] = distance(targets[i], tiles[j])
            }
        }
        val usage = IntArray(p)
        val assignment = IntArray(g) { -1 }
        val requireAll = g >= p
        // Initial pass: when G >= P, the first P cells each take their best still-unused material.
        // This guarantees every material appears without a G*P boxed sort.
        for (i in 0 until g) {
            var best = -1
            var bestScore = Float.POSITIVE_INFINITY
            val base = i * p
            for (j in 0 until p) {
                if (requireAll && i < p && usage[j] > 0) continue
                var score = dist[base + j] + usage[j] * REUSE_PENALTY
                val col = i % cols
                if (col > 0 && assignment[i - 1] == j) score += ADJACENCY_PENALTY
                if (i >= cols && assignment[i - cols] == j) score += ADJACENCY_PENALTY
                if (score < bestScore) {
                    bestScore = score
                    best = j
                }
            }
            check(best >= 0) { "matcher failed to assign cell $i" }
            assignment[i] = best
            usage[best]++
        }
        // Refinement: never remove the last occurrence of a material when all must be used.
        repeat(2) {
            for (i in 0 until g) {
                val current = assignment[i]
                if (requireAll && usage[current] <= 1) continue
                usage[current]--
                var best = current
                var bestScore = dist[i * p + current] + usage[current] * REUSE_PENALTY + neighborPenalty(i, current, g, cols, assignment)
                val base = i * p
                for (j in 0 until p) {
                    if (j == current) continue
                    if (requireAll && usage[j] == 0) continue
                    val candidate = dist[base + j] + usage[j] * REUSE_PENALTY + neighborPenalty(i, j, g, cols, assignment)
                    if (candidate < bestScore) {
                        bestScore = candidate
                        best = j
                    }
                }
                assignment[i] = best
                usage[best]++
            }
        }
        val grades = ArrayList<ColorGrade?>(g)
        for (i in 0 until g) {
            grades.add(gradeFor(targets[i], tiles[assignment[i]]))
        }
        return PerceptualAssignment(assignment, grades)
    }

    private fun neighborPenalty(i: Int, j: Int, g: Int, cols: Int, assignment: IntArray): Float {
        var count = 0
        val col = i % cols
        if (col > 0 && assignment[i - 1] == j) count++
        if (col + 1 < cols && i + 1 < g && assignment[i + 1] == j) count++
        if (i >= cols && assignment[i - cols] == j) count++
        if (i + cols < g && assignment[i + cols] == j) count++
        return count * ADJACENCY_PENALTY
    }

    private fun distance(target: RegionAppearance, tile: RegionAppearance): Float {
        val mean = ColorMath.deltaE76(target.mean, tile.mean)
        var spatial = 0.0
        for (k in 0 until target.blocks.size.coerceAtMost(tile.blocks.size)) {
            val d = ColorMath.deltaE76(target.blocks[k], tile.blocks[k])
            spatial += d * d
        }
        spatial = sqrt(spatial / target.blocks.size.coerceAtLeast(1))
        val detail = abs(target.detail - tile.detail)
        return (0.30 * mean + 0.70 * spatial + 0.30 * detail).toFloat()
    }

    /** Per-channel affine transfer that maps the tile mean to the target mean without excessive clipping. */
    fun gradeFor(target: RegionAppearance, tile: RegionAppearance): ColorGrade? {
        if (abs(target.meanRed - tile.meanRed) < 0.004f &&
            abs(target.meanGreen - tile.meanGreen) < 0.004f &&
            abs(target.meanBlue - tile.meanBlue) < 0.004f
        ) return null
        val (rg, ro) = channelTransfer(target.meanRed, tile.meanRed)
        val (gg, go) = channelTransfer(target.meanGreen, tile.meanGreen)
        val (bg, bo) = channelTransfer(target.meanBlue, tile.meanBlue)
        return ColorGrade(rg, gg, bg, ro, go, bo)
    }

    private fun channelTransfer(target: Float, source: Float): Pair<Float, Float> {
        val t = target.coerceIn(0f, 1f)
        val s = source.coerceIn(0f, 1f)
        if (abs(t - s) < 0.004f) return 1f to 0f
        val limit = if (t > s) {
            if (1f - s < 1e-4f) 1f else (1f - t) / (1f - s)
        } else {
            if (s < 1e-4f) 1f else t / s
        }
        val gain = limit.coerceIn(MIN_GAIN, MAX_GAIN)
        return gain to (t - gain * s)
    }

    fun buildPlan(
        projectId: String,
        frame: FrameRatio,
        density: Density,
        mainPhoto: PhotoRef,
        focalX: Float,
        focalY: Float,
        candidates: List<PhotoRef>,
        targets: List<RegionAppearance>,
        assignment: PerceptualAssignment,
        grid: PerceptualGrid,
    ): RenderPlan {
        require(candidates.isNotEmpty()) { "mosaic requires at least one candidate" }
        require(targets.size == grid.cells) { "targets must have G=${grid.cells} entries" }
        require(assignment.tileIndices.size == grid.cells) { "assignment must have G=${grid.cells} entries" }
        val a = frameAspect(frame)
        val cols = grid.cols
        val rows = grid.rows
        val g = grid.cells
        val ops = ArrayList<DrawOp>(g + 1)
        ops.add(
            DrawOp(
                photoId = null,
                dst = NormRect(0f, 0f, 1f, 1f),
                srcCrop = null,
                fillArgb = BackgroundPreset.PAPER_WHITE.argb,
            ),
        )
        val cellAspect = (a * rows) / cols
        val perCellIds = ArrayList<String>(g)
        for (i in 0 until g) {
            val tileIndex = assignment.tileIndices[i]
            require(tileIndex in candidates.indices) { "matcher left cell $i unassigned" }
            val photo = candidates[tileIndex]
            val row = i / cols
            val col = i % cols
            ops.add(
                DrawOp(
                    photoId = photo.id,
                    dst = NormRect(
                        left = col.toFloat() / cols,
                        top = row.toFloat() / rows,
                        right = (col + 1).toFloat() / cols,
                        bottom = (row + 1).toFloat() / rows,
                    ),
                    srcCrop = CropMath.coverCentered(photo.width, photo.height, cellAspect),
                    fillArgb = null,
                    colorGrade = assignment.grades.getOrNull(i),
                ),
            )
            perCellIds.add(photo.id)
        }
        val hash = RenderPlanBuilder.mosaicLayoutHash(
            frame = frame,
            density = density,
            mainPhoto = mainPhoto,
            focalX = focalX,
            focalY = focalY,
            candidates = candidates,
            grid = MosaicGrid(cols, rows),
            assignedPhotoIds = perCellIds,
        )
        return RenderPlan(
            projectId = projectId,
            mode = ProjectMode.MOSAIC,
            frame = frame,
            canvasAspect = a,
            gridCols = cols,
            gridRows = rows,
            ops = ops,
            usedPhotoIds = perCellIds.distinct(),
            cellCount = g,
            layoutHash = hash,
        )
    }
}
