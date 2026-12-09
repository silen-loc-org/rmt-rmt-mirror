class Matrix(val rows: Int, val cols: Int) { private val d = DoubleArray(rows * cols); operator fun get(r: Int, c: Int) = d[r * cols + c]; operator fun set(r: Int, c: Int, v: Double) { d[r * cols + c] = v } }
fun main() { val m = Matrix(2, 2); m[1, 1] = 3.5; m[0, 1] = m[1, 1] * 2; println(m[0, 1]) }
