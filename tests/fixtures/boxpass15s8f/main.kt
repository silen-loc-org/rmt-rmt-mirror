fun main() {
    val a: (String) -> Int = { it.length }
    val b: (Int) -> String = { "v" + it }
    val d: (Int?) -> String = { "n" + it }
    val e: (Any?) -> String = { "o" + it }
    val f: (Int) -> Int = { it * 2 }
    // Passed straight to a function value's parameter.
    println(b(a("12")))
    println(d(a("12")))
    println(e(a("12")))
    println(f(a("12")) + 1)
    // Stored in an Int local, used in arithmetic.
    val n = a("345")
    println(n + 1)
    println(b(n * 2))
    val m: Int = a("6789")
    println(m - 3)
    // Stored as a reference: the boxed result is kept.
    println(listOf(a("1"), a("22")))
    val g: (Int) -> Int = { x -> a("abc") + x }
    println(g(a("q")))
}
