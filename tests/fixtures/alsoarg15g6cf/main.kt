typealias Fn = (String) -> Unit

fun a(s: String, other: Fn): String = s.also(other)

fun b(s: String): String = s.also(sink)

val sink: Fn = { println(it) }

fun Fn.c(s: String): String = s.also(this)

fun main() {
    a("x") { println(it) }
    b("y")
    val f: Fn = { println(it) }
    f.c("z")
}
