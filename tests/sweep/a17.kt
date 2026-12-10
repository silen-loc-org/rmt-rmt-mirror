// A 2x2 matrix type with operators, an identity constant, and recursive power.
class Mat(val a: Long, val b: Long, val c: Long, val d: Long) {
    operator fun times(o: Mat): Mat = Mat(
        a * o.a + b * o.c,
        a * o.b + b * o.d,
        c * o.a + d * o.c,
        c * o.b + d * o.d,
    )

    operator fun get(row: Int, col: Int): Long = when (row to col) {
        0 to 0 -> a
        0 to 1 -> b
        1 to 0 -> c
        1 to 1 -> d
        else -> throw IndexOutOfBoundsException("$row,$col")
    }

    override fun equals(other: Any?): Boolean =
        other is Mat && a == other.a && b == other.b && c == other.c && d == other.d

    override fun hashCode(): Int = listOf(a, b, c, d).hashCode()

    override fun toString(): String = "[$a $b; $c $d]"

    companion object {
        val IDENTITY = Mat(1, 0, 0, 1)
        val FIB = Mat(1, 1, 1, 0)

        fun pow(m: Mat, n: Int): Mat {
            if (n == 0) return IDENTITY
            val half = pow(m, n / 2)
            val sq = half * half
            return if (n % 2 == 1) sq * m else sq
        }
    }
}

fun fib(n: Int): Long = Mat.pow(Mat.FIB, n)[0, 1]

fun main() {
    println(Mat.IDENTITY)
    println(Mat.FIB * Mat.FIB)
    println(Mat.pow(Mat.FIB, 10))
    println((0..12).map { fib(it) })
    println(fib(80))
    println(Mat.FIB[1, 1])
    try {
        println(Mat.FIB[2, 0])
    } catch (e: IndexOutOfBoundsException) {
        println("bad index ${e.message}")
    }
    println(Mat(1, 2, 3, 4) == Mat(1, 2, 3, 4))
    println(setOf(Mat(1, 2, 3, 4), Mat(1, 2, 3, 4)).size)
    println(Mat.pow(Mat(2, 0, 0, 2), 10))
    val m = Mat(2, 1, 1, 1)
    var acc = Mat.IDENTITY
    repeat(5) { acc = acc * m }
    println(acc)
    println(acc[0, 0] + acc[1, 1])
}
