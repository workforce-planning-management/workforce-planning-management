// The messages the service and both apps share (WPM-T794). The service's own test answers with these files
// (`tests/enforcement/mobile_contract.rs`), so a change of shape on either side fails a test.
package io.github.workforceplanningmanagement.mobile.core

import kotlinx.serialization.json.JsonElement
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File
import java.time.LocalDate

class ContractTest {
    private fun file(name: String): String = File(System.getProperty("wpm.contracts"), name).readText()

    /** Writes every member, the ones with a default and the unknown ones too, so that nothing the model lacks goes unseen. */
    private val whole = kotlinx.serialization.json.Json { encodeDefaults = true }

    @Test fun everyMemberOfTheTimeOffIsRead() {
        val body = file("time-off.json")
        val timeOff = decodeTimeOff(body)
        assertEquals("a member the service sends is not in the model",
            whole.parseToJsonElement(body), whole.encodeToJsonElement(TimeOff.serializer(), timeOff))
        val annual = timeOff.balances.first { it.kind == "annual" }
        assertEquals(Figure.Days(25), annual.entitledFigure())
        assertEquals(Figure.Days(20), annual.remainingFigure())
        val unpaid = timeOff.balances.first { it.kind == "unpaid" }
        assertEquals("unknown, never zero", Figure.NotRecorded, unpaid.remainingFigure())
        assertNull(timeOff.requests.first { it.kind == "sick" }.reason)
    }

    @Test fun theAppAsksForLeaveInTheWordsTheServiceTakes() {
        val draft = LeaveDraft("annual", LocalDate.of(2025, 11, 3), LocalDate.of(2025, 11, 5), " Family visit ")
        val sent: JsonElement = whole.parseToJsonElement(Leave.encode(Leave.payload(draft)!!))
        assertEquals(whole.parseToJsonElement(file("leave-request.json")), sent)
    }

    @Test fun theAnswerToARequestIsRead() {
        val api = WpmApi("https://wpm.example.org", "t", Transport { HttpResponse(200, file("leave-requested.json")) },
            ActionKeys({ ByteArray(it) }, { 0 }))
        val payload = LeaveRequestPayload("annual", LocalDate.of(2025, 11, 3), LocalDate.of(2025, 11, 5))
        assertEquals(ApiResult.Ok(LeaveAsked(belowBalance = false)), api.requestLeave(payload))
        assertEquals("the member is there, not its default",
            setOf("pid", "days", "negative_balance"),
            (whole.parseToJsonElement(file("leave-requested.json")) as kotlinx.serialization.json.JsonObject).keys)
    }

    @Test fun aRefusalIsReadInTheServicesWords() {
        val refused = WpmApi.interpret(HttpResponse(422, file("refused.json"))) { } as ApiResult.Refused
        assertEquals(
            ProblemDetails(422, "unprocessable", "Unprocessable Entity", "end_on 2025-11-01 is before start_on 2025-11-03"),
            refused.problem,
        )
    }
}
