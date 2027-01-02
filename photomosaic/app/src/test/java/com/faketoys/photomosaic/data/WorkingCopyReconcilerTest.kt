package com.faketoys.photomosaic.data

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class WorkingCopyReconcilerTest {
    @get:Rule
    val temp = TemporaryFolder()

    private val validId = "11111111-1111-1111-1111-111111111111"
    private val orphanId = "22222222-2222-2222-2222-222222222222"

    @Test
    fun paths_acceptContractIdsAndRejectTraversalOrBadNames() {
        val root = File(temp.root, "working")
        val projectDir = WorkingCopyPaths.projectDir(root, "aB-09")
        assertEquals("aB-09", projectDir.name)
        assertEquals(projectDir.canonicalFile, projectDir.canonicalFile)

        val finalFile = WorkingCopyPaths.fileFor(root, validId, "22222222-2222-2222-2222-222222222222")
        assertEquals("$orphanId.jpg", finalFile.name)
        assertEquals(File(projectDirFor(root, validId), "$orphanId.jpg.part"), WorkingCopyPaths.partFileFor(finalFile))

        for (bad in listOf("", ".", "..", "../escape", "a/b", "a\\b", "g".repeat(10), "a".repeat(65), "name with space", "id.jpg")) {
            assertTrue("projectId should be rejected: $bad", rejects { WorkingCopyPaths.projectDir(root, bad) })
            assertTrue("photoId should be rejected: $bad", rejects { WorkingCopyPaths.fileFor(root, validId, bad) })
        }
        // 64 hex/hyphen chars is the inclusive upper bound.
        assertEquals("a".repeat(64), WorkingCopyPaths.projectDir(root, "a".repeat(64)).name)
        assertTrue(rejects { WorkingCopyPaths.projectDir(root, "a".repeat(65)) })
    }

    @Test
    fun recoveryName_acceptsCanonicalAndCompactUuidJpegsOnly() {
        assertEquals(validId, WorkingCopyPaths.photoIdFromRecoveryName("$validId.jpg"))
        val upper = "ABCDEF01-2345-6789-ABCD-EF0123456789"
        assertEquals(upper, WorkingCopyPaths.photoIdFromRecoveryName("$upper.jpg"))
        val compact = "0123456789abcdef0123456789abcdef"
        assertEquals(compact, WorkingCopyPaths.photoIdFromRecoveryName("$compact.jpg"))
        assertEquals(32, compact.length)

        for (bad in listOf(
            "$validId.jpg.part",
            "$validId.jpeg",
            "$validId.png",
            "photo-$validId.jpg",
            "${validId.dropLast(1)}.jpg",
            "${validId}0.jpg",
            "0123456789abcdef0123456789abcdeg.jpg",
            "random.jpg",
            ".jpg",
            "",
        )) {
            assertNull("should not be treated as a working copy: $bad", WorkingCopyPaths.photoIdFromRecoveryName(bad))
        }
    }

    @Test
    fun reconcile_keepsOnlyReadyOrUnavailableFilesOfKnownProjectsAndDeletesEverythingElse() {
        val root = temp.newFolder("working")
        // Working copies live under <root>/<projectId>/<photoId>.jpg.
        val validFinal = writeFile("project-main/$validId.jpg")
        // A .part sibling is never a committed working copy, even when its UUID is valid.
        val validPart = writeFile("project-main/$validId.jpg.part")
        val unavailableFinal = writeFile("project-main/33333333-3333-3333-3333-333333333333.jpg")
        val orphanInKnownProject = writeFile("project-main/$orphanId.jpg")
        val nonUuid = writeFile("notes.jpg")
        val nestedDir = writeFile("nested/child.txt").parentFile
        val emptyKnownProject = File(root, "project-empty").apply { mkdirs() }
        val orphanProject = writeFile("project-orphan/$orphanId.jpg").parentFile
        val strayRootFile = File(root, "stray.jpg").apply { writeText("x") }

        val ok = WorkingCopyReconciler.reconcile(
            root = root,
            validPhotosByProject = mapOf(
                "project-main" to setOf(validId, "33333333-3333-3333-3333-333333333333"),
                "project-empty" to emptySet(),
            ),
        )

        assertTrue(ok)
        assertTrue(validFinal.exists())
        assertTrue(unavailableFinal.exists())
        assertFalse(validPart.exists())
        assertFalse(orphanInKnownProject.exists())
        assertFalse(nonUuid.exists())
        assertFalse(nestedDir.exists())
        assertTrue(emptyKnownProject.isDirectory)
        assertFalse(orphanProject.exists())
        assertFalse(strayRootFile.exists())
        assertTrue(root.isDirectory)
    }

    @Test
    fun reconcile_missingRootIsNoOpAndDeleteAllRemovesTree() {
        val missing = File(temp.root, "does-not-exist")
        assertTrue(WorkingCopyReconciler.reconcile(missing, emptyMap()))
        assertFalse(missing.exists())

        val root = temp.newFolder("delete-all")
        File(root, "project/$validId.jpg").apply { parentFile.mkdirs(); writeText("x") }
        File(root, "project/$validId.jpg.part").writeText("y")
        File(root, "project/sub/orphan").apply { parentFile.mkdirs(); writeText("z") }
        assertTrue(WorkingCopyReconciler.deleteAll(root))
        assertFalse(root.exists())
        assertTrue(WorkingCopyReconciler.deleteAll(root)) // already gone is success
    }

    @Test
    fun reconcile_deleteFailureReturnsFalseLeavesEntryAndIsRetriedLater() {
        val root = temp.newFolder("retry")
        val projectDir = File(root, "project").apply { mkdirs() }
        val valid = File(projectDir, "$validId.jpg").apply { writeText("keep") }
        val stubborn = File(projectDir, "$validId.jpg.part").apply { writeText("retry me") }
        val other = File(projectDir, "$orphanId.jpg").apply { writeText("remove") }

        val first = WorkingCopyReconciler.reconcile(
            root,
            mapOf("project" to setOf(validId)),
            deleteAction = { file -> if (file == stubborn) false else file.delete() },
        )
        assertFalse(first)
        assertTrue(valid.exists())
        assertTrue(stubborn.exists())
        assertFalse(other.exists())

        val second = WorkingCopyReconciler.reconcile(root, mapOf("project" to setOf(validId)))
        assertTrue(second)
        assertTrue(valid.exists())
        assertFalse(stubborn.exists())
    }

    @Test
    fun reconcile_throwingDeleteActionCountsAsFailureWithoutEscaping() {
        val root = temp.newFolder("throws")
        val projectDir = File(root, "project").apply { mkdirs() }
        val orphan = File(projectDir, "$orphanId.jpg").apply { writeText("x") }
        val ok = WorkingCopyReconciler.reconcile(
            root,
            mapOf("project" to emptySet()),
            deleteAction = { throw SecurityException("denied") },
        )
        assertFalse(ok)
        assertTrue(orphan.exists())
    }

    private fun writeFile(relative: String): File {
        val root = File(temp.root, "working")
        return File(root, relative).apply {
            parentFile.mkdirs()
            writeText("data")
        }
    }

    private fun projectDirFor(root: File, projectId: String): File = File(root, projectId)

    private fun rejects(block: () -> Unit): Boolean = try {
        block()
        false
    } catch (_: IllegalArgumentException) {
        true
    }
}
