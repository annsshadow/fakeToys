package com.faketoys.photomosaic.engine

import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.FrameRatio
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

class PerceptualMosaicTest {

    private class SolidSource(
        override val width: Int,
        override val height: Int,
        private val argb: Int,
    ) : PixelSource {
        override fun argbAt(x: Int, y: Int): Int = argb
    }

    private class SplitSource(override val width: Int, override val height: Int) : PixelSource {
        override fun argbAt(x: Int, y: Int): Int =
            if (x < width / 2) 0xFFE53935.toInt() else 0xFF1E88E5.toInt()
    }

    private fun solid(argb: Int, w: Int = 32, h: Int = 32) = SolidSource(w, h, argb)

    private fun appearance(argb: Int): RegionAppearance {
        val source = solid(argb)
        return PerceptualMosaic.tileAppearance(source, source.width, source.height, 1f)
    }

    @Test fun denseGrid_scalesWithMaterialsAndStaysBounded() {
        val small = PerceptualMosaic.planGrid(99, FrameRatio.SQUARE, Density.FULL)
        assertEquals(18, small.cols)
        assertEquals(18, small.rows)
        assertEquals(324, small.cells)
        assertTrue("dense mosaic must reuse materials when cells exceed material count", small.cells > 99)

        val max = PerceptualMosaic.planGrid(1000, FrameRatio.SQUARE, Density.FULL)
        assertEquals(40, max.cols)
        assertEquals(40, max.rows)
        assertEquals(1600, max.cells)

        val low = PerceptualMosaic.planGrid(100, FrameRatio.SQUARE, Density.LOW)
        assertTrue(low.cells < small.cells)
        for (frame in FrameRatio.entries) {
            for (density in Density.entries) {
                val grid = PerceptualMosaic.planGrid(999, frame, density)
                assertTrue(grid.cols >= 2 && grid.rows >= 2)
                assertTrue(grid.cells <= PerceptualMosaic.MAX_CELLS)
            }
        }
    }

    @Test fun targetCells_preserveSpatialLayoutOfMainImage() {
        val source = SplitSource(64, 32)
        val cells = PerceptualMosaic.targetCells(source, canvasAspect = 2f, focalX = 0.5f, focalY = 0.5f, cols = 2, rows = 1)
        assertEquals(2, cells.size)
        val red = ColorMath.argbToLab(0xFFE53935.toInt())
        val blue = ColorMath.argbToLab(0xFF1E88E5.toInt())
        assertTrue(ColorMath.deltaE76(cells[0].mean, red) < ColorMath.deltaE76(cells[0].mean, blue))
        assertTrue(ColorMath.deltaE76(cells[1].mean, blue) < ColorMath.deltaE76(cells[1].mean, red))
        assertTrue("solid halves carry no luminance texture", cells.all { it.detail < 0.01f })
    }

    @Test fun gradeFor_movesDarkTileTowardsBrightTargetWithinGainBounds() {
        val target = appearance(0xFFF2E8D5.toInt())
        val tile = appearance(0xFF4A4A4A.toInt())
        val grade = PerceptualMosaic.gradeFor(target, tile)
        assertNotNull(grade)
        grade!!
        for (gain in listOf(grade.redGain, grade.greenGain, grade.blueGain)) {
            assertTrue("gain $gain out of safe range", gain in 0.35f..0.94f)
        }
        val mappedR = grade.redGain * tile.meanRed + grade.redOffset
        val mappedG = grade.greenGain * tile.meanGreen + grade.greenOffset
        val mappedB = grade.blueGain * tile.meanBlue + grade.blueOffset
        assertTrue(abs(mappedR - target.meanRed) < 0.01f)
        assertTrue(abs(mappedG - target.meanGreen) < 0.01f)
        assertTrue(abs(mappedB - target.meanBlue) < 0.01f)
        assertTrue(mappedR in 0f..1f && mappedG in 0f..1f && mappedB in 0f..1f)
    }

    @Test fun gradeFor_isNullWhenTileAlreadyMatchesTarget() {
        val target = appearance(0xFF6FA8DC.toInt())
        val tile = appearance(0xFF6FA8DC.toInt())
        assertNull(PerceptualMosaic.gradeFor(target, tile))
    }

    @Test fun assignForGrid_reusesMaterialsWithoutAdjacentDuplicates() {
        val colors = listOf(0xFFE53935, 0xFF43A047, 0xFF1E88E5, 0xFFFDD835, 0xFF8E24AA, 0xFFFB8C00).map { it.toInt() }
        val tiles = colors.map(::appearance)
        val grid = PerceptualGrid(cols = 4, rows = 4)
        val targets = List(grid.cells) { i -> tiles[(i * 5 + i / 4) % tiles.size] }
        val assignment = PerceptualMosaic.assignForGrid(targets, tiles, grid)
        assertEquals(grid.cells, assignment.tileIndices.size)
        assertEquals(grid.cells, assignment.grades.size)
        assertEquals("every material must be used at least once", tiles.size, assignment.tileIndices.toSet().size)
        for (row in 0 until grid.rows) {
            for (col in 0 until grid.cols) {
                val i = row * grid.cols + col
                if (col > 0) assertFalse("horizontal duplicate at $i", assignment.tileIndices[i] == assignment.tileIndices[i - 1])
                if (row > 0) assertFalse("vertical duplicate at $i", assignment.tileIndices[i] == assignment.tileIndices[i - grid.cols])
            }
        }
    }

    @Test fun assignForGrid_isDeterministicAndPicksClosestColour() {
        val red = appearance(0xFFE53935.toInt())
        val blue = appearance(0xFF1E88E5.toInt())
        val targets = listOf(red, blue, red, blue)
        val grid = PerceptualGrid(2, 2)
        val a = PerceptualMosaic.assignForGrid(targets, listOf(red, blue), grid)
        val b = PerceptualMosaic.assignForGrid(targets, listOf(red, blue), grid)
        assertTrue(a.tileIndices.contentEquals(b.tileIndices))
        assertEquals(listOf(0, 1, 0, 1), a.tileIndices.toList())
        assertNull("identical tile needs no colour grade", a.grades[0])
    }

    @Test fun buildPlan_reusesMaterialsAcrossMoreCellsThanPhotos() {
        val candidates = listOf(
            PhotoRef("a", 100, 100),
            PhotoRef("b", 100, 100),
            PhotoRef("c", 100, 100),
        )
        val tiles = listOf(appearance(0xFFE53935.toInt()), appearance(0xFF43A047.toInt()), appearance(0xFF1E88E5.toInt()))
        val grid = PerceptualGrid(4, 4)
        val targets = List(grid.cells) { i -> tiles[i % 3] }
        val assignment = PerceptualMosaic.assignForGrid(targets, tiles, grid)
        val main = PhotoRef("main", 100, 100)
        val plan = PerceptualMosaic.buildPlan(
            projectId = "p1",
            frame = FrameRatio.SQUARE,
            density = Density.FULL,
            mainPhoto = main,
            focalX = 0.5f,
            focalY = 0.5f,
            candidates = candidates,
            targets = targets,
            assignment = assignment,
            grid = grid,
        )
        assertEquals(4, plan.gridCols)
        assertEquals(4, plan.gridRows)
        assertEquals(16, plan.cellCount)
        assertEquals(17, plan.ops.size)
        assertNull(plan.ops.first().photoId)
        val tileOps = plan.ops.drop(1)
        assertEquals(16, tileOps.size)
        assertTrue(tileOps.all { it.photoId != null && it.srcCrop != null })
        assertEquals(listOf("a", "b", "c"), plan.usedPhotoIds.sorted())
        assertEquals(64, plan.layoutHash.length)
        assertTrue(plan.layoutHash.matches(Regex("[0-9a-f]{64}")))
        val again = PerceptualMosaic.buildPlan(
            "p1", FrameRatio.SQUARE, Density.FULL, main, 0.5f, 0.5f, candidates, targets, assignment, grid,
        )
        assertEquals(plan.layoutHash, again.layoutHash)
        assertEquals(tileOps.map { it.dst }, again.ops.drop(1).map { it.dst })
    }
}
