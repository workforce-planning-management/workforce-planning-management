// The view model's sequences with a fake transport: sign-in, 401, one send per tap (WPM-R281, WPM-R283).
package io.github.workforceplanningmanagement.mobile

import io.github.workforceplanningmanagement.mobile.core.AddressProblem
import io.github.workforceplanningmanagement.mobile.core.ManagedProblem
import io.github.workforceplanningmanagement.mobile.core.HttpRequest
import io.github.workforceplanningmanagement.mobile.core.HttpResponse
import io.github.workforceplanningmanagement.mobile.core.LeaveDraft
import io.github.workforceplanningmanagement.mobile.core.SignIn
import io.github.workforceplanningmanagement.mobile.core.Transport
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestDispatcher
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.IOException
import java.time.LocalDate
import kotlin.coroutines.CoroutineContext

@OptIn(ExperimentalCoroutinesApi::class)
class AppViewModelTest {
    private class MemoryTokens(var token: String? = null, private val keeps: Boolean = true) : TokenStore {
        override fun load() = token
        override fun save(token: String): Boolean {
            if (keeps) this.token = token
            return keeps
        }
        override fun clear() { token = null }
    }

    private class MemoryAddresses(var address: String? = null) : AddressStore {
        override fun load() = address
        override fun save(baseUrl: String) { address = baseUrl }
        override fun clear() { address = null }
    }

    private val sent = mutableListOf<HttpRequest>()
    private var respond: (HttpRequest) -> HttpResponse = { HttpResponse(200, TIME_OFF_JSON) }
    private val transport = Transport { sent += it; respond(it) }
    private val dispatcher = UnconfinedTestDispatcher()
    // Different bytes at every draw, as the real source gives: with constant ones, "the same key again" proves nothing.
    private var draws = 0
    private val random: (Int) -> ByteArray = { n -> ByteArray(n) { (++draws).toByte() } }

    @Before fun main() = Dispatchers.setMain(dispatcher)
    @After fun reset() = Dispatchers.resetMain()

    private fun vm(
        tokens: TokenStore = MemoryTokens(),
        addresses: AddressStore = MemoryAddresses(),
        managed: Map<String, Any?>? = null,
    ) = AppViewModel(tokens, addresses, transport, dispatcher, { TODAY }, random, managed = { managed })

    @Test fun aPresetAddressSkipsTheConnectScreen() {
        val addresses = MemoryAddresses()
        val v = vm(addresses = addresses, managed = mapOf("deployment_url" to "https://wpm.example.org"))
        assertEquals("https://wpm.example.org", v.state.value.baseUrl)
        assertFalse(v.state.value.addressLocked)
        assertEquals("https://wpm.example.org", addresses.address)
    }

    @Test fun aLockedAddressCannotBeChanged() {
        val v = vm(managed = mapOf("deployment_url" to "https://wpm.example.org", "deployment_locked" to true))
        assertTrue(v.state.value.addressLocked)
        v.connect("https://other.example.org")
        assertEquals("https://wpm.example.org", v.state.value.baseUrl)
        v.changeAddress()
        assertEquals("the address stays; only the token goes", "https://wpm.example.org", v.state.value.baseUrl)
    }

    @Test fun aChangedPresetDropsTheTokenAndAnUnchangedOneKeepsIt() {
        val kept = MemoryTokens("t")
        vm(kept, MemoryAddresses("https://wpm.example.org"), mapOf("deployment_url" to "https://wpm.example.org"))
        assertEquals("t", kept.token)
        val moved = MemoryTokens("t")
        val v = vm(moved, MemoryAddresses("https://wpm.example.org"), mapOf("deployment_url" to "https://new.example.org"))
        assertNull("a token for another deployment is not kept", moved.token)
        assertFalse(v.state.value.signedIn)
    }

    @Test fun anInvalidSettingStopsTheAppAndNamesIt() {
        val tokens = MemoryTokens("t")
        val v = vm(tokens, MemoryAddresses("https://wpm.example.org"), mapOf("deployment_url" to "http://wpm.example.org"))
        assertEquals(ManagedProblem.DeploymentUrl(AddressProblem.InsecureScheme), v.state.value.managedProblem)
        assertNull("no fallback to the saved address", v.state.value.baseUrl)
        assertEquals("nothing is deleted because of a setting", "t", tokens.token)
        assertEquals(
            ManagedProblem.DeploymentLocked,
            vm(managed = mapOf("deployment_url" to "https://wpm.example.org", "deployment_locked" to "maybe")).state.value.managedProblem,
        )
    }

    @Test fun noManagedSettingsBehavesAsBefore() {
        val v = vm()
        assertNull(v.state.value.managedProblem)
        assertFalse(v.state.value.addressLocked)
        assertNull(v.state.value.baseUrl)
    }

    @Test fun aRefusedAddressSendsNothing() {
        val v = vm()
        v.connect("http://wpm.example.org")
        assertEquals(AddressProblem.InsecureScheme, v.state.value.addressProblem)
        assertNull(v.state.value.baseUrl)
        assertTrue(sent.isEmpty())
    }

    @Test fun anAcceptedAddressIsKept() {
        val addresses = MemoryAddresses()
        val v = vm(addresses = addresses)
        v.connect("https://wpm.example.org/")
        assertEquals("https://wpm.example.org", addresses.address)
        assertEquals("https://wpm.example.org", v.state.value.baseUrl)
    }

    @Test fun aSignedInStartLoadsTheYear() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        assertEquals("https://wpm.example.org/api/me/time-off?year=2026", sent.single().url)
        assertEquals(5, v.state.value.timeOff?.requests?.size)
    }

    @Test fun signInExchangesTheCodeWithTheVerifier() {
        val tokens = MemoryTokens()
        val v = vm(tokens, MemoryAddresses("https://wpm.example.org"))
        respond = { r ->
            if (r.url.endsWith("/api/auth/token")) HttpResponse(200, """{"access_token":"v4.public.abc"}""")
            else HttpResponse(200, TIME_OFF_JSON)
        }
        val url = v.startSignIn()!!
        val state = SignIn.parseQuery(url.substringAfter('?'))["state"]!!
        v.completeSignIn("wpm-mobile://signin?code=c1&state=$state")
        assertEquals("v4.public.abc", tokens.token)
        assertTrue(v.state.value.signedIn)
        val exchange = sent.first()
        assertEquals("c1", SignIn.parseQuery(exchange.body)["code"])
        assertEquals("Bearer v4.public.abc", sent.last().headers["Authorization"])
    }

    /** Starts a sign-in whose token answer waits until the returned dispatcher is run. */
    private fun exchanging(tokens: TokenStore, addresses: AddressStore): Pair<AppViewModel, TestDispatcher> {
        val io = StandardTestDispatcher()
        val v = AppViewModel(tokens, addresses, transport, io, { TODAY }, { n -> ByteArray(n) { 7 } })
        respond = { r ->
            if (r.url.endsWith("/api/auth/token")) HttpResponse(200, """{"access_token":"TOKEN-OF-A"}""")
            else HttpResponse(200, TIME_OFF_JSON)
        }
        val url = v.startSignIn()!!
        val state = SignIn.parseQuery(url.substringAfter('?'))["state"]!!
        v.completeSignIn("wpm-mobile://signin?code=c1&state=$state")
        return v to io
    }

    @Test fun aTokenThatArrivesAfterTheAddressChangedIsDropped() {
        // While the exchange is out, the person connects somewhere else, or only clears the address and connects later.
        for (connectFirst in listOf(true, false)) {
            sent.clear()
            val tokens = MemoryTokens()
            val (v, io) = exchanging(tokens, MemoryAddresses("https://a.example.org"))
            v.changeAddress()
            if (connectFirst) v.connect("https://b.example.org")
            io.scheduler.advanceUntilIdle()
            if (!connectFirst) v.connect("https://b.example.org")
            io.scheduler.advanceUntilIdle()
            assertFalse(v.state.value.signedIn)
            assertNull(tokens.token)
            assertTrue(sent.none { it.url.startsWith("https://b.") })
        }
    }

    @Test fun aTokenFoundWithNoAddressIsNotSentToTheOneConnectedNext() {
        val tokens = MemoryTokens("TOKEN-OF-A")
        val v = vm(tokens, MemoryAddresses())
        v.connect("https://b.example.org")
        assertNull(tokens.token)
        assertFalse(v.state.value.signedIn)
        v.load()
        assertTrue(sent.isEmpty())
    }

    @Test fun connectingAnotherAddressDropsTheToken() {
        val tokens = MemoryTokens("TOKEN-OF-A")
        val v = vm(tokens, MemoryAddresses("https://a.example.org"))
        sent.clear()
        v.connect("https://b.example.org")
        assertNull(tokens.token)
        assertFalse(v.state.value.signedIn)
        v.load()
        assertTrue(sent.isEmpty())
    }

    @Test fun aForeignStateIsRefused() {
        val tokens = MemoryTokens()
        val v = vm(tokens, MemoryAddresses("https://wpm.example.org"))
        v.startSignIn()
        v.completeSignIn("wpm-mobile://signin?code=c1&state=forged")
        assertEquals(Notice.StateMismatch, v.state.value.notice)
        assertNull(tokens.token)
        assertTrue(sent.isEmpty())
    }

    @Test fun aReturnWithNoSignInStartedIsRefused() {
        val v = vm(addresses = MemoryAddresses("https://wpm.example.org"))
        v.completeSignIn("wpm-mobile://signin?code=c1&state=x")
        assertEquals(Notice.SignInFailed, v.state.value.notice)
    }

    @Test fun a401SignsOutAndSaysSo() {
        val tokens = MemoryTokens("expired")
        respond = { HttpResponse(401, "") }
        val v = vm(tokens, MemoryAddresses("https://wpm.example.org"))
        assertNull(tokens.token)
        assertFalse(v.state.value.signedIn)
        assertEquals(Notice.SignedOutExpired, v.state.value.notice)
    }

    @Test fun signOutDeletesTheToken() {
        val tokens = MemoryTokens("t")
        val v = vm(tokens, MemoryAddresses("https://wpm.example.org"))
        v.signOut()
        assertNull(tokens.token)
        assertNull(v.state.value.timeOff)
    }

    @Test fun aLateRefreshCannotReplaceASameYearSubmission() {
        for (status in listOf(200, 503)) {
            // Hold the first read on the IO dispatcher and finish the POST and reload first.
            val pending = mutableListOf<Runnable>()
            val io = object : CoroutineDispatcher() {
                override fun dispatch(context: CoroutineContext, block: Runnable) { pending.add(block) }
            }
            val v = AppViewModel(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"),
                transport, io, { TODAY }, random)
            respond = { HttpResponse(200, TIME_OFF_JSON) }
            pending.removeAt(0).run()
            v.load()
            v.openRequestLeave()
            v.updateDraft(LeaveDraft("annual", LocalDate.of(2026, 12, 21), LocalDate.of(2026, 12, 23)))
            v.sendLeave()
            respond = { HttpResponse(201, """{"pid":"new","days":3}""") }
            pending.removeAt(1).run()
            respond = { HttpResponse(200, TIME_OFF_JSON.replace("past-approved", "new")) }
            pending.removeAt(1).run()
            val newest = v.state.value
            assertEquals(Notice.LeaveSent, newest.notice)
            assertEquals("new", newest.timeOff!!.requests.first().pid)
            respond = { HttpResponse(status, TIME_OFF_JSON) }
            pending.removeAt(0).run()
            assertEquals(newest, v.state.value)
        }
    }

    @Test fun aLeaveRequestIsSentOnceAndTheYearReloaded() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        sent.clear()
        respond = { HttpResponse(201, "{}") }
        v.openRequestLeave()
        v.updateDraft(LeaveDraft("annual", LocalDate.of(2026, 12, 21), LocalDate.of(2026, 12, 23)))
        v.sendLeave()
        assertEquals("POST", sent.first().method)
        assertEquals(Notice.LeaveSent, v.state.value.notice)
        assertEquals(Screen.TimeOff, v.state.value.screen)
        assertEquals(2, sent.size) // the request, then the reload
    }

    /** A view model signed in as "first" whose calls wait until the scheduler is run. */
    private fun held(tokens: TokenStore): Pair<AppViewModel, TestDispatcher> {
        val io = StandardTestDispatcher()
        val v = AppViewModel(
            tokens, MemoryAddresses("https://wpm.example.org"), transport, io, { TODAY }, random,
        )
        io.scheduler.advanceUntilIdle()
        return v to io
    }

    /** Signs out and in again while a call is out, then lets it be answered with [status]; reads answer as usual. */
    private fun answeredAfterAnotherSignIn(status: Int, call: (AppViewModel) -> Unit): Pair<AppViewModel, MemoryTokens> {
        val tokens = MemoryTokens("first")
        val (v, io) = held(tokens)
        call(v)
        v.signOut()
        v.useToken("second")
        respond = { r ->
            if (r.headers["Authorization"] == "Bearer first") HttpResponse(status, if (status == 401) "" else "{}")
            else HttpResponse(200, TIME_OFF_JSON)
        }
        io.scheduler.advanceUntilIdle()
        return v to tokens
    }

    private fun send(v: AppViewModel) {
        v.openRequestLeave()
        v.updateDraft(LeaveDraft("annual", LocalDate.of(2026, 12, 21), LocalDate.of(2026, 12, 23)))
        v.sendLeave()
    }

    private fun cancel(v: AppViewModel) = v.cancel("11111111-1111-1111-1111-111111111111")

    @Test fun aFailedCancelIsSaidOnItsRequest() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        respond = { r ->
            if (r.method == "GET") HttpResponse(200, TIME_OFF_JSON)
            else HttpResponse(422, """{"status":422,"code":"unprocessable","detail":"it has started"}""")
        }
        cancel(v)
        assertEquals("11111111-1111-1111-1111-111111111111" to Failure.Refused(422, "it has started"), v.state.value.cancelFailure)
        assertNull("not at the top of the screen, away from the request", v.state.value.loadFailure)
        v.load()
        assertNull(v.state.value.cancelFailure)
    }

    @Test fun aLateAnswerToAWriteDoesNotEndTheNextSession() {
        for (write in listOf(::send, ::cancel)) {
            val (v, tokens) = answeredAfterAnotherSignIn(401, write)
            assertTrue(v.state.value.signedIn)
            assertEquals("second", tokens.token)
            assertNull(v.state.value.notice)
        }
    }

    @Test fun aLateSuccessIsNotShownToTheNextSession() {
        for (write in listOf(::send, ::cancel)) {
            val (v, _) = answeredAfterAnotherSignIn(if (write == ::send) 201 else 200, write)
            assertNull(v.state.value.notice)
            assertFalse(v.state.value.sending)
        }
    }

    @Test fun aLateAnswerToAReadIsDropped() {
        val (v, tokens) = answeredAfterAnotherSignIn(401) { it.load() }
        assertTrue(v.state.value.signedIn)
        assertEquals("second", tokens.token)

        respond = { HttpResponse(200, TIME_OFF_JSON) }
        val (out, io) = held(MemoryTokens("first"))
        out.load()
        out.signOut()
        io.scheduler.advanceUntilIdle()
        assertNull("nothing is kept for a session that has ended", out.state.value.timeOff)
    }

    @Test fun aSignInThatCannotBeSavedStillSignsInAndSaysSo() {
        val v = vm(MemoryTokens(keeps = false), MemoryAddresses("https://wpm.example.org"))
        v.useToken("t")
        assertTrue(v.state.value.signedIn)
        assertEquals(Notice.SignInNotSaved, v.state.value.notice)
        assertEquals("Bearer t", sent.last().headers["Authorization"])
        assertNotNull("the year is loaded with the token in use", v.state.value.timeOff)
        v.signOut()
        assertFalse(v.state.value.signedIn)
        sent.clear()
        v.load()
        assertTrue("nothing is sent once signed out", sent.isEmpty())
    }

    @Test fun leaveInAnotherYearShowsThatYearAndTheBalanceWarning() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        respond = { if (it.method == "POST") HttpResponse(201, """{"pid":"p","days":3,"negative_balance":true}""") else HttpResponse(200, TIME_OFF_JSON) }
        v.openRequestLeave()
        v.updateDraft(LeaveDraft("annual", LocalDate.of(2027, 1, 4), LocalDate.of(2027, 1, 6)))
        v.sendLeave()
        assertEquals(2027, v.state.value.year)
        assertEquals("https://wpm.example.org/api/me/time-off?year=2027", sent.last().url)
        assertEquals(Notice.LeaveSentBelowBalance, v.state.value.notice)
    }

    @Test fun aLostAnswerIsRetriedUnderTheSameKey() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        sent.clear()
        respond = { throw IOException("the answer was lost") }
        v.openRequestLeave()
        v.updateDraft(LeaveDraft("annual", LocalDate.of(2026, 12, 21), LocalDate.of(2026, 12, 23)))
        v.sendLeave()
        assertEquals(Failure.Unreachable, v.state.value.sendFailure)
        respond = { HttpResponse(201, "{}") }
        v.sendLeave()
        assertEquals(Notice.LeaveSent, v.state.value.notice)
        val keys = sent.filter { it.method == "POST" }.map { it.headers["Idempotency-Key"] }
        assertEquals(2, keys.size)
        assertNotNull(keys[0])
        assertEquals(keys[0], keys[1])
        // A request made after that one was answered is another action, under another key.
        v.openRequestLeave()
        v.updateDraft(LeaveDraft("annual", LocalDate.of(2026, 12, 21), LocalDate.of(2026, 12, 23)))
        v.sendLeave()
        assertFalse(keys[0] == sent.last { it.method == "POST" }.headers["Idempotency-Key"])
    }

    @Test fun anIncompleteDraftSendsNothing() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        sent.clear()
        v.updateDraft(LeaveDraft(kind = "annual"))
        v.sendLeave()
        assertTrue(sent.isEmpty())
    }

    @Test fun aRefusalIsShownAsTheServiceWroteIt() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        respond = { HttpResponse(422, """{"status":422,"code":"unprocessable","detail":"not enough annual leave"}""") }
        v.openRequestLeave()
        v.updateDraft(LeaveDraft("annual", LocalDate.of(2026, 12, 21), LocalDate.of(2026, 12, 23)))
        v.sendLeave()
        assertEquals(Failure.Refused(422, "not enough annual leave"), v.state.value.sendFailure)
        assertEquals(Screen.RequestLeave, v.state.value.screen)
        assertFalse(v.state.value.sending)
    }

    @Test fun theYearMovesAndReloads() {
        val v = vm(MemoryTokens("t"), MemoryAddresses("https://wpm.example.org"))
        v.previousYear()
        assertEquals(2025, v.state.value.year)
        assertEquals("https://wpm.example.org/api/me/time-off?year=2025", sent.last().url)
    }
}
