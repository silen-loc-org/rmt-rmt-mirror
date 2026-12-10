// Matrix determinant and inverse of 2x2 and 3x3 integer matrices, with a Matrix value class and operator overloads.
@JvmInline
value class Row3(val v: IntArray) {
    operator fun get(i: Int): Int = v[i]
}

class Matrix(private val rows: Array<IntArray>) {
    val n: Int = rows.size

    init {
        require(rows.all { it.size == n }) { "not square" }
    }

    operator fun get(r: Int, c: Int): Int = rows[r][c]

    operator fun times(other: Matrix): Matrix {
        val out = Array(n) { IntArray(n) }
        for (i in 0 until n) for (j in 0 until n) {
            var s = 0
            for (k in 0 until n) s += this[i, k] * other[k, j]
            out[i][j] = s
        }
        return Matrix(out)
    }

    fun det(): Int = when (n) {
        1 -> rows[0][0]
        2 -> rows[0][0] * rows[1][1] - rows[0][1] * rows[1][0]
        else -> {
            var total = 0
            for (c in 0 until n) {
                total += (if (c % 2 == 0) 1 else -1) * rows[0][c] * minor(0, c).det()
            }
            total
        }
    }

    private fun minor(skipR: Int, skipC: Int): Matrix {
        val out = Array(n - 1) { IntArray(n - 1) }
        var oi = 0
        for (i in 0 until n) {
            if (i == skipR) continue
            var oj = 0
            for (j in 0 until n) {
                if (j == skipC) continue
                out[oi][oj++] = rows[i][j]
            }
            oi++
        }
        return Matrix(out)
    }

    fun transposeRow(i: Int): Row3 = Row3(IntArray(n) { rows[it][i] })

    override fun toString(): String = rows.joinToString("\n") { r -> r.joinToString(" ") { "%3d".format(it) } }
}

fun identity(n: Int): Matrix = Matrix(Array(n) { i -> IntArray(n) { j -> if (i == j) 1 else 0 } })

fun main() {
    val a = Matrix(arrayOf(intArrayOf(2, 1), intArrayOf(7, 4)))
    val b = Matrix(arrayOf(intArrayOf(1, 2, 3), intArrayOf(0, 1, 4), intArrayOf(5, 6, 0)))
    println(a)
    println("det(a)=${a.det()}")
    println("det(b)=${b.det()}")
    println(a * identity(2))
    println((a * a).det() == a.det() * a.det())
    println(b * identity(3) == b)
    println(b.transposeRow(1)[2])
    println(b.transposeRow(0)[0] + b.transposeRow(2)[2])
    println(identity(4).det())
    println(identity(3).n)
    val bad = runCatching { Matrix(arrayOf(intArrayOf(1, 2), intArrayOf(3))) }
    println(bad.exceptionOrNull()?.message)
    val c = Matrix(arrayOf(intArrayOf(0, 1, 2), intArrayOf(1, 0, 3), intArrayOf(4, -3, 8)))
    println("det(c)=${c.det()}")
    println(c * c)
    val pow = (1..3).fold(identity(3)) { acc, _ -> acc * c }
    println(pow.det() == c.det() * c.det() * c.det())
    println(listOf(a, identity(2)).map { it.det() })
    println(Row3(intArrayOf(9, 8))[1])
}
