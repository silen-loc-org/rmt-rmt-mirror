// Array<Int>: read, write, iterate, index, pass to generics, nullable array of boxed ints.
fun <T> firstOf(a: Array<T>): T = a[0]

fun sumBoxed(a: Array<Int>): Int {
    var s = 0
    for (x in a) s += x
    return s
}

fun bump(a: Array<Int>, i: Int) {
    a[i] = a[i] + 10
    a[i]++
}

fun main() {
    val a: Array<Int> = arrayOf(1, 2, 3)
    a[1] = a[0] + a[2]
    println(a.joinToString())
    println(sumBoxed(a))
    println(firstOf(a))
    bump(a, 2)
    println(a[2])
    for ((i, v) in a.withIndex()) println("$i:$v")
    val b = Array<Int>(4) { it * it }
    println(b.toList())
    var total = 0
    for (i in b.indices) {
        if (b[i] > 3) total += b[i] else total -= 1
    }
    println(total)
    val c: Array<Int?> = arrayOfNulls(2)
    c[0] = a[0]
    println(c[0] ?: -1)
    println(c[1] ?: -1)
    val d = a.map { it * 3 }.toTypedArray()
    println(d.sum())
}
