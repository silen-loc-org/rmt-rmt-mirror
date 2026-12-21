// Inline `let` on callable references, in statement, argument and nested positions, run on the JVM (row 15u35g2a).
fun makeAdder(n: Int): (Int) -> Int = { it + n }

fun applyTwice(f: (Int) -> Int, x: Int): Int = f(f(x))

fun twice(f: (Int) -> Int): (Int) -> Int = { f(f(it)) }

fun main() {
    ::makeAdder.let { println(it(2)(3)) }
    val a = 5
    println(a)
    println(applyTwice(::makeAdder.let { { x: Int -> x - 1 } }, 10))
    val b = a + 1
    println(twice(::makeAdder.let { it(1) })(b))
}
