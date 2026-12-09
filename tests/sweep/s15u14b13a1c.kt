// Row 15u14b13a1c: `map` over an `IntRange` as the argument of `println` (the range's slot is reused for the
// result list, and the progression's elements are read as `int`s).
fun main() {
    println((2 until 6).map { it + 1 })
    println((1..5).map { it * it })
    val l = (2 until 6).map { it + 1 }
    println(l)
}
