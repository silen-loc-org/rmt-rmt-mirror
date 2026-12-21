class Lcg(private var state: Long) {
    fun next(): Long {
        state = state * 6364136223846793005L + 1442695040888963407L
        return state ushr 33
    }

    fun nextInt(bound: Int): Int = (next() % bound).toInt()
}

class Matrix(val rows: Int, val cols: Int, f: (Int, Int) -> Double = { _, _ -> 0.0 }) {
    private val data = Array(rows) { r -> DoubleArray(cols) { c -> f(r, c) } }

    operator fun get(r: Int, c: Int): Double = data[r][c]

    operator fun times(o: Matrix): Matrix {
        require(cols == o.rows) { "shape $rows x $cols vs ${o.rows} x ${o.cols}" }
        return Matrix(rows, o.cols) { r, c ->
            var s = 0.0
            for (k in 0 until cols) s += data[r][k] * o[k, c]
            s
        }
    }

    fun transpose(): Matrix = Matrix(cols, rows) { r, c -> data[c][r] }

    fun trace(): Double = (0 until minOf(rows, cols)).sumOf { data[it][it] }

    override fun toString(): String =
        data.joinToString("\n") { row -> row.joinToString(" ") { "%6.2f".format(it) } }
}

fun gcd(a: Long, b: Long): Long = if (b == 0L) a else gcd(b, a % b)

fun modPow(base: Long, exp: Long, mod: Long): Long {
    var result = 1L
    var b = base % mod
    var e = exp
    while (e > 0) {
        if ((e and 1L) == 1L) result = result * b % mod
        b = b * b % mod
        e = e shr 1
    }
    return result
}

fun popcount(x: Long): Int {
    var n = x
    var c = 0
    while (n != 0L) {
        n = n and (n - 1)
        c++
    }
    return c
}

fun isqrt(n: Long): Long {
    var x = Math.sqrt(n.toDouble()).toLong()
    while (x * x > n) x--
    while ((x + 1) * (x + 1) <= n) x++
    return x
}

fun main() {
    val rng = Lcg(42)
    val draws = List(6) { rng.nextInt(100) }
    println(draws)
    println(draws.sum() to draws.max())

    val a = Matrix(2, 3) { r, c -> (r * 3 + c + 1).toDouble() }
    val b = Matrix(3, 2) { r, c -> if (r == c) 1.0 else 0.5 }
    println(a)
    println(a * b)
    println((a * b).trace())
    println(a.transpose().rows)
    println(runCatching { a * a }.exceptionOrNull()?.message)
    val id = Matrix(3, 3) { r, c -> if (r == c) 2.0 else 0.0 }
    println(id.trace())

    println(gcd(1071L, 462L))
    println(modPow(2L, 62L, 1_000_000_007L))
    println(modPow(3L, 200L, 13L))
    println(popcount(-1L))
    println(popcount(0b1011_0110L))
    println(isqrt(1L shl 40))
    println(isqrt(99_999_999_999L))
    println((1L shl 63) - 1 == Long.MAX_VALUE)
    println(java.lang.Long.toHexString(-255L))
    println(0x7fff_ffff + 0x7fff_ffff)
    println(5 and 3 or 8 xor 2)
    println((-17) shr 2)
    println((-17) ushr 28)
    println(10.toString(2) + " " + 64.toString(8))
    println(Long.MIN_VALUE.toString().length + Int.SIZE_BITS)
}
