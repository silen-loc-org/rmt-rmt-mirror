// The catch parameter takes the slot after the varargs array of `listOf(1, 2)` (kept by kotlinc), not
// the slot the array held. Pending: the rule is not derived yet.
fun eval(s: String): Int = if (s.isEmpty()) throw IllegalArgumentException("empty") else s.length

fun main() {
    val x = listOf(1, 2)
    println(x)
    try {
        eval("")
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
}
