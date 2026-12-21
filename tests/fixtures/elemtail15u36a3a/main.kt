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
    println(arr[0].toString() + longs[0] + doubles[0] + boxed[0])
}
