// Lambdas in the members and computed getters of value classes, over an Int, a Long and a value class parameter.
@JvmInline
value class Half(val raw: Int) {
    fun plusOne(): Int = raw + 1

    fun viaMember(): Int {
        val g = { plusOne() + raw }
        return g()
    }

    fun withSelf(): Half {
        val g = { this }
        return g()
    }

    fun runnable(): Int {
        var n = 0
        val r = Runnable { n = raw + 7 }
        r.run()
        return n
    }

    fun sumWith(other: Half): Int {
        val g = { raw + other.raw }
        return g()
    }

    fun scaled(x: Int): Int {
        val f = { y: Int -> y * raw }
        return f(x)
    }

    fun doubled(): Int = run { raw * 2 }

    val lazyish: Int
        get() {
            val h = { raw * 3 }
            return h()
        }
}

@JvmInline
value class Cents(val raw: Long) {
    fun add(o: Cents): Cents {
        val g = { raw + o.raw }
        return Cents(g())
    }

    val twice: Long
        get() {
            val h = { raw * 2 }
            return h()
        }

    fun isNegative(): Boolean {
        val g = { raw < 0 }
        return g()
    }
}

fun main() {
    println(Half(2).viaMember())
    println(Half(9).withSelf())
    println(Half(1).runnable())
    println(Half(4).sumWith(Half(5)))
    println(Half(3).scaled(4))
    println(Half(5).doubled())
    println(Half(5).lazyish)
    println(Cents(5).add(Cents(3)))
    println(Cents(4).twice)
    println(Cents(-5).isNegative())
}
