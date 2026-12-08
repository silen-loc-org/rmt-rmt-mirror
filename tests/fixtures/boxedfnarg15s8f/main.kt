fun chain(a: (String) -> Int, b: (Int) -> String): String = b(a("12"))

fun twice(f: (Int) -> Int): Int = f(f(3))

fun main() {
    println(chain({ it.toInt() }, { "<$it>" }))
    println(twice { it * 2 })
}
