package com.faketoys.photomosaic.export

import com.faketoys.photomosaic.contract.ColorGrade
import com.faketoys.photomosaic.contract.DrawOp
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.NormRect
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.SourceCrop
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * Pure-JVM specs for the export renderer's decode grouping: repeated cells of the same photo must be drawn from one
 * decoded bitmap sized for the largest destination rectangle, while every cell still counts as progress.
 */
class ExportRendererGroupingTest {

    private val ph1Material = RenderMaterial("ph1", File("ph1.jpg"), 2048, 2048)
    private val ph2Material = RenderMaterial("ph2", File("ph2.jpg"), 1000, 800)
    private val materials = mapOf("ph1" to ph1Material, "ph2" to ph2Material)

    private fun fillOp(): DrawOp = DrawOp(
        photoId = null,
        dst = NormRect(0f, 0f, 1f, 1f),
        srcCrop = null,
        fillArgb = 0xFFFFFFFF.toInt(),
    )

    private fun photoOp(
        photoId: String,
        dst: NormRect,
        crop: SourceCrop = SourceCrop(0f, 0f, 1f, 1f),
        grade: ColorGrade? = null,
    ): DrawOp = DrawOp(photoId = photoId, dst = dst, srcCrop = crop, fillArgb = null, colorGrade = grade)

    private fun plan(ops: List<DrawOp>, cellCount: Int = ops.count { it.photoId != null }, frame: FrameRatio = FrameRatio.SQUARE): RenderPlan =
        RenderPlan(
            projectId = "p1",
            mode = ProjectMode.MOSAIC,
            frame = frame,
            canvasAspect = frame.widthRatio.toFloat() / frame.heightRatio.toFloat(),
            gridCols = 4,
            gridRows = 2,
            ops = ops,
            usedPhotoIds = ops.mapNotNull { it.photoId }.distinct(),
            cellCount = cellCount,
            layoutHash = "hash",
        )

    @Test
    fun buildPhotoDrawGroups_groupsRepeatedCellsByPhotoAndDecodesOnceAtLargestTarget() {
        val grade = ColorGrade(1.1f, 0.95f, 1.02f, 0.05f, -0.02f, 0.01f)
        val ph1c1 = photoOp("ph1", NormRect(0f, 0f, 0.5f, 0.5f))
        val ph2c1 = photoOp("ph2", NormRect(0.5f, 0f, 0.5625f, 0.0625f))
        val ph1c2 = photoOp("ph1", NormRect(0f, 0.5f, 0.125f, 0.625f), SourceCrop(0f, 0f, 0.5f, 0.5f), grade)
        val ph1c3 = photoOp("ph1", NormRect(0.125f, 0.5f, 0.25f, 0.625f), SourceCrop(0f, 0f, 0.25f, 0.25f))
        val ph2c2 = photoOp("ph2", NormRect(0.5f, 0.25f, 0.75f, 0.5f), SourceCrop(0f, 0f, 0.5f, 0.5f))
        val ph1c4 = photoOp("ph1", NormRect(0f, 0.75f, 0.125f, 0.875f), SourceCrop(0f, 0f, 0.25f, 0.25f))
        val ops = listOf(fillOp(), ph1c1, ph2c1, ph1c2, ph1c3, ph2c2, ph1c4)
        val renderPlan = plan(ops, cellCount = 6)

        val groups = buildPhotoDrawGroups(renderPlan, materials, canvasWidth = 4096, canvasHeight = 4096)

        assertEquals("one decode group per distinct photo, first-seen order", listOf("ph1", "ph2"), groups.map { it.photoId })
        val g1 = groups[0]
        val g2 = groups[1]
        assertEquals("all ph1 cells grouped together", listOf(ph1c1, ph1c2, ph1c3, ph1c4), g1.ops)
        assertEquals("all ph2 cells grouped together", listOf(ph2c1, ph2c2), g2.ops)
        assertEquals("every photo cell counted exactly once", renderPlan.cellCount, groups.sumOf { it.ops.size })
        assertTrue("fill op is not a photo group", groups.none { it.photoId == null })

        // ph1: largest destination is 2048x2048 with full crop; working copy is capped at 2048.
        assertEquals(2048, g1.targetWidth)
        assertEquals(2048, g1.targetHeight)
        // ph2: cell1 would only need 256x256, cell2 needs 1000x800 (capped by working copy 1000x800).
        assertEquals(1000, g2.targetWidth)
        assertEquals(800, g2.targetHeight)
        assertTrue(g1.targetWidth <= ph1Material.width && g1.targetHeight <= ph1Material.height)
        assertTrue(g2.targetWidth <= ph2Material.width && g2.targetHeight <= ph2Material.height)

        // Color grade travels with each op so the renderer applies it per cell even when the bitmap is shared.
        assertSame(grade, g1.ops[1].colorGrade)
        assertEquals(null, g1.ops[0].colorGrade)
    }

    @Test
    fun buildPhotoDrawGroups_thousandTileMosaicDecodesEachPhotoOnce() {
        val materialsMany = (0 until 10).associate { index ->
            "p$index" to RenderMaterial("p$index", File("p$index.jpg"), 2048, 2048)
        }
        val ops = ArrayList<DrawOp>()
        ops += fillOp()
        // 1000 cells = 10 columns x 100 rows, cycling over 10 photos; every photo appears 100 times.
        for (cell in 0 until 1000) {
            val col = cell % 10
            val row = cell / 10
            ops += photoOp(
                photoId = "p${cell % 10}",
                dst = NormRect(col / 10f, row / 100f, (col + 1) / 10f, (row + 1) / 100f),
            )
        }
        val renderPlan = plan(ops, cellCount = 1000)
        val groups = buildPhotoDrawGroups(renderPlan, materialsMany, canvasWidth = 6000, canvasHeight = 6000)

        assertEquals(10, groups.size)
        assertTrue(groups.all { it.ops.size == 100 })
        assertEquals(1000, groups.sumOf { it.ops.size })
        // Each cell is ~600x60 with a full crop (float rounding may round the ceil up by one pixel), so every photo
        // needs a single small decode regardless of how many cells reuse it.
        assertTrue(groups.all { it.targetWidth in 600..601 && it.targetHeight in 60..61 })
    }

    @Test
    fun buildPhotoDrawGroups_rejectsInvalidPhotoOps() {
        val good = photoOp("ph1", NormRect(0f, 0f, 0.5f, 0.5f))

        assertFailure(ExportErrorCode.INVALID_REQUEST, "op_crop_missing") {
            buildPhotoDrawGroups(plan(listOf(DrawOp(photoId = "ph1", dst = NormRect(0f, 0f, 0.5f, 0.5f), srcCrop = null))), materials, 100, 100)
        }
        assertFailure(ExportErrorCode.INVALID_REQUEST, "op_missing_content") {
            buildPhotoDrawGroups(plan(listOf(DrawOp(photoId = null, dst = NormRect(0f, 0f, 1f, 1f), srcCrop = null))), materials, 100, 100)
        }
        assertFailure(ExportErrorCode.INVALID_REQUEST, "op_crop_invalid") {
            buildPhotoDrawGroups(plan(listOf(photoOp("ph1", NormRect(0f, 0f, 0.5f, 0.5f), SourceCrop(0.5f, 0f, 1.2f, 1f)))), materials, 100, 100)
        }
        val missing = try {
            buildPhotoDrawGroups(plan(listOf(good, photoOp("ghost", NormRect(0.5f, 0f, 1f, 0.5f)))), materials, 100, 100)
            fail("expected MATERIAL_UNAVAILABLE")
            null
        } catch (fe: ExportFailureException) {
            fe
        }
        assertEquals(ExportErrorCode.MATERIAL_UNAVAILABLE, missing!!.code)
        assertEquals("material_missing", missing.detail)
        assertEquals(listOf("ghost"), missing.affectedPhotoIds)
    }

    private fun assertFailure(code: ExportErrorCode, detail: String, block: () -> Unit) {
        try {
            block()
            fail("expected ExportFailureException($code, $detail)")
        } catch (fe: ExportFailureException) {
            assertEquals(code, fe.code)
            assertEquals(detail, fe.detail)
        }
    }

    @Test
    fun colorGradeMatrix_matchesCanvasRendererLayoutAndUnits() {
        val grade = ColorGrade(
            redGain = 1.2f,
            greenGain = 0.9f,
            blueGain = 1.05f,
            redOffset = 0.1f,
            greenOffset = -0.05f,
            blueOffset = 0.2f,
        )
        val m = colorGradeMatrix(grade)
        assertEquals(20, m.size)
        val expected = floatArrayOf(
            1.2f, 0f, 0f, 0f, 25.5f,
            0f, 0.9f, 0f, 0f, -12.75f,
            0f, 0f, 1.05f, 0f, 51f,
            0f, 0f, 0f, 1f, 0f,
        )
        for (i in expected.indices) {
            assertEquals("matrix index $i", expected[i], m[i], 0.0001f)
        }
    }

    @Test
    fun buildPhotoDrawGroups_handlesPlanWithOnlyBackgroundFill() {
        val renderPlan = plan(listOf(fillOp()), cellCount = 0)
        val groups = buildPhotoDrawGroups(renderPlan, emptyMap(), 512, 512)
        assertTrue(groups.isEmpty())
    }
}
