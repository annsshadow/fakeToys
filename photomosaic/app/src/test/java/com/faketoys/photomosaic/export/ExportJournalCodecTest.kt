package com.faketoys.photomosaic.export

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/** Pure-JVM checks for the export journal record, its codec and its atomic file wrapper. */
class ExportJournalCodecTest {

    private val render = ExportJournal(
        version = 1,
        projectId = "p1",
        phase = "RENDER",
        tempBase = "run1",
        pendingUri = null,
        displayName = "PhotoMosaic_20260102_120000_000.jpg",
        startedAtMillis = 1_700_000_000_000L,
    )

    @Test
    fun encodeDecode_roundTripsRenderJournalWithoutPendingUri() {
        val json = ExportJournalCodec.encode(render)
        assertEquals(render, ExportJournalCodec.decode(json))
        assertTrue(json.contains("\"pendingUri\":null"))
        assertFalse(json.contains("\n"))
    }

    @Test
    fun encodeDecode_roundTripsSavingJournalWithPendingUri() {
        val saving = render.copy(phase = "SAVING", pendingUri = "content://media/external/images/media/42")
        assertEquals(saving, ExportJournalCodec.decode(ExportJournalCodec.encode(saving)))
    }

    @Test
    fun decode_escapesQuotesAndBackslashesInStrings() {
        val tricky = render.copy(displayName = "a\"b\\c.jpg")
        val decoded = ExportJournalCodec.decode(ExportJournalCodec.encode(tricky))
        assertEquals("a\"b\\c.jpg", decoded?.displayName)
    }

    @Test
    fun decode_skipsUnknownFieldsAndAcceptsMissingOptionalFields() {
        val withoutVersion = ExportJournalCodec.encode(render)
            .replace("\"version\":1,", "")
            .replace(",\"startedAtMillis\":1700000000000}", "}")
            .replace("{", "{\"future\":{\"nested\":[1,2,3]},\"flag\":true,")
        val decoded = ExportJournalCodec.decode(withoutVersion)
        assertNull(decoded?.version)
        assertNull(decoded?.startedAtMillis)
        assertEquals("p1", decoded?.projectId)
        assertEquals("run1", decoded?.tempBase)
    }

    @Test
    fun decode_rejectsMalformedOrIncompleteRecords() {
        assertNull(ExportJournalCodec.decode(""))
        assertNull(ExportJournalCodec.decode("not json"))
        assertNull(ExportJournalCodec.decode("{\"projectId\":\"p1\""))
        // incomplete record: known fields survive, missing ones degrade to null (recovery treats them as unknown)
        val partial = ExportJournalCodec.decode("{\"projectId\":\"p1\",\"phase\":\"RENDER\"}")
        assertEquals("p1", partial?.projectId)
        assertEquals("RENDER", partial?.phase)
        assertNull(partial?.tempBase)
        assertNull(partial?.pendingUri)
        // wrong JSON types for string fields degrade to null instead of being coerced
        val wrongTypes = ExportJournalCodec.decode("{\"projectId\":1,\"phase\":true,\"tempBase\":\"r\",\"displayName\":\"n\"}")
        assertNull(wrongTypes?.projectId)
        assertNull(wrongTypes?.phase)
        assertEquals("r", wrongTypes?.tempBase)
        // a top-level non-object document is rejected outright
        assertNull(ExportJournalCodec.decode("[1,2,3]"))
    }

    @Test
    fun file_writeReadDelete_usesActiveJsonInGivenDirectory() {
        val dir = Files.createTempDirectory("journal-test").toFile()
        try {
            val file = ExportJournalFile(dir)
            assertEquals(File(dir, "active.json"), file.file)
            assertNull(file.read())
            file.write(render)
            assertEquals("RENDER", file.read()?.phase)
            assertTrue(File(dir, "active.json").isFile)
            assertFalse(File(dir, "active.json.tmp").exists())
            // overwrite in place (SAVING with pendingUri)
            val saving = render.copy(phase = "SAVING", pendingUri = "content://x/1")
            file.write(saving)
            assertEquals(saving, file.read())
            file.delete()
            assertNull(file.read())
            assertFalse(File(dir, "active.json").exists())
            // deleting a missing journal is a no-op
            file.delete()
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun file_readReturnsNullForCorruptContentAndWriteCreatesDirectory() {
        val root = Files.createTempDirectory("journal-test").toFile()
        try {
            val dir = File(root, "nested/tmp")
            val file = ExportJournalFile(dir)
            file.write(render)
            assertTrue(File(dir, "active.json").isFile)
            File(dir, "active.json").writeText("{broken")
            assertNull(file.read())
        } finally {
            root.deleteRecursively()
        }
    }
}
