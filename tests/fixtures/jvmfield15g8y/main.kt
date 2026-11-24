package demo

import java.net.http.HttpClient
import java.net.http.HttpClient.Version.HTTP_1_1
import java.nio.ByteBuffer

class Status(val code: Int, val text: String) {
    companion object {
        val RANGE = 200..299
        @JvmField val OK = Status(200, "OK")
        val all: List<Status> by lazy { listOf(OK) }
        fun count(): Int = all.size
    }
}

interface Body {
    val size: Int
    val label: String get() = "body:$size"

    companion object {
        @JvmStatic
        @JvmName("create")
        operator fun invoke(buf: ByteBuffer): Body = SimpleBody(buf)

        @JvmField
        val EMPTY: Body = SimpleBody(ByteBuffer.allocate(0))
    }
}

class SimpleBody(private val buf: ByteBuffer) : Body {
    override val size: Int get() = buf.remaining()
}

sealed class Failure(val tag: String) {
    abstract val meta: String
}

data class Invalid(override val meta: String) : Failure("invalid") {
    override fun toString(): String = "$tag:$meta"
}

fun interface Matcher {
    operator fun invoke(a: String, b: String): Boolean
    companion object {
        val Exact = Matcher { a, b -> a == b }
    }
}

fun interface Filter : (Handler) -> Handler {
    companion object
}
typealias Handler = (String) -> String

val Filter.Companion.NoOp get() = Filter { it }

fun Filter.then(next: Filter): Filter = Filter { h -> this(next(h)) }

fun Filter.thenIf(pred: (String) -> Boolean, f: Filter): Filter = then(Filter { next ->
    { s ->
        if (pred(s)) f(next)(s) else next(s)
    }
})

fun Filter.thenIfNot(pred: (String) -> Boolean, f: Filter): Filter = thenIf({ !pred(it) }, f)

interface Msg {
    val body: String
}
interface Req : Msg {
    val path: String
}
class SimpleReq(override val path: String, override val body: String) : Req

fun <T : Msg> T.tagged(): T = this

fun pathOf(r: Req): String = r.tagged().path

interface Route {
    fun withPrefix(prefix: String): Route
}
class MyRoute(val base: String) : Route {
    override fun withPrefix(prefix: String): MyRoute = MyRoute(prefix + base)
}

fun javaClient(): HttpClient = HttpClient.newBuilder().version(HTTP_1_1).build()

fun main() {
    println(Status.OK.code)
    println(Status.count())
    println(Body.EMPTY.label)
    println(Body(ByteBuffer.allocate(2)).size)
    println(Invalid("x").toString())
    println(Matcher.Exact("a", "a"))
    val f = Filter.NoOp.thenIfNot({ it.isEmpty() }, Filter { n -> { n(it) + "!" } })
    println(f { it }("hi"))
    println(pathOf(SimpleReq("/a", "b")))
    println(MyRoute("/x").withPrefix("/p").base)
    println(javaClient().version())
}
