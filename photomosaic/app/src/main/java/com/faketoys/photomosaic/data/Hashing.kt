package com.faketoys.photomosaic.data

import java.security.MessageDigest

/** SHA-256 of the source URI string, lowercase hex. Used only for dedup, never as a read handle. */
internal fun sha256Hex(value: String): String {
    val digest = MessageDigest.getInstance("SHA-256").digest(value.toByteArray(Charsets.UTF_8))
    val hex = "0123456789abcdef"
    val out = CharArray(digest.size * 2)
    for (i in digest.indices) {
        val b = digest[i].toInt() and 0xFF
        out[i * 2] = hex[b ushr 4]
        out[i * 2 + 1] = hex[b and 0x0F]
    }
    return String(out)
}
