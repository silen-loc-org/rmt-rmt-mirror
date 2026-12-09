fun twice(x: Any): Int = if (x is Int) x * 2 else -1

fun check(x: Any): String {
    if (x is Int) return "i:" + (x + 10)
    if (x is Long) return "l:" + (x - 1L)
    return "n"
}

fun main() {
    println(twice(21))
    println(twice("x"))
    println(check(5))
    println(check(6L))
    println(check(7.0))
}
