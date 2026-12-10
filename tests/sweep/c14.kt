// Matrix and polynomial helpers: Pair/Triple chains, let/also builders, and Long math with overflow checks.
data class Poly(val coeffs: List<Long>) {
    operator fun plus(other: Poly): Poly {
        val n = maxOf(coeffs.size, other.coeffs.size)
        return Poly(List(n) { i -> coeffs.getOrElse(i) { 0L } + other.coeffs.getOrElse(i) { 0L } })
    }

    operator fun times(other: Poly): Poly {
        val out = LongArray(coeffs.size + other.coeffs.size - 1)
        for ((i, a) in coeffs.withIndex()) {
            for ((j, b) in other.coeffs.withIndex()) {
                out[i + j] += a * b
            }
        }
        return Poly(out.toList())
    }

    fun eval(x: Long): Long = coeffs.foldRight(0L) { c, acc -> acc * x + c }

    fun degree(): Int = coeffs.indexOfLast { it != 0L }.coerceAtLeast(0)

    override fun toString(): String {
        val terms = coeffs.withIndex().filter { it.value != 0L }.map { (i, c) ->
            when (i) {
                0 -> "$c"
                1 -> "${c}x"
                else -> "${c}x^$i"
            }
        }
        return if (terms.isEmpty()) "0" else terms.reversed().joinToString(" + ")
    }
}

fun safeMul(a: Long, b: Long): Long? {
    if (a == 0L || b == 0L) return 0L
    val r = a * b
    return if (r / b == a && !(a == -1L && b == Long.MIN_VALUE)) r else null
}

fun gcd(a: Long, b: Long): Long = if (b == 0L) Math.abs(a) else gcd(b, a % b)

fun main() {
    val p = Poly(listOf(1, 2))
    val q = Poly(listOf(-1, 0, 3))
    println("p=$p q=$q")
    println("p+q=${p + q}")
    println("p*q=${p * q}")
    println("deg=${(p * q).degree()} zero=${Poly(listOf(0, 0)).degree()}")
    println("p(10)=${p.eval(10)} q(-2)=${q.eval(-2)}")

    val pairs = (1..4).map { it to it * it }
    val triples = pairs.map { (a, b) -> Triple(a, b, a + b) }
    println(triples.last())
    println(triples.filter { it.third % 2 == 1 }.map { it.first })
    println(pairs.unzip().second.sum())

    val products = listOf(3L, 1L shl 31, Long.MAX_VALUE).zipWithNext { a, b ->
        safeMul(a, b)
    }
    println(products)
    println(safeMul(Long.MIN_VALUE, -1L))

    val built = mutableListOf<String>().also { it += "start" }.let { list ->
        list.add("middle")
        list.apply { add("end") }
    }
    println(built)

    println(gcd(84L, 36L))
    println(gcd(-12L, 18L))
    println(gcd(0L, 0L))
    println(Long.MAX_VALUE + 1 == Long.MIN_VALUE)
    println(1_000_000_007L * 1_000_000_007L % 998_244_353L)
    println((7L shl 60) ushr 58)
    println(Math.floorDiv(-9L, 4L))
    println(Math.multiplyHigh(1L shl 40, 1L shl 40))

    val (lo, hi) = listOf(4, 19).let { it[0] to it[1] }
    println((lo..hi step 5).toList())
    println((hi downTo lo step 4).toList())
    val tri = Triple("a", 1, 2.5)
    val (name, count, weight) = tri
    println("$name $count $weight")
}
