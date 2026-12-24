// A request as it goes over a socket, and what comes back (WPM-R280, WPM-T794).
package io.github.workforceplanningmanagement.mobile

import io.github.workforceplanningmanagement.mobile.core.HttpRequest
import io.github.workforceplanningmanagement.mobile.core.HttpResponse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread

/** A service on this machine that gives every request the same answer and keeps what it was sent. */
private class LocalService(private val answer: String) : AutoCloseable {
    private val socket = ServerSocket(0, 5, InetAddress.getLoopbackAddress())
    val requests = CopyOnWriteArrayList<String>()
    val url = "http://127.0.0.1:${socket.localPort}/api/me/time-off"

    init {
        thread(isDaemon = true) {
            while (!socket.isClosed) runCatching { socket.accept().use { serve(it) } }
        }
    }

    private fun serve(connection: Socket) {
        val input = connection.getInputStream()
        val bytes = java.io.ByteArrayOutputStream()
        while (!bytes.toString("UTF-8").contains("\r\n\r\n")) bytes.write(input.read().also { if (it < 0) return })
        val length = Regex("(?i)content-length: (\\d+)").find(bytes.toString("UTF-8"))?.groupValues?.get(1)?.toInt() ?: 0
        repeat(length) { bytes.write(input.read()) }
        requests += bytes.toString("UTF-8")
        connection.getOutputStream().write(answer.toByteArray())
    }

    override fun close() = socket.close()
}

class HttpUrlTransportTest {
    private fun answer(status: String, body: String, header: String = "") =
        "HTTP/1.1 $status\r\n${header}Content-Length: ${body.toByteArray().size}\r\nConnection: close\r\n\r\n$body"

    @Test fun aRequestGoesOutWholeAndItsAnswerComesBack() = LocalService(answer("200 OK", "José")).use { service ->
        val headers = mapOf("Authorization" to "Bearer t", "Accepts-version" to "1.0", "Idempotency-Key" to "k")
        val back = HttpUrlTransport().send(HttpRequest("POST", service.url, headers, """{"reason":"visita a José"}"""))
        assertEquals(HttpResponse(200, "José"), back)
        val sent = service.requests.single()
        assertTrue(sent, sent.startsWith("POST /api/me/time-off HTTP/1.1\r\n"))
        headers.forEach { (name, value) -> assertTrue("$name is missing", sent.contains("\r\n$name: $value\r\n")) }
        assertTrue(sent, sent.endsWith("""{"reason":"visita a José"}"""))
    }

    @Test fun aRefusalIsAnAnswer() {
        LocalService(answer("422 Unprocessable Entity", "words")).use {
            assertEquals(HttpResponse(422, "words"), HttpUrlTransport().send(HttpRequest("GET", it.url)))
        }
        LocalService(answer("401 Unauthorized", "")).use {
            assertEquals(HttpResponse(401, ""), HttpUrlTransport().send(HttpRequest("GET", it.url)))
        }
    }

    @Test fun aRedirectIsNotFollowed() = LocalService(answer("200 OK", "{}")).use { elsewhere ->
        LocalService(answer("302 Found", "", "Location: ${elsewhere.url}\r\n")).use { service ->
            val back = HttpUrlTransport().send(HttpRequest("GET", service.url, mapOf("Authorization" to "Bearer t")))
            assertEquals(302, back.status)
            assertEquals("the token went to another address", emptyList<String>(), elsewhere.requests)
        }
    }

    @Test fun noAnswerIsAnIoException() {
        LocalService("").use { service ->
            assertThrows(IOException::class.java) { HttpUrlTransport(2_000).send(HttpRequest("GET", service.url)) }
        }
        val closed = LocalService("").also { it.close() }
        assertThrows(IOException::class.java) { HttpUrlTransport(2_000).send(HttpRequest("GET", closed.url)) }
    }
}
