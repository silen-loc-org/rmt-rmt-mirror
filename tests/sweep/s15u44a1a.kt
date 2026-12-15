// Inlined `let` on a local receiver as a local's initializer, with and without later locals and inline calls.
fun lengthOf(text: String?): Int? {
    val c = text?.let { it.length }
    println(c)
    return c
}

fun mapped(text: String?) {
    val c = text?.let { it.uppercase() }
    println(c)
    println(listOf(1, 2).map { it + 1 })
}

fun later(text: String?) {
    val n = 3
    val c = text?.let { it.length + n }
    println(c)
    val m = c?.let { it * 2 }
    println(m)
}

fun main() {
    println(lengthOf("abc"))
    println(lengthOf(null))
    mapped("xy")
    mapped(null)
    later("hello")
    later(null)
}
