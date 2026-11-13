fun label(name: String, times: Int = 2): String = "$name x$times"

fun greet(name: String = "world", times: Int = 2) {
    println("$name $times")
}

fun flag(on: Boolean = true): Boolean = on

private fun shift(value: Int, by: Int = -1): Int = value + by

fun wide(a: Int, b: Int = 1, c: Int = 2, d: Int = 3, e: Int = 4): Int = a + b + c + d + e

fun main() {
    println(label("a"))
    println(label("a", 3))
    greet()
    greet("kt")
    greet("kt", 5)
    println(flag())
    println(shift(3))
    println(wide(1))
    println(wide(1, 2))
    println(wide(1, 2, 3, 4, 5))
}
