package demo

typealias Entry = Pair<String, String?>
typealias Entries = List<Entry>
typealias Form = Entries
typealias Handler = (req: String) -> String
typealias Ev = (String) -> Unit
typealias Check<T> = (T) -> Boolean

fun interface Filter : (Handler) -> Handler
fun interface EvFilter : (Ev) -> Ev

interface Srv : AutoCloseable {
    val entries: Entries
}

class Bad(msg: String) : IllegalArgumentException(msg)

@Deprecated("old object")
object Legacy {
    fun run(f: String.(x: Int) -> Unit, s: String) = s.f(1)
}

data class Cfg(
    val name: String,
    val flag: Boolean = false,
    val check: Check<String>? = null
) {
    @Suppress("unused")
    companion object {
        val DEFAULT =
            Cfg("a")
    }
}

interface Box {
    fun get(): Int
}

fun makeBox(seed: String): Box = object : Box {
    private val f: (String) -> Int = String::length
    override fun get(): Int = f(seed)
}

fun Form.countItems(): Int = size

fun joinPairs(vararg items: Pair<String, String?>): Int = items.size

fun fmt(a: Int, b: Int): String = "${a}xx" + ".${b}"

fun main() {
    val h: Handler = { it }
    val f = Filter { next -> { next(it) } }
    println(f(h)("ok"))
    println(Bad("err").message)
    println(Cfg.DEFAULT.name)
    println(makeBox("hello").get())
    println(listOf("k" to "v").countItems())
    println(joinPairs("a" to "b"))
    println(fmt(2, 200))
}
