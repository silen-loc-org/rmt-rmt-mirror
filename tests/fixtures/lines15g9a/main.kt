package demo

// 1. Multi-line chained calls, call args, vararg arrays, templates, and closing lines
class Wrap(val items: List<String>)

fun multiLineCall(a: String, b: String): Wrap =
    Wrap(
        listOf(
            StringBuilder()
                .append(a)
                .append(b)
                .toString(),
            "$a:$b" +
                "-${a.length + 1}x" +
                "-${b.length}"
        )
    )

fun invokeMultiline(f: (String) -> String, x: String): String =
    f(
        x.replace(
            "a",
            "b"
        )
    )

// 2. Inline reified lambda class synthetic bridge line (`current_call_line`)
class Mapper<IN, OUT>(val fn: (IN) -> OUT)

enum class Color { RED, BLUE }

inline fun <reified T : Enum<T>> lookupEnum() = Mapper<String, T>(
    { text -> enumValues<T>().first { it.name.equals(text, ignoreCase = true) } }
)

// 3. Elvis LHS generic checkcast before `dup; ifnonnull`
interface Tx {
    val labels: Map<String, String>
    val group get() = labels["group"] ?: "UNMAPPED"
}

// 4. `if` branch supertype checkcast & 5. `inherited_operator` metadata flag
sealed class Match
class Hit(val msg: String) : Match()
class Miss(val code: Int) : Match()

interface Matcher {
    operator fun invoke(s: String): Match
}

fun makeMatcher(flag: Boolean): Matcher = object : Matcher {
    override fun invoke(s: String) = if (flag) Hit(s) else Miss(404)
}

// 6. Redundant checkcast elimination for `Function0.invoke()` passed to `Object` param (`Pair`)
fun tagPair(src: () -> String): Pair<String, String> = "k" to src()

// 7. `Any?.toString()` on a nullable class receiver with overridden `toString()`
interface Routed {
    val tpl: Wrap?
}

fun showTpl(r: Any): String = if (r is Routed && r.tpl != null) r.tpl.toString() else "none"

// 8. Unexpanded supertype typealias `jvm_descriptor` (`FirJvmSignatureSerializer` rule)
typealias Handler = (req: String) -> String

fun interface Pipe : (Handler) -> Handler

class PipeImpl(private val inner: Pipe) : Pipe {
    override fun invoke(next: Handler) = inner.invoke(next)
}

// 9. Inherited interface default bridge & `$DefaultImpls` type-parameter bound substitution + `@Deprecated` start_line
interface Injector<V, IN> {
    fun <R : IN> inject(value: V, target: R): R = target
}

@Deprecated("old")
interface ReqStore<OUT> : Injector<OUT, String> {
    fun remove(value: OUT): OUT?
}

// 10. Secondary constructor `$default` + primary all-default 0-arg `<init>()` after member functions
class Server(private val port: Int = 8000, val mode: String = "fast") {
    constructor(port: Int = 8000) : this(port, "fast")

    fun describe(): String = "$port:$mode"
}

fun main() {
    println(multiLineCall("A", "b").items)
    println(invokeMultiline({ it }, "aba"))
    println(makeMatcher(true)("ok"))
    println(tagPair { "v" })
    println(showTpl("x"))
    println(PipeImpl(Pipe { it })({ s -> s })("hi"))
    println(Server().describe())
    println(Server(9090).describe())
}
