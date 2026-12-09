// A `var` declared wider than its `IntRange` initializer is read in place, as a `val` of the same type is not:
// `var r: IntProgression = 0..n` is stored `checkcast IntProgression`.
fun varWidened(n: Int): Int {
    var r: IntProgression = 0..n
    var t = 0
    for (i in r) t += i
    return t
}

fun varWidenedDownTo(n: Int) {
    var r: IntProgression = n downTo 0
    for (i in r) print(i)
    println()
}

fun valWidened(n: Int) {
    val r: IntProgression = 0..n
    for (i in r) print(i)
    println()
}

fun main() {
    println(varWidened(4))
    varWidenedDownTo(3)
    valWidened(2)
}
