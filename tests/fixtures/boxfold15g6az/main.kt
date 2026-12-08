fun make(): List<String> = listOf("q")

fun a(xs: List<String>): List<String> = xs.fold(make()) { list, s -> list + s }

fun b(xs: List<String>, extra: String): List<String> = xs.fold(make()) { list, s -> list + (s + extra) }

fun c(xs: List<String>): Int = xs.fold(0) { n, s -> n + s.length }

fun main() {
    println(a(listOf("x")))
    println(b(listOf("x"), "!"))
    println(c(listOf("x")))
}
