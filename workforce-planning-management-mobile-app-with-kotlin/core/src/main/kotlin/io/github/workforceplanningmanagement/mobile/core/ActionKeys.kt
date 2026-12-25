// One idempotency key for one action until it succeeds (WPM-R326, WPM-D272). Pure: the clock and the randomness are passed in.
package io.github.workforceplanningmanagement.mobile.core

/**
 * The keys of writes whose outcome is not known. When an answer is lost, the same action again goes out under the same key, and the
 * service replays its first answer instead of doing it twice. Held in memory only (WPM-D227).
 */
public class ActionKeys(private val random: (Int) -> ByteArray, private val nowMillis: () -> Long) {
    private data class Held(val key: String, val since: Long)

    private val held = mutableMapOf<HttpRequest, Held>()

    /** [request] under the key it was first sent under, or a new one. A changed request is another action. */
    public fun keyed(request: HttpRequest): HttpRequest {
        val now = nowMillis()
        held.values.removeAll { now - it.since >= RETRY_WITHIN_MILLIS }
        val key = held.getOrPut(request) { Held(hex(random(KEY_BYTES)), now) }.key
        return request.copy(headers = request.headers + (HEADER to key))
    }

    /** A retry has ten minutes from the most recent failure, including a slow response. */
    public fun failed(request: HttpRequest) {
        held[request]?.let { held[request] = it.copy(since = nowMillis()) }
    }

    /**
     * An action succeeded. Every key is let go: after another change, the same words again may mean "do it again", and a replay would
     * say that it was done when it was not.
     */
    public fun succeeded(): Unit = held.clear()

    public companion object {
        /** The header the service recognises a repeat by (WPM-R132). */
        public const val HEADER: String = "Idempotency-Key"

        /** 128 random bits: 32 characters, within the service's 16 to 64. */
        public const val KEY_BYTES: Int = 16

        /** How long after its first try the same action is still taken as a retry: ten minutes. */
        public const val RETRY_WITHIN_MILLIS: Long = 10 * 60 * 1000

        private fun hex(bytes: ByteArray): String =
            bytes.joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }
    }
}
