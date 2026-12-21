// An inline `let` on a callable reference: kotlinc stores the reference in its receiver temporary, casts it to
// `KFunction` into `it`, and the temporary's gap stays while a later statement uses its slot (row 15u35g2a).
fun makeAdder(n: Int): (Int) -> Int = { it + n }

fun applyTwice(f: (Int) -> Int, x: Int): Int = f(f(x))

fun main() {
    ::makeAdder.let { println(it(2)(3)) }
    val a = 5
    println(a)
    println(applyTwice(::makeAdder.let { { x: Int -> x - 1 } }, 10))
}
