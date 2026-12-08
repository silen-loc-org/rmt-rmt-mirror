fun take(f: (Int) -> Int) = f(1)

fun first() = take { it + 1 }

val handler: (Int) -> Int = { it * 2 }

fun second() = take { it + 3 }

fun main() {
    println(first())
    println(handler(2))
    println(second())
}
