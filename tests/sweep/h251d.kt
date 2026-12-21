import kotlin.math.abs
import kotlin.math.sqrt

data class Vec(val x: Double, val y: Double) {
    operator fun plus(o: Vec) = Vec(x + o.x, y + o.y)
    operator fun minus(o: Vec) = Vec(x - o.x, y - o.y)
    operator fun times(k: Double) = Vec(x * k, y * k)
    operator fun unaryMinus() = Vec(-x, -y)
    infix fun dot(o: Vec): Double = x * o.x + y * o.y
    val length: Double get() = sqrt(this dot this)
    override fun toString(): String = "(%.2f, %.2f)".format(x, y)

    companion object {
        val ZERO = Vec(0.0, 0.0)
        fun of(angleDeg: Double): Vec {
            val r = Math.toRadians(angleDeg)
            return Vec(Math.cos(r), Math.sin(r))
        }
    }
}

class Matrix(val rows: Int, val cols: Int, init: (Int, Int) -> Double = { _, _ -> 0.0 }) {
    private val data = Array(rows) { r -> DoubleArray(cols) { c -> init(r, c) } }

    operator fun get(r: Int, c: Int): Double = data[r][c]
    operator fun set(r: Int, c: Int, v: Double) {
        data[r][c] = v
    }

    operator fun times(o: Matrix): Matrix {
        require(cols == o.rows) { "shape mismatch $cols vs ${o.rows}" }
        return Matrix(rows, o.cols) { r, c ->
            var s = 0.0
            for (k in 0 until cols) s += this[r, k] * o[k, c]
            s
        }
    }

    operator fun times(v: Vec): Vec {
        require(cols == 2 && rows == 2)
        return Vec(this[0, 0] * v.x + this[0, 1] * v.y, this[1, 0] * v.x + this[1, 1] * v.y)
    }

    operator fun plus(o: Matrix): Matrix = Matrix(rows, cols) { r, c -> this[r, c] + o[r, c] }

    fun transpose(): Matrix = Matrix(cols, rows) { r, c -> this[c, r] }

    fun determinant(): Double {
        require(rows == cols)
        if (rows == 1) return this[0, 0]
        if (rows == 2) return this[0, 0] * this[1, 1] - this[0, 1] * this[1, 0]
        var det = 0.0
        for (c in 0 until cols) {
            val minor = Matrix(rows - 1, cols - 1) { r, cc ->
                this[r + 1, if (cc < c) cc else cc + 1]
            }
            val sign = if (c % 2 == 0) 1.0 else -1.0
            det += sign * this[0, c] * minor.determinant()
        }
        return det
    }

    override fun toString(): String = buildString {
        for (r in 0 until rows) {
            append("[")
            append((0 until cols).joinToString(" ") { c -> "%5.1f".format(this@Matrix[r, c]) })
            append("]\n")
        }
    }

    companion object {
        fun identity(n: Int) = Matrix(n, n) { r, c -> if (r == c) 1.0 else 0.0 }
    }
}

fun approxEq(a: Double, b: Double): Boolean = abs(a - b) < 1e-9

fun main() {
    val a = Vec(3.0, 4.0)
    val b = Vec(-1.0, 2.0)
    println("a=$a b=$b")
    println("a+b=${a + b} a-b=${a - b} 2a=${a * 2.0} -b=${-b}")
    println("a.b=${a dot b} |a|=${a.length}")
    println("zero=${Vec.ZERO} unit=${Vec.of(90.0)}")
    println(approxEq(Vec.of(45.0).length, 1.0))

    val m = Matrix(2, 2) { r, c -> (r * 2 + c + 1).toDouble() }
    print(m)
    print(m.transpose())
    print(m * Matrix.identity(2))
    println("det=${m.determinant()}")
    println("m*a=${m * a}")
    val sum = m + m.transpose()
    print(sum)

    val big = Matrix(3, 3) { r, c -> if (r == c) 2.0 else (r - c).toDouble() }
    println("det3=${big.determinant()}")
    val p = big * Matrix.identity(3)
    var same = true
    for (r in 0 until 3) for (c in 0 until 3) if (!approxEq(p[r, c], big[r, c])) same = false
    println("identity keeps: $same")

    val grid = Matrix(2, 3) { r, c -> (r + c).toDouble() }
    println("grid ${grid.rows}x${grid.cols} transposed ${grid.transpose().rows}x${grid.transpose().cols}")
    try {
        val bad = grid * grid
        println(bad)
    } catch (e: IllegalArgumentException) {
        println("shape error: ${e.message}")
    }
    grid[1, 2] = 9.5
    println("grid[1,2]=${grid[1, 2]}")
    val vs = listOf(Vec(1.0, 0.0), Vec(0.0, 1.0), Vec(1.0, 1.0))
    val total = vs.fold(Vec.ZERO) { acc, v -> acc + v }
    println("total=$total max=${vs.maxByOrNull { it.length }}")
    println(vs.sortedBy { -it.length }.map { it.x })
}
