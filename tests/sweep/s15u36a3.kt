// Postfix element increments as the tail of inlined lambdas in discarded `if`, `when`, statement and `also` positions,
// over Int, boxed, Long and Double arrays, and a top-level array property. The prefix form and the `also` over a
// LongArray stay refused (row 15u36a3).
var top = IntArray(2)

fun statementRun(arr: IntArray) {
    run { arr[0]++ }
}

fun ifRun(arr: IntArray, c: Boolean) {
    if (c) run { arr[0]++ }
}

fun ifElseRun(arr: IntArray, c: Boolean) {
    if (c) run { arr[0]++ } else run { arr[0]-- }
}

fun whenRun(arr: IntArray, n: Int) {
    when (n) { 1 -> run { arr[0]++ }; else -> run { arr[0]-- } }
}

fun alsoRun(arr: IntArray) {
    arr.also { it[0]++ }
}

fun boxedIf(arr: Array<Int>, c: Boolean) {
    if (c) run { arr[0]++ } else run { arr[0]-- }
}

fun longStatement(arr: LongArray) {
    run { arr[0]++ }
}

fun doubleIf(arr: DoubleArray, c: Boolean) {
    if (c) run { arr[0]++ }
}

fun indexed(arr: IntArray, i: Int, c: Boolean) {
    if (c) run { arr[i + 1]++ }
}

fun topArray(c: Boolean) {
    if (c) run { top[0]++ }
}

fun main() {
    val arr = intArrayOf(0, 0)
    statementRun(arr)
    ifRun(arr, true)
    ifElseRun(arr, false)
    whenRun(arr, 2)
    alsoRun(arr)
    val boxed = arrayOf(0)
    boxedIf(boxed, true)
    val longs = LongArray(1)
    longStatement(longs)
    val doubles = DoubleArray(1)
    doubleIf(doubles, true)
    indexed(arr, 0, true)
    topArray(true)
    println(arr[0].toString() + boxed[0] + longs[0] + doubles[0] + top[0])
}
