// A `kotlin.Result` element of a single-element `listOf(r)` (row 15u39c5a): the argument boxes it (`box-impl`), and the
// element read back through an inline lambda's `it`, `first()`, `[0]` or a `for` loop is `checkcast kotlin/Result;
// unbox-impl()` (derived from kotlinc output).
fun mk(s: String): Result<String> = Result.success(s)
fun main() {
    val r = mk("x")
    val one = listOf(r)
    println(one.map { it.getOrDefault("d") })
    println(one.first().getOrNull())
    println(one[0].isSuccess)
    for (x in one) println(x.getOrNull())
    println(one.count { it.isSuccess })
    println(one)
}
