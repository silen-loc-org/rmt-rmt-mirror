// Row 15u11b1: `for` over arrays of boxed primitives (`Array<Int>`, `Array<Long>`, `Array<Double>`,
// `Array<Boolean>`, `Array<Char>`): each element is read with `aaload` and unboxed.
fun sumInts(xs: Array<Int>): Int {
    var s = 0
    for (x in xs) s += x
    return s
}

fun main() {
    for (x in arrayOf(1, 2, 3)) println(x)
    println(sumInts(arrayOf(4, 5, 6)))
    var total = 0L
    for (v in arrayOf(10L, 20L)) total += v
    println(total)
    for (d in arrayOf(1.5, 2.5)) println(d * 2)
    for (b in arrayOf(true, false)) println(!b)
    for (c in arrayOf('a', 'b')) println(c + 1)
    println("end")
}
