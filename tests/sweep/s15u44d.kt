// Sweep for row 15u44d: `Result.fold` over `Result<Int>` in a function, a `val`, a loop, and a function value (both
// branches reached, each prints), with `Map<String, Int>` values through `map`, `filter`, `sumOf` and `associate`.
fun show(r: Result<Int>): String = r.fold({ "value $it" }, { "error ${it.message}" })

fun twice(r: Result<Int>): Int {
    val a = r.fold({ it * 2 }, { -1 })
    return a + 1
}

fun main() {
    println(show(Result.success(3)))
    println(show(Result.failure(IllegalStateException("x"))))
    println(twice(Result.success(4)))
    println(twice(Result.failure(IllegalStateException("y"))))
    for (text in listOf("7", "q")) {
        val r = text.toIntOrNull()?.let { Result.success(it) } ?: Result.failure(IllegalArgumentException(text))
        println("$text -> " + r.fold({ "ok $it" }, { "err ${it.message}" }))
    }
    val values: List<Int> = listOf(1, 2, 3)
    println(values.map { it * 2 }.filter { it > 2 })
    println(values.sumOf { it + 1 })
    val byName: Map<String, Int> = mapOf("a" to 1, "b" to 2)
    println(byName.values.map { it * 10 })
    println(byName.entries.associate { (k, v) -> k to v + 1 })
}
