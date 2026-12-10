// A `kotlin.Result` read through an inline lambda's parameter from a single-element `listOf` (row 15u39c5a): `listOf(r)`
// stores the boxed `Result`, the lambda's `it` reads it unboxed; rmt prints a ClassCastException where kotlinc prints `x`.
fun mk(s: String): Result<String> = Result.success(s)
fun main() {
    val r = mk("x")
    val one = listOf(r)
    println(one.map { it.getOrDefault("d") })
}
