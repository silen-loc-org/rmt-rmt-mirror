// A small matrix library: a class with operator overloads (get, set, plus, times, unaryMinus, invoke),
// a companion factory, an identity builder with a lambda, and printing of rows with StringBuilder.
class Matrix(val rows: Int, val cols: Int, private val data: DoubleArray = DoubleArray(rows * cols)) {
    companion object {
        fun identity(n: Int): Matrix {
            val m = Matrix(n, n)
            for (i in 0 until n) m[i, i] = 1.0
            return m
        }

        fun build(rows: Int, cols: Int, f: (Int, Int) -> Double): Matrix {
            val m = Matrix(rows, cols)
            for (r in 0 until rows) for (c in 0 until cols) m[r, c] = f(r, c)
            return m
        }
    }

    operator fun get(r: Int, c: Int): Double = data[r * cols + c]

    operator fun set(r: Int, c: Int, v: Double) {
        data[r * cols + c] = v
    }

    operator fun plus(other: Matrix): Matrix {
        require(rows == other.rows && cols == other.cols) { "shape ${rows}x$cols vs ${other.rows}x${other.cols}" }
        return build(rows, cols) { r, c -> this[r, c] + other[r, c] }
    }

    operator fun times(other: Matrix): Matrix {
        require(cols == other.rows) { "cannot multiply $cols with ${other.rows}" }
        return build(rows, other.cols) { r, c ->
            var acc = 0.0
            for (k in 0 until cols) acc += this[r, k] * other[k, c]
            acc
        }
    }

    operator fun times(k: Double): Matrix = build(rows, cols) { r, c -> this[r, c] * k }

    operator fun unaryMinus(): Matrix = this * -1.0

    operator fun invoke(r: Int): List<Double> = (0 until cols).map { this[r, it] }

    fun transpose(): Matrix = build(cols, rows) { r, c -> this[c, r] }

    fun trace(): Double = (0 until minOf(rows, cols)).sumOf { this[it, it] }

    override fun toString(): String {
        val sb = StringBuilder()
        for (r in 0 until rows) {
            sb.append('[')
            for (c in 0 until cols) {
                if (c > 0) sb.append(", ")
                sb.append(this[r, c].toString())
            }
            sb.append(']')
            if (r < rows - 1) sb.append('\n')
        }
        return sb.toString()
    }
}

fun Matrix.equalTo(other: Matrix): Boolean {
    if (rows != other.rows || cols != other.cols) return false
    for (r in 0 until rows) for (c in 0 until cols) if (this[r, c] != other[r, c]) return false
    return true
}

fun main() {
    val a = Matrix.build(2, 3) { r, c -> (r * 3 + c + 1).toDouble() }
    val b = Matrix.build(3, 2) { r, c -> if (r == c) 2.0 else -1.0 }
    println(a)
    println(b)
    println("a*b =")
    println(a * b)
    println("a+a =")
    println(a + a)
    println("-a =")
    println(-a)
    println("a*0.5 row1 ${(a * 0.5)(1)}")
    println("aT =")
    println(a.transpose())
    val i3 = Matrix.identity(3)
    println("trace i3=${i3.trace()} trace(a*b)=${(a * b).trace()}")
    println((i3 * 4.0).equalTo(Matrix.identity(3) * 4.0))
    println(i3.equalTo(a))
    val sq = Matrix.build(2, 2) { r, c -> (r + 1) * 10.0 + c }
    println(sq(0) + sq(1))
    try {
        println(a * a)
    } catch (e: IllegalArgumentException) {
        println("error: ${e.message}")
    }
    try {
        println(a + b)
    } catch (e: IllegalArgumentException) {
        println("error: ${e.message}")
    }
    var acc = Matrix.identity(2)
    repeat(3) { acc = acc * sq }
    println(acc)
    println(acc[1, 0] + acc[0, 1])
}
