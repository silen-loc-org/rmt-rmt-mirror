// Sweep for row 15u44a2: `println` of a safe-call inline `let` whose result is a boxed reference (`s?.let { ... }`),
// both with a `null` receiver (the `pop; aconst_null` branch) and a value, with `String` and `List` results.
fun safeLength(s: String?) {
    println(s?.let { it.length })
}

fun safeStringLet(s: String?) {
    println(s?.let { it + "x" })
}

fun safeListLet(list: List<Int>?) {
    println(list?.let { it })
}

fun main() {
    safeLength("abc")
    safeLength(null)
    safeStringLet("s")
    safeStringLet(null)
    safeListLet(listOf(1, 2))
    safeListLet(null)
}
