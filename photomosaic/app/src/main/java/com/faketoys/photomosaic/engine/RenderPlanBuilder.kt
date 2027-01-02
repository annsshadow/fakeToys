package com.faketoys.photomosaic.engine

import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.DrawOp
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.NormRect
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.WallSpacing
import java.security.MessageDigest

/**
 * Assembles RenderPlan values and their deterministic SHA-256 layoutHash (contract sections 5.6 and 5.7).
 * Renderers must not re-derive layout: both preview and export consume the DrawOps stored here.
 */
object RenderPlanBuilder {
    const val VERSION_TAG = "plan-v1"

    fun wall(
        projectId: String,
        frame: FrameRatio,
        spacing: WallSpacing,
        background: BackgroundPreset,
        photos: List<PhotoRef>,
        shuffleSeed: Long?,
    ): RenderPlan = WallGridPlanner.plan(projectId, frame, spacing, background, photos, shuffleSeed)

    fun mosaic(
        projectId: String,
        frame: FrameRatio,
        density: Density,
        mainPhoto: PhotoRef,
        focalX: Float,
        focalY: Float,
        candidates: List<PhotoRef>,
        targets: List<LabColor>,
        tiles: List<Pair<String, LabColor>>,
    ): RenderPlan {
        val grid = MosaicGridPlanner.plan(candidates.size, frame, density)
        require(targets.size == grid.cells) { "targets must have G=${grid.cells} entries" }
        val assignment = MosaicMatcher.assign(targets, tiles)
        return mosaicWithAssignment(projectId, frame, density, mainPhoto, focalX, focalY, candidates, assignment)
    }

    /** Same as [mosaic] but reuses an assignment already computed by [MosaicMatcher] (keeps stage ordering observable). */
    fun mosaicWithAssignment(
        projectId: String,
        frame: FrameRatio,
        density: Density,
        mainPhoto: PhotoRef,
        focalX: Float,
        focalY: Float,
        candidates: List<PhotoRef>,
        assignment: IntArray,
    ): RenderPlan {
        require(candidates.isNotEmpty()) { "mosaic requires at least one candidate" }
        val a = frameAspect(frame)
        val grid = MosaicGridPlanner.plan(candidates.size, frame, density)
        val cols = grid.cols
        val rows = grid.rows
        val g = grid.cells
        require(assignment.size == g) { "assignment must have G=$g entries" }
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
        val used = ArrayList<String>(g)
        for (i in 0 until g) {
            val tileIndex = assignment[i]
            require(tileIndex in candidates.indices) { "matcher left cell $i unassigned" }
            val photo = candidates[tileIndex]
            val row = i / cols
            val col = i % cols
            val dst = NormRect(
                left = col.toFloat() / cols,
                top = row.toFloat() / rows,
                right = (col + 1).toFloat() / cols,
                bottom = (row + 1).toFloat() / rows,
            )
            ops.add(
                DrawOp(
                    photoId = photo.id,
                    dst = dst,
                    srcCrop = CropMath.coverCentered(photo.width, photo.height, cellAspect),
                    fillArgb = null,
                ),
            )
            used.add(photo.id)
        }
        val hash = mosaicLayoutHash(
            frame = frame,
            density = density,
            mainPhoto = mainPhoto,
            focalX = focalX,
            focalY = focalY,
            candidates = candidates,
            grid = grid,
            assignedPhotoIds = used,
        )
        return RenderPlan(
            projectId = projectId,
            mode = ProjectMode.MOSAIC,
            frame = frame,
            canvasAspect = a,
            gridCols = cols,
            gridRows = rows,
            ops = ops,
            usedPhotoIds = used,
            cellCount = g,
            layoutHash = hash,
        )
    }

    fun wallLayoutHash(
        frame: FrameRatio,
        spacing: WallSpacing,
        background: BackgroundPreset,
        orderedPhotos: List<PhotoRef>,
        shuffleSeed: Long?,
    ): String {
        val photos = orderedPhotos.joinToString(";") { "${it.id}:${it.width}x${it.height}" }
        val canonical = "$VERSION_TAG|WALL|frame=${frame.name}|spacing=${spacing.name}|bg=${background.name}" +
            "|seed=${shuffleSeed?.toString() ?: "null"}|photos=$photos"
        return sha256Hex(canonical)
    }

    fun mosaicLayoutHash(
        frame: FrameRatio,
        density: Density,
        mainPhoto: PhotoRef,
        focalX: Float,
        focalY: Float,
        candidates: List<PhotoRef>,
        grid: MosaicGrid,
        assignedPhotoIds: List<String>,
    ): String {
        val main = "${mainPhoto.id}:${mainPhoto.width}x${mainPhoto.height}"
        val cands = candidates.joinToString(";") { "${it.id}:${it.width}x${it.height}" }
        val canonical = "$VERSION_TAG|MOSAIC|frame=${frame.name}|density=${density.name}" +
            "|main=$main|focal=${java.lang.Float.toString(focalX)},${java.lang.Float.toString(focalY)}" +
            "|cands=$cands|grid=${grid.cols}x${grid.rows}|assign=${assignedPhotoIds.joinToString(",")}"
        return sha256Hex(canonical)
    }

    fun sha256Hex(text: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
        val sb = StringBuilder(digest.size * 2)
        for (b in digest) {
            val v = b.toInt() and 0xFF
            sb.append(HEX[v ushr 4])
            sb.append(HEX[v and 0x0F])
        }
        return sb.toString()
    }

    private const val HEX = "0123456789abcdef"
}
