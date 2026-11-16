fun parse(s: String): Int = try {
    s.length + 1
} catch (e: IllegalStateException) {
    0
}

fun main() {
    println(parse("abc"))
}
