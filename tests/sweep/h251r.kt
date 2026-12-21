fun gcd(a: Long, b: Long): Long = if (b == 0L) Math.abs(a) else gcd(b, a % b)

class Rational private constructor(val num: Long, val den: Long) : Comparable<Rational> {
    companion object {
        fun of(n: Long, d: Long = 1L): Rational {
            require(d != 0L) { "zero denominator" }
            val g = gcd(n, d).let { if (it == 0L) 1L else it }
            val sign = if (d < 0) -1L else 1L
            return Rational(sign * n / g, sign * d / g)
        }

        val ZERO = of(0)
        val ONE = of(1)
    }

    operator fun plus(o: Rational) = of(num * o.den + o.num * den, den * o.den)
    operator fun minus(o: Rational) = of(num * o.den - o.num * den, den * o.den)
    operator fun times(o: Rational) = of(num * o.num, den * o.den)
    operator fun div(o: Rational) = of(num * o.den, den * o.num)
    operator fun unaryMinus() = of(-num, den)

    override fun compareTo(other: Rational): Int = (num * other.den).compareTo(other.num * den)

    override fun equals(other: Any?): Boolean = other is Rational && num == other.num && den == other.den
    override fun hashCode(): Int = 31 * num.hashCode() + den.hashCode()

    fun toDouble(): Double = num.toDouble() / den

    override fun toString(): String = if (den == 1L) "$num" else "$num/$den"
}

fun harmonic(n: Int): Rational {
    var acc = Rational.ZERO
    for (k in 1..n) acc += Rational.of(1, k.toLong())
    return acc
}

fun main() {
    val a = Rational.of(1, 2)
    val b = Rational.of(-3, 4)
    println("a=$a b=$b")
    println("a+b=${a + b} a-b=${a - b} a*b=${a * b} a/b=${a / b}")
    println("-b=${-b} 6/8=${Rational.of(6, 8)} 3/-9=${Rational.of(3, -9)}")
    println("gcd=${gcd(84, 36)} gcd0=${gcd(0, 5)}")
    println(a > b)
    println(listOf(a, b, Rational.ONE, Rational.of(2, 3)).sorted())
    println(listOf(a, b, Rational.ONE).maxOrNull())
    println(Rational.of(2, 4) == a)
    println(Rational.of(2, 4).hashCode() == a.hashCode())
    println(harmonic(10))
    println(String.format("%.6f", harmonic(20).toDouble()))
    val set = hashSetOf(Rational.of(1, 3), Rational.of(2, 6), Rational.of(1, 2))
    println(set.size)
    try {
        Rational.of(1, 0)
    } catch (e: IllegalArgumentException) {
        println("error: ${e.message}")
    }
    try {
        a / Rational.ZERO
    } catch (e: IllegalArgumentException) {
        println("div: ${e.message}")
    }
    val terms = (1..5).map { Rational.of(1, it.toLong() * it) }
    println(terms.reduce { x, y -> x + y })
    println(terms.minus(Rational.ONE).size)
    println(terms.map { it.toDouble() }.average() > 0.5)
    println(Rational.of(-7, 2).compareTo(Rational.of(-7, 2)))
}
