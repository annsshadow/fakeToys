package com.faketoys.photomosaic.export

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/**
 * Active export journal (engineering contract section 10.6). All fields are nullable so that a partially parsed or
 * legacy file degrades to "unknown" instead of failing recovery.
 */
internal data class ExportJournal(
    val version: Int? = null,
    val runId: String? = null,
    val projectId: String? = null,
    val phase: String? = null,
    val tempBase: String? = null,
    val pendingUri: String? = null,
    val displayName: String? = null,
    val startedAtMillis: Long? = null,
)

/** Minimal, dependency-free JSON codec for the flat journal object (keeps the coordinator JVM-testable). */
internal object ExportJournalCodec {
    const val VERSION = 1

    fun encode(journal: ExportJournal): String {
        val sb = StringBuilder(160)
        sb.append("{\"version\":").append(journal.version ?: VERSION)
        sb.append(",\"runId\":").append(stringOrNull(journal.runId))
        sb.append(",\"projectId\":").append(stringOrNull(journal.projectId))
        sb.append(",\"phase\":").append(stringOrNull(journal.phase))
        sb.append(",\"tempBase\":").append(stringOrNull(journal.tempBase))
        sb.append(",\"pendingUri\":").append(stringOrNull(journal.pendingUri))
        sb.append(",\"displayName\":").append(stringOrNull(journal.displayName))
        sb.append(",\"startedAtMillis\":").append(journal.startedAtMillis?.toString() ?: "null")
        sb.append('}')
        return sb.toString()
    }

    /** Returns null when [text] is not a well-formed flat JSON object; unknown fields are skipped. */
    fun decode(text: String): ExportJournal? = try {
        Parser(text).parse()
    } catch (_: IllegalArgumentException) {
        null
    }

    private fun stringOrNull(value: String?): String {
        if (value == null) return "null"
        val sb = StringBuilder(value.length + 2)
        sb.append('"')
        for (ch in value) {
            when (ch) {
                '\\' -> sb.append("\\\\")
                '"' -> sb.append("\\\"")
                '\n' -> sb.append("\\n")
                '\r' -> sb.append("\\r")
                '\t' -> sb.append("\\t")
                '\b' -> sb.append("\\b")
                '\u000C' -> sb.append("\\f")
                else -> if (ch < ' ') sb.append(String.format("\\u%04x", ch.code)) else sb.append(ch)
            }
        }
        sb.append('"')
        return sb.toString()
    }

    private class Parser(private val s: String) {
        private var i = 0

        fun parse(): ExportJournal? {
            skipWs()
            if (!peek('{')) return null
            i++
            var version: Int? = null
            var runId: String? = null
            var projectId: String? = null
            var phase: String? = null
            var tempBase: String? = null
            var pendingUri: String? = null
            var displayName: String? = null
            var startedAt: Long? = null
            skipWs()
            if (peek('}')) {
                i++
                return ExportJournal()
            }
            while (true) {
                skipWs()
                val key = readString()
                skipWs()
                expect(':')
                skipWs()
                val value = readValue()
                when (key) {
                    "version" -> version = (value as? Number)?.toInt()
                    "runId" -> runId = value as? String
                    "projectId" -> projectId = value as? String
                    "phase" -> phase = value as? String
                    "tempBase" -> tempBase = value as? String
                    "pendingUri" -> pendingUri = value as? String
                    "displayName" -> displayName = value as? String
                    "startedAtMillis" -> startedAt = (value as? Number)?.toLong()
                }
                skipWs()
                if (peek(',')) {
                    i++
                    continue
                }
                if (peek('}')) {
                    i++
                    break
                }
                throw IllegalArgumentException("expected separator")
            }
            skipWs()
            if (i != s.length) throw IllegalArgumentException("trailing data")
            return ExportJournal(version, runId, projectId, phase, tempBase, pendingUri, displayName, startedAt)
        }

        private fun readValue(): Any? {
            if (i >= s.length) throw IllegalArgumentException("unexpected end")
            return when {
                peek('"') -> readString()
                s.startsWith("null", i) -> {
                    i += 4
                    null
                }
                s.startsWith("true", i) -> {
                    i += 4
                    true
                }
                s.startsWith("false", i) -> {
                    i += 5
                    false
                }
                peek('{') || peek('[') -> skipNested()
                else -> readNumber()
            }
        }

        private fun readNumber(): Number {
            val start = i
            if (peek('-')) i++
            while (i < s.length && (s[i].isDigit() || s[i] == '.' || s[i] == 'e' || s[i] == 'E' || s[i] == '+' || s[i] == '-')) i++
            val token = s.substring(start, i)
            if (token.isEmpty() || token == "-") throw IllegalArgumentException("bad number")
            token.toLongOrNull()?.let { return it }
            return token.toDoubleOrNull() ?: throw IllegalArgumentException("bad number")
        }

        private fun skipNested(): Any? {
            var depth = 0
            while (i < s.length) {
                val ch = s[i]
                when (ch) {
                    '"' -> {
                        readString()
                        continue
                    }
                    '{', '[' -> depth++
                    '}', ']' -> {
                        depth--
                        if (depth == 0) {
                            i++
                            return null
                        }
                    }
                }
                i++
            }
            throw IllegalArgumentException("unterminated nested value")
        }

        private fun readString(): String {
            expect('"')
            val sb = StringBuilder()
            while (i < s.length) {
                val ch = s[i++]
                when (ch) {
                    '"' -> return sb.toString()
                    '\\' -> {
                        if (i >= s.length) throw IllegalArgumentException("unterminated escape")
                        when (val esc = s[i++]) {
                            '"' -> sb.append('"')
                            '\\' -> sb.append('\\')
                            '/' -> sb.append('/')
                            'b' -> sb.append('\b')
                            'f' -> sb.append('\u000C')
                            'n' -> sb.append('\n')
                            'r' -> sb.append('\r')
                            't' -> sb.append('\t')
                            'u' -> {
                                if (i + 4 > s.length) throw IllegalArgumentException("bad unicode escape")
                                val hex = s.substring(i, i + 4)
                                val code = hex.toIntOrNull(16) ?: throw IllegalArgumentException("bad unicode escape")
                                sb.append(code.toChar())
                                i += 4
                            }
                            else -> throw IllegalArgumentException("bad escape $esc")
                        }
                    }
                    else -> {
                        if (ch < ' ') throw IllegalArgumentException("control character in string")
                        sb.append(ch)
                    }
                }
            }
            throw IllegalArgumentException("unterminated string")
        }

        private fun expect(c: Char) {
            if (i >= s.length || s[i] != c) throw IllegalArgumentException("expected $c")
            i++
        }

        private fun peek(c: Char): Boolean = i < s.length && s[i] == c

        private fun skipWs() {
            while (i < s.length && (s[i] == ' ' || s[i] == '\t' || s[i] == '\n' || s[i] == '\r')) i++
        }
    }
}

/**
 * File-backed journal: writes `active.json.tmp` fully (flushed + fsynced) and atomically renames it over
 * `active.json`, so readers never observe a half-written journal.
 */
internal class ExportJournalFile(private val dir: File, private val name: String = FILE_NAME) {
    val file: File get() = File(dir, name)
    private val tmpFile: File get() = File(dir, "$name.tmp")

    @Throws(IOException::class)
    fun write(journal: ExportJournal) {
        if (!dir.isDirectory && !dir.mkdirs() && !dir.isDirectory) throw IOException("journal_dir_unavailable")
        val bytes = ExportJournalCodec.encode(journal).toByteArray(Charsets.UTF_8)
        val tmp = tmpFile
        try {
            FileOutputStream(tmp).use { out ->
                out.write(bytes)
                out.flush()
                out.fd.sync()
            }
            val target = file.toPath()
            val source = tmp.toPath()
            try {
                Files.move(source, target, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
            } catch (_: AtomicMoveNotSupportedException) {
                Files.move(source, target, StandardCopyOption.REPLACE_EXISTING)
            }
        } catch (e: IOException) {
            try {
                tmp.delete()
            } catch (_: Throwable) {
                // best effort cleanup of the temp journal
            }
            throw e
        }
    }

    fun read(): ExportJournal? {
        val f = file
        if (!f.isFile) return null
        return try {
            ExportJournalCodec.decode(f.readText(Charsets.UTF_8))
        } catch (_: Throwable) {
            null
        }
    }

    fun delete() {
        try {
            Files.deleteIfExists(file.toPath())
        } catch (_: Throwable) {
            file.delete()
        }
        try {
            Files.deleteIfExists(tmpFile.toPath())
        } catch (_: Throwable) {
            tmpFile.delete()
        }
    }

    companion object {
        const val FILE_NAME = "active.json"
    }
}

/**
 * Scans run-scoped journal files (`active-<runId>.json`) plus the legacy `active.json` written by earlier builds.
 * Each live export owns exactly one journal file, so a cancelled run can never delete another run's recovery record.
 */
internal data class ExportJournalEntry(
    val fileName: String,
    val runId: String?,
    val journal: ExportJournal?,
)

internal object ExportJournals {
    private const val PREFIX = "active-"
    private const val SUFFIX = ".json"

    fun fileNameFor(runId: String): String = "$PREFIX$runId$SUFFIX"

    /** Returns entries ordered by oldest `startedAtMillis` first, breaking ties by runId lexicographically. */
    fun scan(dir: File): List<ExportJournalEntry> {
        val files = dir.listFiles()?.filter { it.isFile && isJournalFileName(it.name) } ?: return emptyList()
        return files.map { file ->
            val journal = try {
                ExportJournalCodec.decode(file.readText(Charsets.UTF_8))
            } catch (_: Throwable) {
                null
            }
            val embeddedRunId = journal?.runId
            val nameRunId = if (file.name == ExportJournalFile.FILE_NAME) {
                null
            } else {
                file.name.removePrefix(PREFIX).removeSuffix(SUFFIX).takeIf { it.isNotEmpty() }
            }
            ExportJournalEntry(file.name, embeddedRunId ?: nameRunId, journal)
        }.sortedWith(
            compareBy<ExportJournalEntry> { it.journal?.startedAtMillis ?: Long.MIN_VALUE }
                .thenBy { it.runId.orEmpty() },
        )
    }

    /** Latest parseable journal in [dir], or null when none exists. */
    fun readLatest(dir: File): ExportJournal? = scan(dir).lastOrNull { it.journal != null }?.journal

    private fun isJournalFileName(name: String): Boolean =
        name == ExportJournalFile.FILE_NAME ||
            (name.startsWith(PREFIX) && name.endsWith(SUFFIX) && name.length > PREFIX.length + SUFFIX.length)
}
