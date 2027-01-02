package com.faketoys.photomosaic.export

/**
 * Pure-JVM classification and dispatch for pending export destinations recorded in the journal.
 *
 * MediaStore rows are removed with `ContentResolver.delete`, while SAF documents created through
 * `ACTION_CREATE_DOCUMENT` must be removed with `DocumentsContract.deleteDocument`. Keeping the dispatch
 * independent of Android statics lets both branches be verified deterministically on the JVM.
 */
internal object PendingUriClassifier {
    fun isSafDocumentUri(uri: String): Boolean {
        val schemeSeparator = uri.indexOf("://")
        if (schemeSeparator < 0) return false
        val remainder = uri.substring(schemeSeparator + 3)
        val pathStart = remainder.indexOf('/')
        if (pathStart < 0) return false
        val authority = remainder.substring(0, pathStart).substringBefore(':')
        val path = remainder.substring(pathStart)
        return path.startsWith("/document/") ||
            path.startsWith("/tree/") ||
            authority == "com.android.providers.documents" ||
            authority.endsWith(".documents")
    }
}

internal class PendingUriDeleteRouter(
    private val deleteSafDocument: (String) -> Boolean,
    private val deleteMediaRow: (String) -> Boolean,
) {
    fun delete(uri: String): Boolean =
        if (PendingUriClassifier.isSafDocumentUri(uri)) deleteSafDocument(uri) else deleteMediaRow(uri)
}
