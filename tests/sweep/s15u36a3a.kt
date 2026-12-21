// Row 15u36a3a: a prefix element increment as the tail of an inlined lambda, in a branch with no `else`,
// as a statement, in `also`, and on `LongArray`, `DoubleArray`, `Array<Int>` and an index expression.
class Counter(val cells: IntArray) {
    fun bump(c: Boolean) {
        if (c) run { ++cells[0] }
    }
}

fun ifPre(arr: IntArray, c: Boolean) {
    if (c) run { ++arr[0] }
}

fun stmtPre(arr: IntArray) {
    run { ++arr[0] }
}

fun alsoPre(arr: IntArray) {
    arr.also { ++it[0] }
}

fun longPre(arr: LongArray, c: Boolean) {
    if (c) run { ++arr[0] }
}

fun longAlsoPre(arr: LongArray) {
    arr.also { ++it[0] }
}

fun doublePre(arr: DoubleArray, c: Boolean) {
    if (c) run { ++arr[0] }
}

fun indexedPre(arr: IntArray, i: Int, c: Boolean) {
    if (c) run { ++arr[i + 1] }
}

fun boxedPre(arr: Array<Int>, c: Boolean) {
    if (c) run { ++arr[0] }
}

fun main() {
    val arr = intArrayOf(0, 0)
    ifPre(arr, true)
    ifPre(arr, false)
    stmtPre(arr)
    alsoPre(arr)
    val longs = LongArray(1)
    longPre(longs, true)
    longAlsoPre(longs)
    val doubles = DoubleArray(1)
    doublePre(doubles, true)
    indexedPre(arr, 0, true)
    val boxed = arrayOf(0)
    boxedPre(boxed, true)
    val counter = Counter(IntArray(1))
    counter.bump(true)
    counter.bump(false)
    println(arr[0].toString() + longs[0] + doubles[0] + boxed[0] + arr[1] + counter.cells[0])
}
