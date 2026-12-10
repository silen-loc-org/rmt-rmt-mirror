class Matrix(val rows: Int, val cols: Int) {
    private val data = DoubleArray(rows * cols)
    operator fun iterator(): Iterator<Double> = data.iterator()
}
fun total(xs: IntArray): Int {
    val it = xs.iterator()
    return it.next() + it.next()
}
fun main() {
    val m = Matrix(2, 2)
    var n = 0
    for (d in m) n++
    println(n)
    println(total(intArrayOf(1, 2, 3)))
    val it = longArrayOf(4L, 5L).iterator()
    println(it.next())
    val bs = booleanArrayOf(true).iterator()
    println(bs.next())
    val ss = shortArrayOf(7).iterator()
    println(ss.next() + 1)
    val fs = floatArrayOf(1f).iterator()
    println(fs.next())
    val bb = byteArrayOf(2).iterator()
    println(bb.hasNext())
    val cs = charArrayOf('q').iterator()
    println(cs.next())
    val plain: Iterator<Int> = intArrayOf(9).iterator()
    println(plain.next())
    println(m.iterator().next())
}
