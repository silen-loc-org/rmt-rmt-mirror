import java.util.concurrent.atomic.AtomicReference

class Codec(val read: (String) -> Int, val show: (Int) -> String)

fun count(s: String, f: (String) -> Int): Int = f(s)

// A delegate's classes are named after the property, from `$2`; a lambda's after the lambda.
val CODEC by lazyOf(Codec({ count(it, String::length) }, { n -> count(n.toString(), String::length).toString() }))

val PLAIN by lazyOf(Codec(String::length, { it.toString() }))

// A top-level initializer's classes are enclosed by the facade alone.
val DIRECT = Codec({ count(it, String::length) }, Int::toString)

fun local(): Int {
    val g = { s: String -> count(s, String::length) }
    return g("a") + count("ab", String::length)
}

class Box {
    val codec = Codec({ count(it, String::length) }, { it.toString() })
    val lazyCodec by lazyOf(Codec(String::length, { it.toString() }))

    fun run(): Int {
        val q = { s: String -> count(s, String::length) }
        return q("abc")
    }
}

fun interface Handler {
    fun handle(s: String): Int
}

class Worker(val f: (String) -> Int) {
    fun work(s: String) = f(s)
}

fun handler(): Handler = Handler { s ->
    val worker = Worker(String::length)
    worker.work(s)
}

class Mapper(val prefix: String) {
    fun apply(s: String): String = prefix + s
}

fun mapAll(xs: List<String>, m: Mapper): List<String> = xs.map(m::apply)

fun main() {
    println(CODEC.read("abc"))
    println(PLAIN.show(3))
    println(DIRECT.read("ab"))
    println(local())
    println(Box().run())
    println(Box().lazyCodec.read("x"))
    println(handler().handle("abcd"))
    println(mapAll(listOf("a", "b"), Mapper("x")))
    val r = AtomicReference<String>("v")
    println(r.get())
}
