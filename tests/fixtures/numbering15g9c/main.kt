package demo

// 1. `protected val` getter (`ACC_PROTECTED`, metadata `flags: 516`)
open class Spec(protected val meta: String) {
    fun describe(): String = meta
}

// 2. Data class with all-default primary constructor (`<init>()` after `data::members`) +
// `internal` data class property (`component1$main` mangling) + `Int.compareTo` -> `Intrinsics.compare`
data class Style(val fg: String = "black", val bg: String = "white")

data class Ranked(internal val priority: Int, val label: String) : Comparable<Ranked> {
    override fun compareTo(other: Ranked): Int = priority.compareTo(other.priority)
}

// 3. SAM `fun interface` returning `Unit` (`void` lambda method)
fun interface Validator {
    operator fun invoke(expected: String, actual: String)

    companion object {
        val Strict = Validator { expected, actual ->
            if (expected != actual) throw IllegalArgumentException("$expected != $actual")
        }
    }
}

// 4. `when` branch supertype/covariant-override `checkcast`
interface Handler {
    fun withPrefix(p: String): Handler
}

class Impl(val tag: String) : Handler {
    override fun withPrefix(p: String): Handler = Impl("$p/$tag")
}

fun wrap(h: Any, p: String): Handler = when (h) {
    is Impl -> h.withPrefix(p)
    else -> Impl(p)
}

// 5. Single-condition `when (x) { 443 -> ...; else -> ... }` on nullable `Int?` (`Integer.intValue` unbox)
class Endpoint(val port: Int?)

fun scheme(e: Endpoint): String = when (e.port) {
    443 -> "https"
    else -> "http"
}

// 6. `when` on enum inside an instance class (`<Class>$WhenMappings`)
enum class State { OPEN, CLOSED }

class Gate(private val state: State) {
    fun label(): String = when (state) {
        State.OPEN -> "open"
        State.CLOSED -> "closed"
    }
}

// 7. Unified source-order local-class & default-param-first lambda/reference numbering +
// `$default` `EnclosingMethod` on callable reference in default parameter
interface ClockLike {
    fun now(): Long
}

class FixedClock(private val t: Long) : ClockLike {
    override fun now(): Long = t
}

interface Provider {
    fun get(): Long
}

fun makeProvider(clock: ClockLike): Provider = makeProvider(clock::now)

fun makeProvider(src: () -> Long): Provider = object : Provider {
    override fun get(): Long = src()
}

object HandlerFactory {
    fun wrap(
        clock: ClockLike,
        labeler: (String) -> String = { it },
        sink: (String) -> Unit
    ): () -> Unit = wrap(clock::now, labeler, sink)

    fun wrap(
        src: () -> Long,
        labeler: (String) -> String = { it },
        sink: (String) -> Unit
    ): () -> Unit = {
        sink(labeler(src().toString()))
    }

    fun safe(onError: (Throwable) -> String = ::fallback): () -> String = {
        try {
            "ok"
        } catch (e: Throwable) {
            onError(e)
        }
    }

    fun fallback(e: Throwable): String = e.message ?: "err"
}

// 8. Companion property read from inside companion calls getter (not `getfield`),
// and extension lambda receiver LVT named `<this>`.
class Token(val value: String) {
    companion object {
        val KEY = "token"
        fun read(): String = KEY
        fun format(t: Token): String {
            val f: Token.() -> String = { "$KEY:$value" }
            return t.f()
        }
    }
}

fun main() {
    println(Spec("m").describe())
    println(Style())
    println(Ranked(1, "a").compareTo(Ranked(2, "b")))
    Validator.Strict("a", "a")
    println(wrap(Impl("x"), "p"))
    println(scheme(Endpoint(443)))
    println(Gate(State.OPEN).label())
    println(makeProvider(FixedClock(42)).get())
    HandlerFactory.wrap(FixedClock(7)) { println(it) }()
    println(HandlerFactory.safe()())
    println(Token.format(Token("v")))
}
